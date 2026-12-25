//! The Nexus's Matrix on matrix-engine: the root of each thing communicated,
//! the room the living is reached in with how far it is heard, and the
//! configuration. The engine has one owner, so every reading and writing
//! goes through one lock.
//!
//! The configuration as 0.3 kept it, before the renderer, and as 0.4 kept
//! it, before the Matrix client and the output limit, is upgraded on open:
//! every value kept, each one it did not have unset. The v3 configuration
//! drops its output limit: process calls use the shared Signal limit.
//!
//! A value set that changes who the living is forgets the room kept, in the
//! same commit: the room was his who was the living before.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use matrix_engine::{
    Decision, Engine, EngineOpen, EngineRecord, FamilyName, MatrixDefinition, MatrixUpgrades as _,
    MatrixVersion, QueryPlan, RecordKey, SchemaHash, SchemaVersion, TableDescriptor, TableName,
    TableReference, UpgradeFrom, UpgradeOutcome,
};
use meta_signal_communication_nexus::{
    CallTimeout, Choosing, Configuration, Credential, Device, FlowProgram, Listening, Living,
    MatrixClient, MediaStorage, Pause, Renderer, SecretReader, Set, TextBudget, Unthreaded,
};
use signal_communication_nexus::{Diagnostic, EventId, MatrixThread, MessageReference};

use crate::configuring::{Applying as _, Rebinding as _};
use crate::diagnosing::Diagnosing as _;
use crate::generated::matrix::{
    Chat, InboxRecord, ReconciliationReceipt, RecordedReply, ReferenceFormat, ReferencedMessage,
    Root, StoredConfiguration, StoredIntake, StoredMedia, UnknownPublicOutcome,
};
use crate::inbox::open_replies;
use crate::intake::RunningIntake;
use crate::nexus::Locking as _;
use crate::reference_migration::open_references;
use crate::referencing::shortest_reference;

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

/// The configuration with the Matrix client and no separate output limit.
impl MatrixDefinition for StoredConfiguration {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(4)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-configuration-v4")
    }
}

/// The previous limit is carried only by the predecessor's archive.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PreviousOutputLimit(pub i64);

/// Configuration in v3, in its original field order.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationWithOutputLimit {
    pub text_budget_option: Option<TextBudget>,
    pub credential_option: Option<Credential>,
    pub secret_reader_option: Option<SecretReader>,
    pub living_option: Option<Living>,
    pub device_option: Option<Device>,
    pub flow_program_option: Option<FlowProgram>,
    pub listening_option: Option<Listening>,
    pub call_timeout_option: Option<CallTimeout>,
    pub pause_option: Option<Pause>,
    pub choosing_option: Option<Choosing>,
    pub unthreaded_option: Option<Unthreaded>,
    pub renderer_option: Option<Renderer>,
    pub matrix_client_option: Option<MatrixClient>,
    pub output_limit_option: Option<PreviousOutputLimit>,
}

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StoredConfigurationWithOutputLimit {
    pub configuration: ConfigurationWithOutputLimit,
}

impl EngineRecord for StoredConfigurationWithOutputLimit {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CONFIGURATION_KEY)
    }
}

impl MatrixDefinition for StoredConfigurationWithOutputLimit {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(3)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-configuration-v3")
    }
}

impl Familial for StoredConfigurationWithOutputLimit {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CONFIGURATION,
            FamilyName::new("communication-configuration"),
            Self::schema_hash(),
        )
    }
}

impl UpgradeFrom<StoredConfigurationWithOutputLimit> for StoredConfiguration {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(before: StoredConfigurationWithOutputLimit) -> Decision<Self, Self::Refusal> {
        let before = before.configuration;
        Decision::Ready(Self {
            configuration: Configuration {
                text_budget_option: before.text_budget_option,
                credential_option: before.credential_option,
                secret_reader_option: before.secret_reader_option,
                living_option: before.living_option,
                device_option: before.device_option,
                flow_program_option: before.flow_program_option,
                listening_option: before.listening_option,
                call_timeout_option: before.call_timeout_option,
                pause_option: before.pause_option,
                choosing_option: before.choosing_option,
                unthreaded_option: before.unthreaded_option,
                renderer_option: before.renderer_option,
                matrix_client_option: before.matrix_client_option,
            },
        })
    }
}

/// `Configuration` as Meta Signal Communication 0.4 and 0.5 laid it out,
/// with the renderer and before the Matrix client.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationBeforeMatrixClient {
    pub text_budget_option: Option<TextBudget>,
    pub credential_option: Option<Credential>,
    pub secret_reader_option: Option<SecretReader>,
    pub living_option: Option<Living>,
    pub device_option: Option<Device>,
    pub flow_program_option: Option<FlowProgram>,
    pub listening_option: Option<Listening>,
    pub call_timeout_option: Option<CallTimeout>,
    pub pause_option: Option<Pause>,
    pub choosing_option: Option<Choosing>,
    pub unthreaded_option: Option<Unthreaded>,
    pub renderer_option: Option<Renderer>,
}

/// The configuration as 0.4 kept it.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StoredConfigurationBeforeMatrixClient {
    pub configuration: ConfigurationBeforeMatrixClient,
}

impl EngineRecord for StoredConfigurationBeforeMatrixClient {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CONFIGURATION_KEY)
    }
}

impl MatrixDefinition for StoredConfigurationBeforeMatrixClient {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(2)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-configuration-v2")
    }
}

/// Every value kept; the Matrix client is set afterwards.
impl UpgradeFrom<StoredConfigurationBeforeMatrixClient> for StoredConfiguration {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(
        before: StoredConfigurationBeforeMatrixClient,
    ) -> Decision<Self, Self::Refusal> {
        let before = before.configuration;
        Decision::Ready(Self {
            configuration: Configuration {
                text_budget_option: before.text_budget_option,
                credential_option: before.credential_option,
                secret_reader_option: before.secret_reader_option,
                living_option: before.living_option,
                device_option: before.device_option,
                flow_program_option: before.flow_program_option,
                listening_option: before.listening_option,
                call_timeout_option: before.call_timeout_option,
                pause_option: before.pause_option,
                choosing_option: before.choosing_option,
                unthreaded_option: before.unthreaded_option,
                renderer_option: before.renderer_option,
                matrix_client_option: None,
            },
        })
    }
}

/// `Configuration` as Meta Signal Communication 0.3 laid it out, before the
/// renderer.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationBeforeRenderer {
    pub text_budget_option: Option<TextBudget>,
    pub credential_option: Option<Credential>,
    pub secret_reader_option: Option<SecretReader>,
    pub living_option: Option<Living>,
    pub device_option: Option<Device>,
    pub flow_program_option: Option<FlowProgram>,
    pub listening_option: Option<Listening>,
    pub call_timeout_option: Option<CallTimeout>,
    pub pause_option: Option<Pause>,
    pub choosing_option: Option<Choosing>,
    pub unthreaded_option: Option<Unthreaded>,
}

/// The configuration as 0.3 kept it.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StoredConfigurationBeforeRenderer {
    pub configuration: ConfigurationBeforeRenderer,
}

impl EngineRecord for StoredConfigurationBeforeRenderer {
    fn record_key(&self) -> RecordKey {
        RecordKey::new(CONFIGURATION_KEY)
    }
}

impl MatrixDefinition for StoredConfigurationBeforeRenderer {
    fn matrix_version() -> MatrixVersion {
        MatrixVersion::new(1)
    }

    fn schema_hash() -> SchemaHash {
        SchemaHash::for_label("communication-configuration-v1")
    }
}

/// Every value kept; the renderer and the Matrix client are set afterwards.
impl UpgradeFrom<StoredConfigurationBeforeRenderer> for StoredConfiguration {
    type Refusal = std::convert::Infallible;

    fn upgrade_from(before: StoredConfigurationBeforeRenderer) -> Decision<Self, Self::Refusal> {
        let before = before.configuration;
        Decision::Ready(Self {
            configuration: Configuration {
                text_budget_option: before.text_budget_option,
                credential_option: before.credential_option,
                secret_reader_option: before.secret_reader_option,
                living_option: before.living_option,
                device_option: before.device_option,
                flow_program_option: before.flow_program_option,
                listening_option: before.listening_option,
                call_timeout_option: before.call_timeout_option,
                pause_option: before.pause_option,
                choosing_option: before.choosing_option,
                unthreaded_option: before.unthreaded_option,
                renderer_option: None,
                matrix_client_option: None,
            },
        })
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
            Self::schema_hash(),
        )
        .with_predecessor::<StoredConfigurationBeforeRenderer>()
        .with_predecessor::<StoredConfigurationBeforeMatrixClient>()
        .with_predecessor::<StoredConfigurationWithOutputLimit>()
    }
}

/// The family `CONFIGURATION` also named before the Matrix client, for a
/// store written by 0.4 and for the test that writes one.
impl Familial for StoredConfigurationBeforeMatrixClient {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CONFIGURATION,
            FamilyName::new("communication-configuration"),
            Self::schema_hash(),
        )
    }
}

/// The family `CONFIGURATION` also named before the renderer, for a store
/// written before it and for the test that writes one.
impl Familial for StoredConfigurationBeforeRenderer {
    fn descriptor() -> TableDescriptor<Self> {
        TableDescriptor::new(
            CONFIGURATION,
            FamilyName::new("communication-configuration"),
            Self::schema_hash(),
        )
    }
}

/// The engine, behind its one lock, and a reference to each family.
pub struct Store {
    pub(crate) engine: Mutex<Engine>,
    pub(crate) inbox: TableReference<InboxRecord>,
    pub(crate) replies: TableReference<RecordedReply>,
    pub(crate) intake: TableReference<StoredIntake>,
    pub(crate) reconciliations: TableReference<ReconciliationReceipt>,
    pub(crate) intake_running: Mutex<RunningIntake>,
    pub(crate) intake_drained: std::sync::Condvar,
    pub(crate) unknown_public_outcomes: TableReference<UnknownPublicOutcome>,
    roots: TableReference<Root>,
    pub(crate) references: TableReference<ReferencedMessage>,
    pub(crate) chat: TableReference<Chat>,
    configuration: TableReference<StoredConfiguration>,
    media: TableReference<StoredMedia>,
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
                .with_family(&InboxRecord::descriptor())
                .with_family(&RecordedReply::descriptor())
                .with_family(&ReferencedMessage::descriptor())
                .with_family(&ReferenceFormat::descriptor())
                .with_family(&Chat::descriptor())
                .with_family(&StoredIntake::descriptor())
                .with_family(&UnknownPublicOutcome::descriptor())
                .with_family(&ReconciliationReceipt::descriptor())
                .with_family(&StoredConfiguration::descriptor())
                .with_family(&StoredMedia::descriptor()),
        )
        .map_err(|error| error.diagnostic())?;
        let inbox = engine
            .register_table(InboxRecord::descriptor())
            .map_err(|error| error.diagnostic())?;
        let replies = open_replies(&mut engine)?;
        let roots = engine
            .register_table(Root::descriptor())
            .map_err(|error| error.diagnostic())?;
        let references = open_references(&mut engine)?;
        let reference_format = engine
            .register_table(ReferenceFormat::descriptor())
            .map_err(|error| error.diagnostic())?;
        let chat = engine
            .register_table(Chat::descriptor())
            .map_err(|error| error.diagnostic())?;
        let intake = engine
            .register_table(StoredIntake::descriptor())
            .map_err(|error| error.diagnostic())?;
        let unknown_public_outcomes = engine
            .register_table(UnknownPublicOutcome::descriptor())
            .map_err(|error| error.diagnostic())?;
        let reconciliations = engine
            .register_table(ReconciliationReceipt::descriptor())
            .map_err(|error| error.diagnostic())?;
        let configuration = KeptConfiguration::kept_in(&engine).upgraded(&mut engine)?;
        let media = engine
            .register_table(StoredMedia::descriptor())
            .map_err(|error| error.diagnostic())?;
        let store = Self {
            engine: Mutex::new(engine),
            roots,
            intake,
            reconciliations,
            intake_running: Mutex::default(),
            intake_drained: std::sync::Condvar::new(),
            unknown_public_outcomes,
            inbox,
            replies,
            references,
            chat,
            configuration,
            media,
        };
        store.upgrade_reference_format(reference_format)?;
        Ok(store)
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
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
        Ok(())
    }
}

/// The configuration a store keeps, as its catalog names it before the
/// configuration is registered.
#[derive(Clone, Copy, Debug)]
enum KeptConfiguration {
    /// As 0.3 kept it, before the renderer.
    BeforeRenderer,
    /// As 0.4 kept it, before the Matrix client and the output limit.
    BeforeMatrixClient,
    /// As 0.13 kept it, with a separate output limit.
    WithOutputLimit,
    /// As this version keeps it, or none yet.
    Current,
}

impl KeptConfiguration {
    fn kept_in(engine: &Engine) -> Self {
        match engine
            .catalog()
            .family_identity(&CONFIGURATION)
            .map(|identity| identity.schema_hash())
        {
            Some(hash) if hash == StoredConfigurationBeforeRenderer::schema_hash() => {
                Self::BeforeRenderer
            }
            Some(hash) if hash == StoredConfigurationBeforeMatrixClient::schema_hash() => {
                Self::BeforeMatrixClient
            }
            Some(hash) if hash == StoredConfigurationWithOutputLimit::schema_hash() => {
                Self::WithOutputLimit
            }
            _ => Self::Current,
        }
    }

    /// The configuration's table, its records upgraded from the format
    /// kept; a store already current, or new, is registered as it is.
    fn upgraded(
        self,
        engine: &mut Engine,
    ) -> Result<TableReference<StoredConfiguration>, Diagnostic> {
        match self {
            Self::BeforeRenderer => engine
                .upgrade_table::<StoredConfigurationBeforeRenderer, _>(
                    StoredConfiguration::descriptor(),
                )
                .table(self),
            Self::BeforeMatrixClient => engine
                .upgrade_table::<StoredConfigurationBeforeMatrixClient, _>(
                    StoredConfiguration::descriptor(),
                )
                .table(self),
            Self::WithOutputLimit | Self::Current => engine
                .upgrade_table::<StoredConfigurationWithOutputLimit, _>(
                    StoredConfiguration::descriptor(),
                )
                .table(self),
        }
    }
}

/// An upgrade's outcome, as the table it leaves or why it left none.
trait UpgradedTable {
    fn table(
        self,
        kept: KeptConfiguration,
    ) -> Result<TableReference<StoredConfiguration>, Diagnostic>;
}

impl<Refusal: std::fmt::Debug> UpgradedTable for UpgradeOutcome<StoredConfiguration, Refusal> {
    fn table(
        self,
        kept: KeptConfiguration,
    ) -> Result<TableReference<StoredConfiguration>, Diagnostic> {
        match self {
            UpgradeOutcome::Upgraded(receipt) => Ok(receipt.table()),
            UpgradeOutcome::AlreadyCurrent(configuration) => Ok(configuration),
            UpgradeOutcome::Refused(refusal) => Err(Diagnostic(format!(
                "the configuration kept {kept:?} was refused: {refusal:?}"
            ))),
            UpgradeOutcome::Failed(failure) => Err(Diagnostic(format!(
                "the configuration kept {kept:?} could not be upgraded: {failure:?}"
            ))),
        }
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
                renderer_option: None,
                matrix_client_option: None,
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
        let forgotten = before.forgets_room(&set) && self.chat()?.is_some();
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
        let commit = if forgotten {
            commit.retract(self.chat, RecordKey::new(CHAT_KEY))
        } else {
            commit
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
            if kept.matrix_thread == thread {
                return Ok(kept.message_reference.clone());
            }
            return Err(Diagnostic(
                "the Matrix event already has a different reply route".into(),
            ));
        }
        let occupied: HashSet<_> = records
            .iter()
            .map(|record| record.message_reference.0.as_str())
            .collect();
        let reference = shortest_reference(&thread.reply_to, |prefix| occupied.contains(prefix))?;
        let commit = engine.begin_atomic_commit().assert(
            self.references,
            ReferencedMessage {
                message_reference: reference.clone(),
                matrix_thread: thread,
            },
        );
        engine
            .commit_atomic(commit)
            .map_err(|error| error.diagnostic())?;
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
        let matrix = path.join("memory");
        let samples = [
            ("Ab-_", "$Ab-_rest"),
            ("Ab-_r", "$Ab-_read"),
            ("Ab-_re", "$Ab-_reveal"),
            ("ab-_", "$ab-_lower"),
            ("0001", "$0001gL9"),
        ];
        {
            let store = Store::open(&matrix).unwrap();
            for (reference, event) in samples {
                let target = make(event);
                assert_eq!(store.issue_reference(target).unwrap().0, reference);
            }
        }
        {
            let store = Store::open(&matrix).unwrap();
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
