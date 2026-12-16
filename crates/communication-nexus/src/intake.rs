//! One durable admission boundary for public calls and the hearing. Work is
//! recorded before entering the translator; only positively settled work is
//! removed. A process exit cannot turn an outstanding record into a receipt.

use matrix_engine::{
    Engine, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash, TableDescriptor, TableName,
};
use meta_signal_communication_nexus::{
    AdmittedCalls, IntakeCall, IntakeCallId, IntakeCallKind, IntakeContinuity, IntakeMode,
    IntakeStatus, QuarantinedMessages, UnsettledCalls,
};
use signal_communication_nexus::Diagnostic;

use crate::diagnosing::Diagnosing as _;
use crate::generated::matrix::{Chat, PendingIntakeCalls, StoredIntake};
use crate::nexus::Locking as _;
use crate::store::{Familial, Store};

const INTAKE: TableName = TableName::new("communication_intake_v1");
const INTAKE_KEY: &str = "intake";

impl EngineRecord for StoredIntake {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(INTAKE_KEY)
    }
}

impl Familial for StoredIntake {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            INTAKE,
            FamilyName::new("communication-intake"),
            SchemaHash::for_label("communication-intake-v1"),
        )
    }
}

impl Default for StoredIntake {
    fn default() -> Self {
        Self {
            intake_mode: IntakeMode::Open,
            intake_call_id: IntakeCallId(0),
            pending_intake_calls: PendingIntakeCalls(Vec::new()),
            intake_continuity: IntakeContinuity::AwaitingCheckpoint,
            quarantined_messages: QuarantinedMessages(Vec::new()),
        }
    }
}

/// A call admitted before the hold. Dropping it forgets only its in-process
/// execution; the durable record still needs reconciliation.
pub struct AdmittedIntake<'a> {
    store: &'a Store,
    id: IntakeCallId,
    mode: IntakeMode,
}

impl AdmittedIntake<'_> {
    pub fn mode(&self) -> &IntakeMode {
        &self.mode
    }

    pub fn settled(self) -> Result<(), Diagnostic> {
        let _running = self.store.intake_running.locked();
        let mut engine = self.store.engine.locked();
        let kept = self.store.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        state
            .pending_intake_calls
            .0
            .retain(|call| call.intake_call_id != self.id);
        self.store.keep_intake(&mut engine, kept, state)
    }
}

impl Drop for AdmittedIntake<'_> {
    fn drop(&mut self) {
        self.store.intake_running.locked().remove(&self.id.0);
    }
}

pub(crate) trait KeepsIntake {
    fn kept_intake(&self, engine: &Engine) -> Result<Option<StoredIntake>, Diagnostic>;
    fn has_chat_checkpoint(&self, engine: &Engine) -> Result<bool, Diagnostic>;
    fn keep_intake(
        &self,
        engine: &mut Engine,
        previous: Option<StoredIntake>,
        state: StoredIntake,
    ) -> Result<(), Diagnostic>;
}

impl KeepsIntake for Store {
    fn kept_intake(&self, engine: &Engine) -> Result<Option<StoredIntake>, Diagnostic> {
        let snapshot = engine
            .match_records(QueryPlan::key(self.intake, RecordKey::new(INTAKE_KEY)))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot.records().first().cloned())
    }

    fn has_chat_checkpoint(&self, engine: &Engine) -> Result<bool, Diagnostic> {
        let chat = engine
            .match_records(QueryPlan::all(self.chat))
            .map_err(|error| error.diagnostic())?;
        Ok(chat
            .records()
            .iter()
            .any(|chat| chat.batch_option.is_some()))
    }

    fn keep_intake(
        &self,
        engine: &mut Engine,
        previous: Option<StoredIntake>,
        state: StoredIntake,
    ) -> Result<(), Diagnostic> {
        if previous.as_ref() == Some(&state) {
            return Ok(());
        }
        let commit = engine.begin_atomic_commit();
        let commit = if previous.is_some() {
            commit.mutate(self.intake, state)
        } else {
            commit.assert(self.intake, state)
        };
        engine
            .commit_atomic(commit)
            .map(|_| ())
            .map_err(|error| error.diagnostic())
    }
}

/// Admission is atomic with Hold. The call has not begun if this function
/// returns no permit or cannot keep the admission.
pub trait AdmittingIntake {
    fn admit_intake(&self, kind: IntakeCallKind) -> Result<Option<AdmittedIntake<'_>>, Diagnostic>;
    fn checkpoint_intake(&self) -> Result<(), Diagnostic>;
    fn limit_intake(&self) -> Result<(), Diagnostic>;
    fn keep_quarantined(&self, chat: Chat, messages: QuarantinedMessages)
    -> Result<(), Diagnostic>;
}

impl AdmittingIntake for Store {
    fn admit_intake(&self, kind: IntakeCallKind) -> Result<Option<AdmittedIntake<'_>>, Diagnostic> {
        let mut running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        match (&state.intake_mode, &kind) {
            (IntakeMode::Open, _) | (IntakeMode::Quarantining, IntakeCallKind::MatrixBatch) => {}
            _ => return Ok(None),
        }
        let mode = state.intake_mode.clone();
        let id =
            IntakeCallId(state.intake_call_id.0.checked_add(1).ok_or_else(|| {
                Diagnostic("Communication intake call identifier exhausted".into())
            })?);
        state.intake_call_id = id;
        state.pending_intake_calls.0.push(IntakeCall {
            intake_call_id: id,
            intake_call_kind: kind,
        });
        self.keep_intake(&mut engine, kept, state)?;
        running.insert(id.0);
        Ok(Some(AdmittedIntake {
            store: self,
            id,
            mode,
        }))
    }

    fn checkpoint_intake(&self) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        state.intake_continuity = IntakeContinuity::CheckpointKept;
        self.keep_intake(&mut engine, kept, state)
    }

    fn limit_intake(&self) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        state.intake_mode = IntakeMode::Held;
        state.intake_continuity = IntakeContinuity::TimelineLimited;
        self.keep_intake(&mut engine, kept, state)
    }

    fn keep_quarantined(
        &self,
        chat: Chat,
        messages: QuarantinedMessages,
    ) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let engine = self.engine.locked();
        let mut state = self
            .kept_intake(&engine)?
            .ok_or_else(|| Diagnostic("Communication has no recorded quarantine".into()))?;
        state.intake_mode = IntakeMode::Held;
        state.intake_continuity = IntakeContinuity::CheckpointKept;
        for reference in messages.0 {
            if !state.quarantined_messages.0.contains(&reference) {
                state.quarantined_messages.0.push(reference);
            }
        }
        let commit = engine
            .begin_atomic_commit()
            .mutate(self.intake, state)
            .mutate(self.chat, chat);
        engine
            .commit_atomic(commit)
            .map(|_| ())
            .map_err(|error| error.diagnostic())
    }
}

/// The operations that change or read the cut. None enters the translator.
pub trait ReadingIntake {
    fn prepare_intake(&self, mode: Option<IntakeMode>) -> Result<(), Diagnostic>;
    fn read_intake(&self) -> Result<IntakeStatus, Diagnostic>;
    fn hold_intake(&self) -> Result<(), Diagnostic>;
    fn quarantine_prior_intake(&self) -> Result<(), Diagnostic>;
    fn resume_intake(&self) -> Result<(), Diagnostic>;
}

impl ReadingIntake for Store {
    fn prepare_intake(&self, mode: Option<IntakeMode>) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        if mode == Some(IntakeMode::Held)
            || state.intake_mode == IntakeMode::Quarantining
            || !state.pending_intake_calls.0.is_empty()
            || (state.intake_continuity == IntakeContinuity::AwaitingCheckpoint
                && self.has_chat_checkpoint(&engine)?)
        {
            state.intake_mode = IntakeMode::Held;
            self.keep_intake(&mut engine, kept, state)?;
        }
        Ok(())
    }

    fn read_intake(&self) -> Result<IntakeStatus, Diagnostic> {
        let running = self.intake_running.locked();
        let engine = self.engine.locked();
        let state = self.kept_intake(&engine)?.unwrap_or_default();
        let (admitted, unsettled) = state
            .pending_intake_calls
            .0
            .into_iter()
            .partition(|call| running.contains(&call.intake_call_id.0));
        Ok(IntakeStatus {
            intake_mode: state.intake_mode,
            admitted_calls: AdmittedCalls(admitted),
            unsettled_calls: UnsettledCalls(unsettled),
            intake_continuity: match state.intake_continuity {
                IntakeContinuity::CheckpointKept if !self.has_chat_checkpoint(&engine)? => {
                    IntakeContinuity::AwaitingCheckpoint
                }
                continuity => continuity,
            },
            quarantined_messages: state.quarantined_messages,
        })
    }

    fn hold_intake(&self) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        state.intake_mode = IntakeMode::Held;
        self.keep_intake(&mut engine, kept, state)
    }

    fn quarantine_prior_intake(&self) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        if state.intake_mode != IntakeMode::Held
            || state.intake_continuity != IntakeContinuity::AwaitingCheckpoint
            || !self.has_chat_checkpoint(&engine)?
            || !state.pending_intake_calls.0.is_empty()
        {
            return Err(Diagnostic(
                "Communication has no held predecessor interval to quarantine".into(),
            ));
        }
        state.intake_mode = IntakeMode::Quarantining;
        self.keep_intake(&mut engine, kept, state)
    }

    fn resume_intake(&self) -> Result<(), Diagnostic> {
        let _running = self.intake_running.locked();
        let mut engine = self.engine.locked();
        let kept = self.kept_intake(&engine)?;
        let mut state = kept.clone().unwrap_or_default();
        if state.intake_mode == IntakeMode::Open {
            return Ok(());
        }
        if state.intake_mode != IntakeMode::Held
            || state.intake_continuity == IntakeContinuity::TimelineLimited
            || (state.intake_continuity == IntakeContinuity::AwaitingCheckpoint
                && self.has_chat_checkpoint(&engine)?)
            || !state.pending_intake_calls.0.is_empty()
        {
            return Err(Diagnostic(
                "Communication intake still needs reconciliation".into(),
            ));
        }
        state.intake_mode = IntakeMode::Open;
        self.keep_intake(&mut engine, kept, state)
    }
}
