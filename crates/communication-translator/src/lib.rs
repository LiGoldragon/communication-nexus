//! The Communication Nexus's translator: the process in front of the Nexus
//! that speaks text for it on the serving every translator shares
//! (`translator-serving`), and carries each emission of the Nexus into the
//! world: Matrix's client API over HTTPS, the secret reader, and the Flow
//! program his words are delivered through. Its CLIs are on the client end
//! (`translator-client`).

mod generated {
    pub mod flow;
    pub mod mcp;
}
mod emitting;
mod matrix;
mod mcp;
mod running;
mod texting;
mod translating;

pub use communication_nexus::CommunicationNexus;
pub use emitting::{Field, Reading, SecretReading};
pub use generated::flow::*;
pub use generated::mcp::{RequestDescription, Tool, ToolDescription, ToolName};
pub use matrix::{
    Answering, Calling, Client, Escaping, Fielded, Filtering, Hearable, Syncing, Transaction,
    Unquoting,
};
pub use mcp::{
    Exchanging, FileSending, McpServer, Method, ProcessSending, Protocol, Replying, RequestSending,
    Serving, ToolListing, ToolReading, ToolRefusal,
};
pub use running::{Run, Running, Seconds};
pub use texting::{Compacting, FlowRequest, PostBody};
pub use translating::{
    BudgetMerging, CommunicationTranslator, Limiting, MetaBudgeting, SettingsReading,
    TextBudgetSetting, TranslatorSettings,
};
