//! Change the names of already-kept posts without changing what was heard,
//! answered or posted. Nothing from this upgrade enters the hearing.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use matrix_engine::{
    AtomicCommit, Decision, Engine, EngineRecord, EngineStoredRecord, FamilyName, MatrixDefinition,
    MatrixUpgrades as _, MatrixVersion, QueryPlan, RecordKey, SchemaHash, TableDescriptor,
    TableName, TableReference, UpgradeFrom, UpgradeOutcome,
};
use rkyv::api::high::HighDeserializer;
use rkyv::bytecheck::CheckBytes;
use rkyv::rancor::{self, Strategy};
use rkyv::validation::{Validator, archive::ArchiveValidator, shared::SharedValidator};
use signal_communication_nexus::{Diagnostic, InReplyToReference, MessageReference};

use crate::diagnosing::Diagnosing as _;
use crate::generated::matrix::{
    ReferenceFormat, ReferencedMessage, ReferencedMessageBeforePrefixes,
};
use crate::intake::KeepsIntake as _;
use crate::nexus::Locking as _;
use crate::referencing::shortest_reference;
use crate::store::{Familial, Store};

const REFERENCES: TableName = TableName::new("communication_references_v1");

impl MatrixDefinition for ReferencedMessageBeforePrefixes {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(1)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-reference-v1")
    }
}

impl MatrixDefinition for ReferencedMessage {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(2)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-reference-v2")
    }
}

impl UpgradeFrom<ReferencedMessageBeforePrefixes> for ReferencedMessage {
    type Refusal = Infallible;

    fn upgrade_from(before: ReferencedMessageBeforePrefixes) -> Decision<Self, Self::Refusal> {
        // Matrix Engine's family evolution preserves each old physical key.
        // This declares the format boundary to old executables. The new
        // keys and all their links are installed together before serving.
        Decision::Ready(Self {
            message_reference: before.message_reference,
            matrix_thread: before.matrix_thread,
        })
    }
}

impl Familial for ReferencedMessage {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            REFERENCES,
            FamilyName::new("communication-reference"),
            Self::schema_hash(),
        )
        .with_predecessor::<ReferencedMessageBeforePrefixes>()
    }
}

pub(crate) fn open_references(
    engine: &mut Engine,
) -> Result<TableReference<ReferencedMessage>, Diagnostic> {
    match engine
        .upgrade_table::<ReferencedMessageBeforePrefixes, _>(ReferencedMessage::descriptor())
    {
        UpgradeOutcome::Upgraded(receipt) => Ok(receipt.table()),
        UpgradeOutcome::AlreadyCurrent(table) => Ok(table),
        UpgradeOutcome::Refused(refusal) => match *refusal.reason() {},
        UpgradeOutcome::Failed(failure) => Err(Diagnostic(format!(
            "the message reference family could not be upgraded: {failure:?}"
        ))),
    }
}

impl EngineRecord for ReferenceFormat {
    fn record_key(&self) -> RecordKey {
        RecordKey::new("reference-format")
    }
}

impl Familial for ReferenceFormat {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_reference_format_v1"),
            FamilyName::new("communication-reference-format"),
            SchemaHash::for_label("communication-reference-format-v1"),
        )
    }
}

/// The old spelling locates the event only during the rewrite. No aliases
/// survive to become a second way of addressing a post.
struct Prefixes {
    renamed: BTreeMap<String, MessageReference>,
    messages: Vec<ReferencedMessage>,
}

impl Prefixes {
    fn from_kept(kept: &[ReferencedMessage]) -> Result<Self, Diagnostic> {
        // Stable order when assigning prefixes to already-kept posts. No
        // dependence on the old allocation rule or on table enumeration.
        let mut by_event: Vec<_> = kept.iter().collect();
        by_event.sort_unstable_by(|one, another| {
            one.matrix_thread
                .reply_to
                .0
                .cmp(&another.matrix_thread.reply_to.0)
        });
        let mut messages: Vec<ReferencedMessage> = Vec::new();
        let mut renamed = BTreeMap::new();
        let mut held = BTreeSet::new();
        for old in by_event {
            let thread = &old.matrix_thread;
            let reference = if let Some(existing) = messages
                .last()
                .filter(|existing| existing.matrix_thread.reply_to == thread.reply_to)
            {
                if &existing.matrix_thread != thread {
                    return Err(Diagnostic(
                        "a kept Matrix event has conflicting reply routes".into(),
                    ));
                }
                existing.message_reference.clone()
            } else {
                let reference =
                    shortest_reference(&thread.reply_to, |prefix| held.contains(prefix))?;
                held.insert(reference.0.clone());
                messages.push(ReferencedMessage {
                    message_reference: reference.clone(),
                    matrix_thread: thread.clone(),
                });
                reference
            };
            renamed.insert(old.message_reference.0.clone(), reference);
        }
        Ok(Self { renamed, messages })
    }

    fn of(&self, old: &str) -> Result<MessageReference, Diagnostic> {
        self.renamed.get(old).cloned().ok_or_else(|| {
            Diagnostic("a kept message record refers to an event that was not kept".into())
        })
    }
}

/// Matrix Engine accepts one write per table/key in an atomic commit. A
/// reassignment at a coordinate belonging to both sets is a mutation, not
/// a retract followed by an assert.
fn replace_records<Record>(
    mut commit: AtomicCommit,
    table: TableReference<Record>,
    before: &[Record],
    after: Vec<Record>,
) -> Result<AtomicCommit, Diagnostic>
where
    Record: EngineStoredRecord + PartialEq + Send + Sync + 'static,
    Record::Archived: rkyv::Deserialize<Record, HighDeserializer<rancor::Error>>
        + for<'validation> CheckBytes<
            Strategy<Validator<ArchiveValidator<'validation>, SharedValidator>, rancor::Error>,
        >,
{
    let mut before: BTreeMap<_, _> = before
        .iter()
        .map(|record| (record.record_key(), record))
        .collect();
    let mut installed = BTreeSet::new();
    for record in after {
        let key = record.record_key();
        if !installed.insert(key.clone()) {
            return Err(Diagnostic(
                "two kept message records would acquire the same key".into(),
            ));
        }
        commit = match before.remove(&key) {
            None => commit.assert(table, record),
            Some(old) if old != &record => commit.mutate(table, record),
            Some(_) => commit,
        };
    }
    for key in before.into_keys() {
        commit = commit.retract(table, key);
    }
    Ok(commit)
}

impl Store {
    pub(crate) fn upgrade_reference_format(
        &self,
        format: TableReference<ReferenceFormat>,
    ) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let current = ReferenceFormat::EventPrefixes;
        let read = engine
            .match_records(QueryPlan::key(format, current.record_key()))
            .map_err(|error| error.diagnostic())?;
        if read.records() == std::slice::from_ref(&current) {
            return Ok(());
        }
        let references = engine
            .match_records(QueryPlan::all(self.references))
            .map_err(|error| error.diagnostic())?;
        let prefixes = Prefixes::from_kept(references.records())?;
        let inbox = engine
            .match_records(QueryPlan::all(self.inbox))
            .map_err(|error| error.diagnostic())?;
        let new_inbox = inbox
            .records()
            .iter()
            .cloned()
            .map(|mut entry| {
                entry.message_reference = prefixes.of(&entry.message_reference.0)?;
                Ok(entry)
            })
            .collect::<Result<Vec<_>, Diagnostic>>()?;
        let replies = engine
            .match_records(QueryPlan::all(self.replies))
            .map_err(|error| error.diagnostic())?;
        let new_replies = replies
            .records()
            .iter()
            .cloned()
            .map(|mut receipt| {
                receipt.message_reference = prefixes.of(&receipt.message_reference.0)?;
                receipt.in_reply_to_reference =
                    InReplyToReference(prefixes.of(&receipt.in_reply_to_reference.0)?.0);
                Ok(receipt)
            })
            .collect::<Result<Vec<_>, Diagnostic>>()?;

        // The marker is written with the rekey. An interruption after the
        // family fence but before this commit leaves the rewrite still due.
        let commit = engine.begin_atomic_commit();
        let mut commit = match read.records() {
            [] => commit.assert(format, current),
            [ReferenceFormat::Counters] => commit.mutate(format, current),
            _ => {
                return Err(Diagnostic(
                    "the message reference format was not recognized".into(),
                ));
            }
        };
        if let Some(mut intake) = self.kept_intake(&engine)? {
            let former = &intake.quarantined_messages.0;
            let renamed = former
                .iter()
                .map(|reference| prefixes.of(&reference.0))
                .collect::<Result<Vec<_>, _>>()?;
            if &renamed != former {
                intake.quarantined_messages.0 = renamed;
                commit = commit.mutate(self.intake, intake);
            }
        }
        let commit = replace_records(commit, self.inbox, inbox.records(), new_inbox)?;
        let commit = replace_records(commit, self.replies, replies.records(), new_replies)?;
        let commit = replace_records(
            commit,
            self.references,
            references.records(),
            prefixes.messages,
        )?;
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use meta_signal_communication_nexus::{IntakeContinuity, IntakeMode, QuarantinedMessages};
    use signal_communication_nexus::{AnswerStatus, Domain, EventId, Faculty, Role, Subject, Text};

    use crate::emission::{Batch, RoomId, ThreadPurpose};
    use crate::generated::matrix::{Chat, ReplyReadback, StoredIntake};
    use crate::referencing::message_at;
    use crate::store::{Opening as _, Remembering as _};

    use super::*;

    #[test]
    fn reopening_after_the_family_fence_updates_all_links_once() {
        let path = std::env::temp_dir().join(format!(
            "communication-reference-upgrade-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        let matrix = path.join("memory");
        let room = RoomId("!test:example.org".into());
        let faculty = Faculty {
            role: Role("Direction".into()),
            domain: Domain("System".into()),
        };
        let question = MessageReference("0".into());
        let reply = MessageReference("m99ac1234".into());
        let target = message_at(&room, None, &EventId("$Ab-_alpha".into()));
        let mut route = target.clone();
        route.reply_to.0 = "$Ab-_beta".into();
        let chat = Chat {
            room_id: room.clone(),
            batch_option: Some(Batch("kept-cursor".into())),
        };
        let prior;
        {
            let store = Store::open(&matrix).unwrap();
            store.keep_chat(chat.clone()).unwrap();
            store
                .keep_incoming(
                    question.clone(),
                    faculty.clone(),
                    Subject("topic".into()),
                    Text("words".into()),
                )
                .unwrap();
            store
                .keep_posted_reply(reply.clone(), &question, ThreadPurpose::DirectReply)
                .unwrap();
            let receipt = store.recorded_reply(&reply).unwrap().unwrap();
            store.keep_readback(receipt).unwrap();
            let engine = store.engine.locked();
            let format = ReferenceFormat::descriptor();
            let format_table = TableReference::new(*format.name());
            // Old payloads can still be present with the new family identity
            // if the process exited immediately after declaring the edge.
            engine
                .commit_atomic(
                    engine
                        .begin_atomic_commit()
                        .retract::<ReferenceFormat>(
                            format_table,
                            ReferenceFormat::EventPrefixes.record_key(),
                        )
                        .assert(
                            store.references,
                            ReferencedMessage {
                                matrix_thread: target.clone(),
                                message_reference: question.clone(),
                            },
                        )
                        .assert(
                            store.references,
                            ReferencedMessage {
                                matrix_thread: route.clone(),
                                message_reference: reply.clone(),
                            },
                        )
                        .assert(
                            store.intake,
                            StoredIntake {
                                intake_mode: IntakeMode::Held,
                                intake_continuity: IntakeContinuity::CheckpointKept,
                                quarantined_messages: QuarantinedMessages(vec![question.clone()]),
                                ..StoredIntake::default()
                            },
                        ),
                )
                .unwrap();
            prior = engine.current_commit_sequence().unwrap().value();
        }

        for _ in 0..2 {
            let store = Store::open(&matrix).unwrap();
            let canonical_question = MessageReference("Ab-_".into());
            let canonical_reply = MessageReference("Ab-_b".into());
            assert_eq!(store.chat().unwrap(), Some(chat.clone()));
            assert_eq!(store.referenced_thread(&question).unwrap(), None);
            assert_eq!(store.referenced_thread(&reply).unwrap(), None);
            assert_eq!(
                store.referenced_thread(&canonical_question).unwrap(),
                Some(target.clone())
            );
            assert_eq!(
                store.referenced_thread(&canonical_reply).unwrap(),
                Some(route.clone())
            );
            let messages = store.latest_messages(&room, &faculty, 1).unwrap();
            assert_eq!(messages[0].message_reference, canonical_question);
            assert_eq!(messages[0].text.0, "words");
            assert_eq!(
                messages[0].answer_status,
                AnswerStatus::Answered(canonical_reply.clone())
            );
            let receipt = store.recorded_reply(&canonical_reply).unwrap().unwrap();
            assert_eq!(receipt.in_reply_to_reference.0, canonical_question.0);
            assert_eq!(receipt.reply_readback, ReplyReadback::ReadBack);
            assert_eq!(receipt.thread_purpose, ThreadPurpose::DirectReply);
            let engine = store.engine.locked();
            let intake = store.kept_intake(&engine).unwrap().unwrap();
            assert_eq!(intake.intake_mode, IntakeMode::Held);
            assert_eq!(intake.intake_continuity, IntakeContinuity::CheckpointKept);
            assert_eq!(intake.quarantined_messages.0, vec![canonical_question]);
            assert_eq!(engine.current_commit_sequence().unwrap().value(), prior + 1);
        }
        std::fs::remove_dir_all(&path).unwrap();
    }
}
