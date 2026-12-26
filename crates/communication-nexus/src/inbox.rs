//! The latest addressed words and the evidence for answers to them.
//! Flow delivery is only a notification; it does not constitute a reply.

use matrix_engine::{
    Engine, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash, TableDescriptor, TableName,
};
use signal_communication_nexus::{
    AnswerStatus, Attachment, Diagnostic, EventId, Faculty, InReplyToReference, InboxMessage,
    MessageReference, Subject, Text,
};

use crate::diagnosing::Diagnosing as _;
use crate::emission::{RoomId, ThreadPurpose};
use crate::generated::matrix::{
    AttachmentRecord, InboxRecord, InboxSequence, RecordedReply, ReplyReadback,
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

impl Familial for RecordedReply {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_replies_v1"),
            FamilyName::new("communication-reply"),
            SchemaHash::for_label("communication-reply-v2"),
        )
    }
}

impl Familial for AttachmentRecord {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_attachments_v1"),
            FamilyName::new("communication-attachment"),
            SchemaHash::for_label("communication-attachment-v1"),
        )
    }
}

impl EngineRecord for AttachmentRecord {
    fn record_key(&self) -> RecordKey {
        reference_key(&self.message_reference)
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

impl Store {
    /// Only the value's relative order matters; use the store's own commit
    /// position instead of a second mutable sequence or the sender's clock.
    pub(crate) fn sequence(&self) -> Result<InboxSequence, Diagnostic> {
        let sequence = self
            .engine
            .locked()
            .current_commit_sequence()
            .map_err(|error| error.diagnostic())?;
        i64::try_from(sequence.value())
            .map(InboxSequence)
            .map_err(|error| error.diagnostic())
    }

    /// A message of his that is kept.
    pub(crate) fn inbox_record(
        &self,
        reference: &MessageReference,
    ) -> Result<Option<InboxRecord>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(self.inbox, reference_key(reference)))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot.records().first().cloned())
    }

    /// The message of his that this event is.
    pub(crate) fn heard(&self, event: &EventId) -> Result<Option<InboxRecord>, Diagnostic> {
        match self.reference_of(event)? {
            Some(reference) => self.inbox_record(&reference),
            None => Ok(None),
        }
    }

    fn attachment(
        &self,
        engine: &Engine,
        reference: &MessageReference,
    ) -> Result<Option<Attachment>, Diagnostic> {
        let snapshot = engine
            .match_records(QueryPlan::key(self.attachments, reference_key(reference)))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot
            .records()
            .first()
            .map(|record| record.attachment.clone()))
    }

    /// Keeps his words, and what he sent beside them; an edit of his replaces
    /// both, and is newer than every answer to the words before it.
    pub(crate) fn keep_incoming(
        &self,
        message_reference: MessageReference,
        faculty: Faculty,
        subject: Subject,
        text: Text,
        attachment_option: Option<Attachment>,
    ) -> Result<(), Diagnostic> {
        let kept = self.inbox_record(&message_reference)?;
        let inbox_sequence = self.sequence()?;
        let engine = self.engine.locked();
        let kept_attachment = self.attachment(&engine, &message_reference)?;
        if kept.as_ref().is_some_and(|kept| kept.text == text)
            && kept_attachment == attachment_option
        {
            return Ok(());
        }
        let key = reference_key(&message_reference);
        let entry = InboxRecord {
            message_reference: message_reference.clone(),
            faculty,
            subject,
            text,
            inbox_sequence,
        };
        let commit = engine.begin_atomic_commit();
        let commit = match kept {
            Some(_) => commit.mutate(self.inbox, entry),
            None => commit.assert(self.inbox, entry),
        };
        let record = |attachment| AttachmentRecord {
            message_reference,
            attachment,
        };
        let commit = match (kept_attachment, attachment_option) {
            (None, None) => commit,
            (None, Some(attachment)) => commit.assert(self.attachments, record(attachment)),
            (Some(_), Some(attachment)) => commit.mutate(self.attachments, record(attachment)),
            (Some(_), None) => commit.retract(self.attachments, key),
        };
        self.commit(&engine, commit)
    }

    pub(crate) fn keep_posted_reply(
        &self,
        receipt: MessageReference,
        target: &MessageReference,
        inbox_sequence: InboxSequence,
        purpose: ThreadPurpose,
    ) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine.begin_atomic_commit().assert(
            self.replies,
            RecordedReply {
                message_reference: receipt,
                in_reply_to_reference: InReplyToReference(target.0.clone()),
                inbox_sequence,
                reply_readback: ReplyReadback::AwaitingReadback,
                thread_purpose: purpose,
            },
        );
        self.commit(&engine, commit)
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
        self.commit(&engine, commit)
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
            // A reply posted before his words as they are now does not
            // answer them.
            let answer = replies
                .records()
                .iter()
                .filter(|reply| {
                    reply.in_reply_to_reference.0 == reference.0
                        && reply.inbox_sequence.0 > entry.inbox_sequence.0
                })
                .max_by_key(|reply| {
                    (
                        reply.reply_readback == ReplyReadback::ReadBack,
                        reply.inbox_sequence.0,
                    )
                });
            let answer_status = match answer {
                None => AnswerStatus::Unanswered,
                Some(reply) => match reply.reply_readback {
                    ReplyReadback::AwaitingReadback => {
                        AnswerStatus::ReplyPosted(reply.message_reference.clone())
                    }
                    ReplyReadback::ReadBack => {
                        AnswerStatus::Answered(reply.message_reference.clone())
                    }
                },
            };
            messages.push(InboxMessage {
                message_reference: reference.clone(),
                subject: entry.subject.clone(),
                text: entry.text.clone(),
                attachment_option: self.attachment(&engine, reference)?,
                answer_status,
            });
        }
        Ok(messages)
    }
}
