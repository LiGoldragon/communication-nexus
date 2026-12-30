//! The Nexus's Matrix on matrix-engine: the root of each thing communicated,
//! the room the living is reached in with how far it is heard, and the
//! configuration. The engine has one owner, so every reading and writing
//! goes through one lock.
//!
//! A value set that changes who the living is forgets the room kept, in the
//! same commit: the room was his who was the living before.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use matrix_engine::{
    AtomicCommit, Engine, EngineOpen, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash,
    SchemaVersion, TableDescriptor, TableName, TableReference,
};
use meta_signal_communication_nexus::{Configuration, MediaStorage, Set};
use signal_communication_nexus::{Diagnostic, EventId, MatrixThread, MessageReference};

use crate::configuring::{Applying as _, Rebinding as _};
use crate::diagnosing::Diagnosing as _;
use crate::emission::EventDelivery;
use crate::generated::matrix::{
    AttachmentRecord, CatchUp, Chat, CompletedDelivery, GapStep, InboxRecord, RecordedReply,
    ReferencedMessage, Root, StoredConfiguration, StoredMedia,
};
use crate::nexus::Locking as _;
use crate::referencing::shortest_reference;

const SCHEMA_VERSION: SchemaVersion = SchemaVersion::new(1);
const ROOTS: TableName = TableName::new("communication_roots_v1");
const CHAT: TableName = TableName::new("communication_chat_v1");
const CONFIGURATION: TableName = TableName::new("communication_configuration_v2");
const CHAT_KEY: &str = "chat";
const CONFIGURATION_KEY: &str = "configuration";

/// A root is the post it is the root of.
impl EngineRecord for Root {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.event_id.0.clone())
    }
}

impl EngineRecord for ReferencedMessage {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.message_reference.0.clone())
    }
}

/// The Matrix holds one room.
impl EngineRecord for Chat {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CHAT_KEY)
    }
}

impl EngineRecord for StoredConfiguration {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CONFIGURATION_KEY)
    }
}

impl EngineRecord for StoredMedia {
    fn record_key(&self) -> RecordKey {
        RecordKey::new("media")
    }
}

impl Familial for StoredMedia {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_media_v1"),
            FamilyName::new("communication-media"),
            SchemaHash::for_label("communication-media-v1"),
        )
    }
}

/// A family names itself once, so it is declared and registered alike.
pub trait Familial: Sized {
    fn descriptor() -> TableDescriptor<Self>;
}

impl Familial for Root {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            ROOTS,
            FamilyName::new("communication-root"),
            SchemaHash::for_label("communication-root-v1"),
        )
    }
}

impl Familial for Chat {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CHAT,
            FamilyName::new("communication-chat"),
            SchemaHash::for_label("communication-chat-v1"),
        )
    }
}

impl Familial for StoredConfiguration {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CONFIGURATION,
            FamilyName::new("communication-configuration"),
            SchemaHash::for_label("communication-configuration-v6"),
        )
    }
}

impl Familial for ReferencedMessage {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            TableName::new("communication_references_v1"),
            FamilyName::new("communication-reference"),
            SchemaHash::for_label("communication-reference-v2"),
        )
    }
}

impl EngineRecord for CatchUp {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CHAT_KEY)
    }
}

impl EngineRecord for CompletedDelivery {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.event_id.0.clone())
    }
}

impl EngineRecord for GapStep {
    fn record_key(&self) -> RecordKey {
        // Neither room IDs nor opaque tokens are delimiter-free.
        let room = &self.room_id.0;
        let batch = &self.batch.0;
        let from = &self.from.0.0;
        RecordKey::new(format!(
            "{}:{room}{}:{batch}{from}",
            room.len(),
            batch.len()
        ))
    }
}

macro_rules! intake_family {
    ($record:ty, $table:literal, $family:literal, $schema:literal) => {
        impl Familial for $record {
            fn descriptor() -> TableDescriptor<Self> {
                TableDescriptor::new(
                    TableName::new($table),
                    FamilyName::new($family),
                    SchemaHash::for_label($schema),
                )
            }
        }
    };
}

intake_family!(
    CatchUp,
    "communication_catch_up_v1",
    "communication-catch-up",
    "communication-catch-up-v1"
);
intake_family!(
    CompletedDelivery,
    "communication_delivery_v1",
    "communication-delivery",
    "communication-delivery-v1"
);
intake_family!(
    GapStep,
    "communication_gap_step_v1",
    "communication-gap-step",
    "communication-gap-step-v1"
);

/// The engine, behind its one lock, a reference to each family, and what
/// ends the daemon: a write that failed does, since the engine takes none
/// after it.
pub struct Store {
    pub(crate) engine: Mutex<Engine>,
    pub(crate) inbox: TableReference<InboxRecord>,
    pub(crate) attachments: TableReference<AttachmentRecord>,
    pub(crate) replies: TableReference<RecordedReply>,
    roots: TableReference<Root>,
    pub(crate) references: TableReference<ReferencedMessage>,
    chat: TableReference<Chat>,
    catch_up: TableReference<CatchUp>,
    delivery: TableReference<CompletedDelivery>,
    gap_step: TableReference<GapStep>,
    configuration: TableReference<StoredConfiguration>,
    media: TableReference<StoredMedia>,
    ended: Sender<Result<(), Diagnostic>>,
}

/// A store is opened at its path, every family declared in the open.
pub trait Opening: Sized {
    fn open(path: &Path, ended: Sender<Result<(), Diagnostic>>) -> Result<Self, Diagnostic>;
}

impl Opening for Store {
    fn open(path: &Path, ended: Sender<Result<(), Diagnostic>>) -> Result<Self, Diagnostic> {
        Self::opened(path, ended).map_err(|error| error.diagnostic())
    }
}

impl Store {
    fn opened(path: &Path, ended: Sender<Result<(), Diagnostic>>) -> matrix_engine::Result<Self> {
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION)
                .with_family(&Root::descriptor())
                .with_family(&InboxRecord::descriptor())
                .with_family(&AttachmentRecord::descriptor())
                .with_family(&RecordedReply::descriptor())
                .with_family(&ReferencedMessage::descriptor())
                .with_family(&Chat::descriptor())
                .with_family(&CatchUp::descriptor())
                .with_family(&CompletedDelivery::descriptor())
                .with_family(&GapStep::descriptor())
                .with_family(&StoredConfiguration::descriptor())
                .with_family(&StoredMedia::descriptor()),
        )?;
        Ok(Self {
            inbox: engine.register_table(InboxRecord::descriptor())?,
            attachments: engine.register_table(AttachmentRecord::descriptor())?,
            replies: engine.register_table(RecordedReply::descriptor())?,
            roots: engine.register_table(Root::descriptor())?,
            references: engine.register_table(ReferencedMessage::descriptor())?,
            chat: engine.register_table(Chat::descriptor())?,
            catch_up: engine.register_table(CatchUp::descriptor())?,
            delivery: engine.register_table(CompletedDelivery::descriptor())?,
            gap_step: engine.register_table(GapStep::descriptor())?,
            configuration: engine.register_table(StoredConfiguration::descriptor())?,
            media: engine.register_table(StoredMedia::descriptor())?,
            engine: Mutex::new(engine),
            ended,
        })
    }

    /// One commit. A write that failed ends the daemon.
    pub(crate) fn commit(&self, engine: &Engine, commit: AtomicCommit) -> Result<(), Diagnostic> {
        engine.commit_atomic(commit).map(|_| ()).map_err(|error| {
            let diagnostic = error.diagnostic();
            let _ = self.ended.send(Err(diagnostic.clone()));
            diagnostic
        })
    }
}

impl Store {
    pub(crate) fn media(&self) -> Result<Option<MediaStorage>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::all(self.media))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(None),
            [stored] => Ok(Some(stored.media_storage.clone())),
            _ => Err(Diagnostic("more than one picture storage setting".into())),
        }
    }

    pub(crate) fn keep_media(&self, storage: MediaStorage) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let present = !engine
            .match_records(QueryPlan::all(self.media))
            .map_err(|error| error.diagnostic())?
            .records()
            .is_empty();
        let stored = StoredMedia {
            media_storage: storage,
        };
        let commit = engine.begin_atomic_commit();
        let commit = if present {
            commit.mutate(self.media, stored)
        } else {
            commit.assert(self.media, stored)
        };
        self.commit(&engine, commit)
    }
}

/// What the Nexus keeps and reads back.
pub trait Remembering {
    /// The configuration as it is kept; nothing set before the first value.
    fn configuration(&self) -> Result<Configuration, Diagnostic>;

    /// Keeps one value set, and answers the configuration after it; a
    /// value that changes who the living is forgets the room kept.
    fn configure(&self, set: Set) -> Result<Configuration, Diagnostic>;

    /// The room he is reached in, once one is opened.
    fn chat(&self) -> Result<Option<Chat>, Diagnostic>;

    /// Keeps the room, and how far it is heard.
    fn keep_chat(&self, chat: Chat) -> Result<(), Diagnostic>;

    /// The thing communicated whose thread this post is the root of.
    fn root(&self, event_id: &EventId) -> Result<Option<Root>, Diagnostic>;

    /// Keeps a thing communicated by its thread's root.
    fn keep_root(&self, root: Root) -> Result<(), Diagnostic>;

    /// Keeps one short reference for this event and its exact reply route.
    fn issue_reference(&self, thread: MatrixThread) -> Result<MessageReference, Diagnostic>;

    /// Resolves only the issued spelling, never an arbitrary prefix or a Matrix ID.
    fn referenced_thread(
        &self,
        reference: &MessageReference,
    ) -> Result<Option<MatrixThread>, Diagnostic>;
}

impl Remembering for Store {
    fn configuration(&self) -> Result<Configuration, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::all(self.configuration))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(Configuration {
                credential_option: None,
                living_option: None,
                device_option: None,
                listening_option: None,
                call_timeout_option: None,
                pause_option: None,
                choosing_option: None,
                unthreaded_option: None,
            }),
            [stored] => Ok(stored.configuration.clone()),
            records => Err(Diagnostic(format!(
                "{} configuration records",
                records.len()
            ))),
        }
    }

    fn configure(&self, set: Set) -> Result<Configuration, Diagnostic> {
        let before = self.configuration()?;
        let forget = before.forgets_room(&set);
        let forgotten_chat = forget && self.chat()?.is_some();
        let forgotten_gap = forget && self.catch_up()?.is_some();
        let engine = self.engine.locked();
        let present = !engine
            .match_records(QueryPlan::all(self.configuration))
            .map_err(|error| error.diagnostic())?
            .records()
            .is_empty();
        let configuration = before.applied(set);
        let stored = StoredConfiguration {
            configuration: configuration.clone(),
        };
        let commit = engine.begin_atomic_commit();
        let commit = if present {
            commit.mutate(self.configuration, stored)
        } else {
            commit.assert(self.configuration, stored)
        };
        let commit = if forgotten_chat {
            commit.retract(self.chat, RecordKey::new(CHAT_KEY))
        } else {
            commit
        };
        let commit = if forgotten_gap {
            commit.retract(self.catch_up, RecordKey::new(CHAT_KEY))
        } else {
            commit
        };
        self.commit(&engine, commit)?;
        Ok(configuration)
    }

    fn chat(&self) -> Result<Option<Chat>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(self.chat, RecordKey::new(CHAT_KEY)))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(None),
            [chat] => Ok(Some(chat.clone())),
            records => Err(Diagnostic(format!("{} chat records", records.len()))),
        }
    }

    fn keep_chat(&self, chat: Chat) -> Result<(), Diagnostic> {
        let present = self.chat()?.is_some();
        let engine = self.engine.locked();
        let commit = engine.begin_atomic_commit();
        let commit = if present {
            commit.mutate(self.chat, chat)
        } else {
            commit.assert(self.chat, chat)
        };
        self.commit(&engine, commit)
    }

    fn root(&self, event_id: &EventId) -> Result<Option<Root>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::key(
                self.roots,
                RecordKey::new(event_id.0.clone()),
            ))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(None),
            [root] => Ok(Some(root.clone())),
            records => Err(Diagnostic(format!(
                "{} roots under {}",
                records.len(),
                event_id.0
            ))),
        }
    }

    /// A root is kept once: the homeserver names every post anew.
    fn keep_root(&self, root: Root) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine.begin_atomic_commit().assert(self.roots, root);
        self.commit(&engine, commit)
    }

    fn issue_reference(&self, thread: MatrixThread) -> Result<MessageReference, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::all(self.references))
            .map_err(|error| error.diagnostic())?;
        let records = snapshot.records();
        if let Some(kept) = records
            .iter()
            .find(|record| record.matrix_thread.reply_to == thread.reply_to)
        {
            return Ok(kept.message_reference.clone());
        }
        let occupied: HashSet<_> = records
            .iter()
            .map(|record| record.message_reference.0.as_str())
            .collect();
        let reference = shortest_reference(&thread.reply_to, |prefix| occupied.contains(prefix));
        let commit = engine.begin_atomic_commit().assert(
            self.references,
            ReferencedMessage {
                message_reference: reference.clone(),
                matrix_thread: thread,
            },
        );
        self.commit(&engine, commit)?;
        Ok(reference)
    }

    fn referenced_thread(
        &self,
        reference: &MessageReference,
    ) -> Result<Option<MatrixThread>, Diagnostic> {
        self.find_reference(&self.engine.locked(), reference)
    }
}

impl Store {
    pub(crate) fn catch_up(&self) -> Result<Option<CatchUp>, Diagnostic> {
        let engine = self.engine.locked();
        let found = engine
            .match_records(QueryPlan::key(self.catch_up, RecordKey::new(CHAT_KEY)))
            .map_err(|error| error.diagnostic())?;
        Ok(found.records().first().cloned())
    }

    pub(crate) fn begin_catch_up(&self, gap: CatchUp) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        self.commit(
            &engine,
            engine.begin_atomic_commit().assert(self.catch_up, gap),
        )
    }

    pub(crate) fn consumed(&self, step: &GapStep) -> Result<bool, Diagnostic> {
        let found = self
            .engine
            .locked()
            .match_records(QueryPlan::key(self.gap_step, step.record_key()))
            .map_err(|error| error.diagnostic())?;
        Ok(!found.records().is_empty())
    }

    pub(crate) fn advance_gap(&self, step: GapStep, gap: CatchUp) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine
            .begin_atomic_commit()
            .assert(self.gap_step, step)
            .mutate(self.catch_up, gap);
        self.commit(&engine, commit)
    }

    /// Close the pending gap. An ordinary catch-up advances Chat in the
    /// same commit; a recovered gap leaves the independently kept cursor.
    pub(crate) fn close_gap(&self, chat: Option<Chat>) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine
            .begin_atomic_commit()
            .retract(self.catch_up, RecordKey::new(CHAT_KEY));
        let commit = match chat {
            Some(chat) => commit.mutate(self.chat, chat),
            None => commit,
        };
        self.commit(&engine, commit)
    }

    pub(crate) fn completed(&self, event: &EventId) -> Result<bool, Diagnostic> {
        let found = self
            .engine
            .locked()
            .match_records(QueryPlan::key(
                self.delivery,
                RecordKey::new(event.0.clone()),
            ))
            .map_err(|error| error.diagnostic())?;
        Ok(!found.records().is_empty())
    }

    pub(crate) fn keep_delivery(
        &self,
        event_id: EventId,
        event_delivery: EventDelivery,
    ) -> Result<(), Diagnostic> {
        let engine = self.engine.locked();
        let commit = engine.begin_atomic_commit().assert(
            self.delivery,
            CompletedDelivery {
                event_id,
                event_delivery,
            },
        );
        self.commit(&engine, commit)
    }
}

impl Store {
    /// The reference issued for this event.
    pub(crate) fn reference_of(
        &self,
        event: &EventId,
    ) -> Result<Option<MessageReference>, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::all(self.references))
            .map_err(|error| error.diagnostic())?;
        Ok(snapshot
            .records()
            .iter()
            .find(|record| record.matrix_thread.reply_to.0 == event.0)
            .map(|record| record.message_reference.clone()))
    }

    pub(crate) fn find_reference(
        &self,
        engine: &Engine,
        reference: &MessageReference,
    ) -> Result<Option<MatrixThread>, Diagnostic> {
        let snapshot = engine
            .match_records(QueryPlan::key(
                self.references,
                RecordKey::new(reference.0.clone()),
            ))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(None),
            [record] => Ok(Some(record.matrix_thread.clone())),
            _ => Err(Diagnostic("duplicate message reference".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emission::RoomId;
    use crate::referencing::message_at;

    #[test]
    fn event_prefixes_are_exact_and_grow_only_on_collision() {
        let room = RoomId("!test:example.org".into());
        let make = |event: &str| message_at(&room, None, &EventId(event.into()));
        let path = std::env::temp_dir().join(format!(
            "communication-reference-reopen-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir(&path).unwrap();
        let matrix = path.join("memory");
        let samples = [
            ("Ab-_", "$Ab-_rest"),
            ("Ab-_r", "$Ab-_read"),
            ("Ab-_re", "$Ab-_reveal"),
            ("ab-_", "$ab-_lower"),
            ("0001", "$0001gL9"),
            ("1504", "$1504:example.org"),
            ("$ab", "$ab"),
        ];
        {
            let store = Store::open(&matrix, std::sync::mpsc::channel().0).unwrap();
            for (reference, event) in samples {
                let target = make(event);
                assert_eq!(store.issue_reference(target).unwrap().0, reference);
            }
        }
        {
            let store = Store::open(&matrix, std::sync::mpsc::channel().0).unwrap();
            for (handle, event) in samples {
                let target = make(event);
                let reference = MessageReference(handle.into());
                assert_eq!(store.issue_reference(target.clone()).unwrap(), reference);
                assert_eq!(store.referenced_thread(&reference).unwrap(), Some(target));
            }
            for invalid in ["Ab-", "Ab-_res", "aB-_", "001", "$Ab-_rest", "0"] {
                assert_eq!(
                    store
                        .referenced_thread(&MessageReference(invalid.into()))
                        .unwrap(),
                    None
                );
            }
            assert_eq!(
                store.issue_reference(make("$Ab-_space")).unwrap().0,
                "Ab-_s"
            );
        }
        std::fs::remove_dir_all(&path).unwrap();
    }
}
