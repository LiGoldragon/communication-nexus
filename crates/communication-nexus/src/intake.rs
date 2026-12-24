//! One durable admission boundary for public calls and the hearing. Work is
//! recorded before entering the translator. A process exit cannot turn an
//! outstanding record into a receipt; an explicit unknown disposition
//! must be durably recorded before it can stop blocking intake.

use std::collections::BTreeSet;

use matrix_engine::{
    Engine, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash, TableDescriptor, TableName,
};
use meta_signal_communication_nexus::{
    AdmittedCalls, IntakeCall, IntakeCallId, IntakeCallKind, IntakeContinuity, IntakeMode,
    IntakeStatus, PublicUnknownRefusal, QuarantinedMessages, UnsettledCalls,
};
use signal_communication_nexus::Diagnostic;

use crate::diagnosing::Diagnosing as _;
use crate::generated::matrix::{Chat, PendingIntakeCalls, StoredIntake, UnknownPublicOutcome};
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

impl EngineRecord for UnknownPublicOutcome {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.intake_call_id.0.to_string())
    }
}

impl Familial for UnknownPublicOutcome {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_public_outcomes_v1"),
            FamilyName::new("communication-public-outcomes"),
            SchemaHash::for_label("communication-public-outcomes-v1"),
        )
    }
}

#[derive(Default)]
pub(crate) struct RunningIntake {
    pub(crate) calls: BTreeSet<i64>,
    closing: bool,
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
        let mut running = self.store.intake_running.locked();
        running.calls.remove(&self.id.0);
        if running.calls.is_empty() {
            self.store.intake_drained.notify_all();
        }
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
    /// Stop new admissions and let admitted work finish, without changing
    /// the durable mode. Outstanding uncertain work is left outstanding.
    fn drain_for_shutdown(&self);
}

impl AdmittingIntake for Store {
    fn admit_intake(&self, kind: IntakeCallKind) -> Result<Option<AdmittedIntake<'_>>, Diagnostic> {
        let mut running = self.intake_running.locked();
        if running.closing {
            return Ok(None);
        }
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
        running.calls.insert(id.0);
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

    fn drain_for_shutdown(&self) {
        let mut running = self.intake_running.locked();
        running.closing = true;
        drop(
            self.intake_drained
                .wait_while(running, |running| !running.calls.is_empty())
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }
}

/// The operations that change or read the cut. None enters the translator.
pub trait ReadingIntake {
    fn prepare_intake(&self, mode: Option<IntakeMode>) -> Result<(), Diagnostic>;
    fn read_intake(&self) -> Result<IntakeStatus, Diagnostic>;
    fn hold_intake(&self) -> Result<(), Diagnostic>;
    fn quarantine_prior_intake(&self) -> Result<(), Diagnostic>;
    fn resume_intake(&self) -> Result<(), Diagnostic>;
    fn settle_public_unknown(&self, id: &IntakeCallId) -> Result<(), PublicUnknownRefusal>;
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
            .partition(|call| running.calls.contains(&call.intake_call_id.0));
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

    fn settle_public_unknown(&self, id: &IntakeCallId) -> Result<(), PublicUnknownRefusal> {
        let running = self.intake_running.locked();
        let engine = self.engine.locked();
        let mut state = self
            .kept_intake(&engine)
            .map_err(PublicUnknownRefusal::Unrecorded)?
            .unwrap_or_default();
        if state.intake_mode != IntakeMode::Held {
            return Err(PublicUnknownRefusal::NotHeld);
        }
        if running.calls.contains(&id.0) {
            return Err(PublicUnknownRefusal::Running);
        }
        let outcome = UnknownPublicOutcome {
            intake_call_id: *id,
        };
        let known = engine
            .match_records(QueryPlan::key(
                self.unknown_public_outcomes,
                outcome.record_key(),
            ))
            .map_err(|error| PublicUnknownRefusal::Unrecorded(error.diagnostic()))?;
        if !known.records().is_empty() {
            return Ok(());
        }
        let position = state
            .pending_intake_calls
            .0
            .iter()
            .position(|call| {
                call.intake_call_id == *id && call.intake_call_kind == IntakeCallKind::PublicRequest
            })
            .ok_or(PublicUnknownRefusal::NotUnsettledPublicRequest)?;
        state.pending_intake_calls.0.remove(position);
        let commit = engine
            .begin_atomic_commit()
            .mutate(self.intake, state)
            .assert(self.unknown_public_outcomes, outcome);
        engine
            .commit_atomic(commit)
            .map(|_| ())
            .map_err(|error| PublicUnknownRefusal::Unrecorded(error.diagnostic()))
    }
}
