//! The Nexus's Matrix on matrix-engine: the root of each thing communicated,
//! the room the living is reached in with how far it is heard, and the
//! configuration. The engine has one owner, so every reading and writing
//! goes through one lock.

use std::path::Path;
use std::sync::Mutex;

use matrix_engine::{
    Engine, EngineOpen, EngineRecord, FamilyName, QueryPlan, RecordKey, SchemaHash, SchemaVersion,
    TableDescriptor, TableName, TableReference,
};
use meta_signal_communication_nexus::{Configuration, Set};
use signal_communication_nexus::{Diagnostic, EventId};

use crate::configuring::Applying as _;
use crate::diagnosing::Diagnosing as _;
use crate::generated::matrix::{Chat, Root, StoredConfiguration};
use crate::nexus::Locking as _;

const SCHEMA_VERSION: SchemaVersion = SchemaVersion::new(1);
const ROOTS: TableName = TableName::new("communication_roots_v1");
const CHAT: TableName = TableName::new("communication_chat_v1");
const CONFIGURATION: TableName = TableName::new("communication_configuration_v1");
const CHAT_KEY: &str = "chat";
const CONFIGURATION_KEY: &str = "configuration";

/// A root is the post it is the root of.
impl EngineRecord for Root {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(self.event_id.0.clone())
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
            SchemaHash::for_label("communication-configuration-v1"),
        )
    }
}

/// The engine, behind its one lock, and a reference to each family.
pub struct Store {
    engine: Mutex<Engine>,
    roots: TableReference<Root>,
    chat: TableReference<Chat>,
    configuration: TableReference<StoredConfiguration>,
}

/// A store is opened at its path, every family declared in the open.
pub trait Opening: Sized {
    fn open(path: &Path) -> Result<Self, Diagnostic>;
}

impl Opening for Store {
    fn open(path: &Path) -> Result<Self, Diagnostic> {
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory).map_err(|error| error.diagnostic())?;
        }
        let mut engine = Engine::open(
            EngineOpen::new(path, SCHEMA_VERSION)
                .with_family(&Root::descriptor())
                .with_family(&Chat::descriptor())
                .with_family(&StoredConfiguration::descriptor()),
        )
        .map_err(|error| error.diagnostic())?;
        let roots = engine
            .register_table(Root::descriptor())
            .map_err(|error| error.diagnostic())?;
        let chat = engine
            .register_table(Chat::descriptor())
            .map_err(|error| error.diagnostic())?;
        let configuration = engine
            .register_table(StoredConfiguration::descriptor())
            .map_err(|error| error.diagnostic())?;
        Ok(Self {
            engine: Mutex::new(engine),
            roots,
            chat,
            configuration,
        })
    }
}

/// What the Nexus keeps and reads back.
pub trait Remembering {
    /// The configuration as it is kept; nothing set before the first value.
    fn configuration(&self) -> Result<Configuration, Diagnostic>;

    /// Keeps one value set, and answers the configuration after it.
    fn configure(&self, set: Set) -> Result<Configuration, Diagnostic>;

    /// The room he is reached in, once one is opened.
    fn chat(&self) -> Result<Option<Chat>, Diagnostic>;

    /// Keeps the room, and how far it is heard.
    fn keep_chat(&self, chat: Chat) -> Result<(), Diagnostic>;

    /// The thing communicated whose thread this post is the root of.
    fn root(&self, event_id: &EventId) -> Result<Option<Root>, Diagnostic>;

    /// Keeps a thing communicated by its thread's root.
    fn keep_root(&self, root: Root) -> Result<(), Diagnostic>;
}

impl Remembering for Store {
    fn configuration(&self) -> Result<Configuration, Diagnostic> {
        let engine = self.engine.locked();
        let snapshot = engine
            .match_records(QueryPlan::all(self.configuration))
            .map_err(|error| error.diagnostic())?;
        match snapshot.records() {
            [] => Ok(Configuration {
                text_budget_option: None,
                credential_option: None,
                secret_reader_option: None,
                living_option: None,
                device_option: None,
                flow_program_option: None,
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
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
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
        engine
            .commit_atomic(commit)
            .map(|_| ())
            .map_err(|error| error.diagnostic())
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
        engine
            .commit_atomic(commit)
            .map(|_| ())
            .map_err(|error| error.diagnostic())
    }
}
