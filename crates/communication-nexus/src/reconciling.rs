//! A reviewed visible-room and Flow witness may settle exactly one held
//! batch on a sealed copy. No transport or intake-resume operation lives here.
use matrix_engine::{
    Engine, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash, TableDescriptor, TableName,
};
use meta_signal_communication_nexus::{IntakeCallId, IntakeCallKind, IntakeContinuity, IntakeMode};

use crate::generated::matrix::{
    HeldMatrixBatch, JournalPosition, ReconciliationReceipt, RecoveryOutput, RecoveryRefusal,
    RetainedCheckpoint, SealDigest, StoredIntake,
};
use crate::intake::KeepsIntake as _;
use crate::nexus::Locking as _;
use crate::store::{Familial, Store};

fn receipt_key(id: &IntakeCallId) -> RecordKey {
    RecordKey::new(id.0.to_string())
}

impl EngineRecord for ReconciliationReceipt {
    fn record_key(&self) -> RecordKey {
        receipt_key(
            &self
                .retained_checkpoint
                .sealed_matrix_batch
                .held_matrix_batch
                .intake_call_id,
        )
    }
}

impl Familial for ReconciliationReceipt {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_reconciliations_v1"),
            FamilyName::new("communication-reconciliation"),
            SchemaHash::for_label("communication-reconciliation-v1"),
        )
    }
}

pub trait ReconcilingCopy {
    fn inspect_batch(&self, id: &IntakeCallId) -> Result<HeldMatrixBatch, RecoveryRefusal>;
    fn reconcile_batch(&self, reviewed: RetainedCheckpoint, copied: &SealDigest) -> RecoveryOutput;
}

impl ReconcilingCopy for Store {
    fn inspect_batch(&self, id: &IntakeCallId) -> Result<HeldMatrixBatch, RecoveryRefusal> {
        let running = self.intake_running.locked();
        if !running.calls.is_empty() {
            return Err(RecoveryRefusal::NotExactHeldBatch);
        }
        let engine = self.engine.locked();
        self.held_batch(&engine, id).map(|(boundary, _)| boundary)
    }

    fn reconcile_batch(&self, reviewed: RetainedCheckpoint, copied: &SealDigest) -> RecoveryOutput {
        self.reconcile(reviewed, copied)
            .unwrap_or_else(RecoveryOutput::RecoveryRefused)
    }
}

impl Store {
    fn held_batch(
        &self,
        engine: &Engine,
        id: &IntakeCallId,
    ) -> Result<(HeldMatrixBatch, StoredIntake), RecoveryRefusal> {
        let intake = self
            .kept_intake(engine)
            .map_err(|_| RecoveryRefusal::CannotRead)?
            .ok_or(RecoveryRefusal::NotExactHeldBatch)?;
        if intake.intake_mode != IntakeMode::Held
            || intake.intake_call_id != *id
            || !matches!(&intake.pending_intake_calls.0[..], [call]
                if call.intake_call_id == *id && call.intake_call_kind == IntakeCallKind::MatrixBatch)
        {
            return Err(RecoveryRefusal::NotExactHeldBatch);
        }
        let kept = engine
            .match_records(QueryPlan::all(self.chat))
            .map_err(|_| RecoveryRefusal::CannotRead)?;
        let [chat] = kept.records() else {
            return Err(RecoveryRefusal::NoKeptCheckpoint);
        };
        let Some(batch) = &chat.batch_option else {
            return Err(RecoveryRefusal::NoKeptCheckpoint);
        };
        if intake.intake_continuity != IntakeContinuity::CheckpointKept {
            return Err(RecoveryRefusal::NoKeptCheckpoint);
        }
        let position = engine
            .current_commit_sequence()
            .map_err(|_| RecoveryRefusal::CannotRead)?;
        let position = i64::try_from(position.value()).map_err(|_| RecoveryRefusal::CannotRead)?;
        Ok((
            HeldMatrixBatch {
                intake_call_id: *id,
                journal_position: JournalPosition(position),
                room_id: chat.room_id.clone(),
                batch: batch.clone(),
            },
            intake,
        ))
    }

    fn reconcile(
        &self,
        reviewed: RetainedCheckpoint,
        copied: &SealDigest,
    ) -> Result<RecoveryOutput, RecoveryRefusal> {
        let running = self.intake_running.locked();
        if !running.calls.is_empty() {
            return Err(RecoveryRefusal::NotExactHeldBatch);
        }
        let engine = self.engine.locked();
        let sealed = &reviewed.sealed_matrix_batch;
        let right = &sealed.held_matrix_batch;
        let previous = engine
            .match_records(QueryPlan::key(
                self.reconciliations,
                receipt_key(&right.intake_call_id),
            ))
            .map_err(|_| RecoveryRefusal::CannotRead)?;
        if let Some(previous) = previous.records().first() {
            return if previous.retained_checkpoint == reviewed {
                Ok(RecoveryOutput::AlreadyReconciled(previous.clone()))
            } else {
                Err(RecoveryRefusal::ConflictingReceipt)
            };
        }
        if &sealed.seal_digest != copied {
            return Err(RecoveryRefusal::SealChanged);
        }
        let (found, mut intake) = self.held_batch(&engine, &right.intake_call_id)?;
        if &found != right {
            return Err(RecoveryRefusal::BoundaryChanged);
        }
        // held_batch matched the one pending ID, its kind and the live set.
        // All other intake fields stay as they were; neither Chat nor a
        // reply record is part of this commit.
        intake.pending_intake_calls.0.clear();
        let receipt = ReconciliationReceipt {
            retained_checkpoint: reviewed,
        };
        let commit = engine
            .begin_atomic_commit()
            .mutate(self.intake, intake)
            .assert(self.reconciliations, receipt.clone());
        engine
            .commit_atomic(commit)
            .map_err(|_| RecoveryRefusal::CannotWrite)?;
        Ok(RecoveryOutput::Reconciled(receipt))
    }
}
