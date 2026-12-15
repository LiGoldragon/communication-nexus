//! The latest addressed words and the evidence for answers to them.
//! Flow delivery is only a notification; it does not constitute a reply.

use std::collections::HashMap;

use matrix_engine::{
    Decision, Engine, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, TableDescriptor, TableName, TableReference,
    UpgradeFrom, UpgradeOutcome,
};
use signal_communication_nexus::{
    AnswerStatus, Diagnostic, Faculty, InReplyToReference, InboxMessage, MessageReference, Subject,
    Text,
};

use crate::diagnosing::Diagnosing as _;
use crate::emission::{RoomId, ThreadPurpose};
use crate::generated::matrix::{
    InboxRecord, InboxSequence, RecordedReply, RecordedReplyBeforePurpose, ReplyReadback,
};
use crate::nexus::Locking as _;
use crate::store::{Familial, Store};

impl Familial for InboxRecord {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_inbox_v1"),
            FamilyName::new("communication-inbox"),
            SchemaHash::for_label("communication-inbox-v1"),
        )
    }
}

impl MatrixDefinition for RecordedReplyBeforePurpose {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(1)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-reply-v1")
    }
}

impl MatrixDefinition for RecordedReply {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(2)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-reply-v2")
    }
}

impl UpgradeFrom<RecordedReplyBeforePurpose> for RecordedReply {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(before: RecordedReplyBeforePurpose) -> Decision<Self, Self::Refusal> {
        Decision::Ready(Self {
            message_reference: before.message_reference,
            in_reply_to_reference: before.in_reply_to_reference,
            inbox_sequence: before.inbox_sequence,
            reply_readback: before.reply_readback,
            thread_purpose: ThreadPurpose::Continuation,
        })
    }
}

impl Familial for RecordedReply {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            // The table coordinate stays fixed across the family's formats.
            TableName::new("communication_replies_v1"),
            FamilyName::new("communication-reply"),
            Self::schema_hash(),
        )
        .with_predecessor::<RecordedReplyBeforePurpose>()
    }
}

pub(crate) fn open_replies(
    engine: &mut Engine,
) -> Result<TableReference<RecordedReply>, Diagnostic> {
    match engine.upgrade_table::<RecordedReplyBeforePurpose, _>(RecordedReply::descriptor()) {
        UpgradeOutcome::Upgraded(receipt) => Ok(receipt.table()),
        UpgradeOutcome::AlreadyCurrent(table) => Ok(table),
        UpgradeOutcome::Refused(refusal) => match *refusal.reason() {},
        UpgradeOutcome::Failed(failure) => Err(Diagnostic(format!(
            "the reply receipts could not be upgraded: {failure:?}"
        ))),
    }
}

impl EngineRecord for InboxRecord {
    fn record_key(&self) -> RecordKey {
        reference_key(&self.message_reference)
    }
}

impl EngineRecord for RecordedReply {
    fn record_key(&self) -> RecordKey {
        reference_key(&self.message_reference)
    }
}

fn reference_key(reference: &MessageReference) -> RecordKey {
    RecordKey::new(reference.0.clone())
}

// Only the value's relative order matters; use the store's own commit
// position instead of a second mutable sequence or the sender's clock.
fn sequence(engine: &Engine) -> Result<InboxSequence, Diagnostic> {
    let sequence = engine
        .current_commit_sequence()
        .map_err(|error| error.diagnostic())?;
    i64::try_from(sequence.value())
        .map(InboxSequence)
        .map_err(|error| error.diagnostic())
}

impl Store {
    pub(crate) fn inbox_faculty(
        &self,
        reference: &MessageReference,
    ) -> Result<Option<Faculty>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(self.inbox, reference_key(reference)))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot
            .records()
            .first()
            .map(|record| record.faculty.clone()))
    }

    pub(crate) fn keep_incoming(
        &self,
        message_reference: MessageReference,
        faculty: Faculty,
        subject: Subject,
        text: Text,
    ) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(
                self.inbox,
                reference_key(&message_reference),
            ))
            .map_err(|error| error.diagnostic())?;
        let kept = snapshot.records().first();
        if kept.is_some_and(|existing| existing.text == text) {
            return Ok(());
        }
        let (faculty, subject) = match kept {
            Some(record) => (record.faculty.clone(), record.subject.clone()),
            None => (faculty, subject),
        };
        let entry = InboxRecord {
            message_reference,
            faculty,
            subject,
            text,
            inbox_sequence: sequence(&engine)?,
        };
        let commit = engine.begin_atomic_commit();
        let commit = if kept.is_some() {
            commit.mutate(self.inbox, entry)
        } else {
            commit.assert(self.inbox, entry)
        };
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
        Ok(())
    }

    pub(crate) fn keep_posted_reply(
        &self,
        receipt: MessageReference,
        target: &MessageReference,
        purpose: ThreadPurpose,
    ) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine.begin_atomic_commit().assert(
            self.replies,
            RecordedReply {
                message_reference: receipt,
                in_reply_to_reference: InReplyToReference(target.0.clone()),
                inbox_sequence: sequence(&engine)?,
                reply_readback: ReplyReadback::AwaitingReadback,
                thread_purpose: purpose,
            },
        );
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
        Ok(())
    }

    pub(crate) fn recorded_reply(
        &self,
        receipt: &MessageReference,
    ) -> Result<Option<RecordedReply>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(self.replies, reference_key(receipt)))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot.records().first().cloned())
    }

    pub(crate) fn keep_readback(&self, mut entry: RecordedReply) -> Result<(), Diagnostic> {
        if entry.reply_readback == ReplyReadback::ReadBack {
            return Ok(());
        }
        let engine = self.engine.locked();
        entry.reply_readback = ReplyReadback::ReadBack;
        let commit = engine.begin_atomic_commit().mutate(self.replies, entry);
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
        Ok(())
    }

    pub(crate) fn latest_messages(
        &self,
        room: &RoomId,
        faculty: &Faculty,
        limit: usize,
    ) -> Result<Vec<InboxMessage>, Diagnostic> {
        let engine = self.engine.locked();
        let replies = engine
            .match_records(QueryPlan::all(self.replies))
            .map_err(|error| error.diagnostic())?;
        let mut best = HashMap::new();
        for receipt in replies.records() {
            let rank = |entry: &RecordedReply| {
                (
                    entry.reply_readback == ReplyReadback::ReadBack,
                    entry.inbox_sequence.0,
                )
            };
            best.entry(receipt.in_reply_to_reference.0.as_str())
                .and_modify(|selected: &mut &RecordedReply| {
                    if rank(receipt) > rank(selected) {
                        *selected = receipt;
                    }
                })
                .or_insert(receipt);
        }
        let inbox = engine
            .match_records(QueryPlan::all(self.inbox))
            .map_err(|error| error.diagnostic())?;
        let mut newest: Vec<_> = inbox
            .records()
            .iter()
            .filter(|entry| &entry.faculty == faculty)
            .collect();
        newest.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.inbox_sequence.0));

        let mut messages = Vec::new();
        for entry in newest {
            if messages.len() == limit {
                break;
            }
            let reference = &entry.message_reference;
            if self
                .find_reference(&engine, reference)?
                .is_none_or(|target| target.thread_room.0 != room.0)
            {
                continue;
            }
            let answer_status = match best.get(reference.0.as_str()) {
                None => AnswerStatus::Unanswered,
                Some(receipt) => match receipt.reply_readback {
                    ReplyReadback::AwaitingReadback => {
                        AnswerStatus::ReplyPosted(receipt.message_reference.clone())
                    }
                    ReplyReadback::ReadBack => {
                        AnswerStatus::Answered(receipt.message_reference.clone())
                    }
                },
            };
            messages.push(InboxMessage {
                message_reference: reference.clone(),
                subject: entry.subject.clone(),
                text: entry.text.clone(),
                answer_status,
            });
        }
        Ok(messages)
    }
}
