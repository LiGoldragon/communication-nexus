//! The Communication Nexus's translator: the process in front of the Nexus
//! that speaks text for it on the serving every translator shares
//! (`translator-serving`), and carries each emission of the Nexus into the
//! world: Matrix's client API over HTTPS, the secret reader, and the Flow
//! program his words are delivered through. Its CLIs are on the client end
//! (`translator-client`).

mod generated {
    pub mod flow;
    pub mod mcp;
    pub mod render;
}
mod emitting;
mod matrix;
mod mcp;
mod picturing;
mod rendering;
mod running;
mod texting;
mod translating;

pub use communication_nexus::CommunicationNexus;
pub use emitting::{Field, Reading, SecretReading};
pub use generated::flow::*;
pub use generated::mcp::{RequestDescription, Tool, ToolDescription, ToolName};
pub use generated::render::{
    Background, Browser, BrowserFlag, Bundle, Engine, Look, Margin, Scale, Theme, WindowFloor,
};
pub use matrix::{
    Answering, Calling, Client, Edit, Editing, Escaping, Fielded, Filtering, Hearable, Listenable,
    Message, Resolving, RoomState, Surveyable, Syncing, Transaction, Unquoting,
};
pub use mcp::{
    Exchanging, FileSending, McpServer, Method, ProcessSending, Protocol, Replying, RequestSending,
    Serving, ToolListing, ToolReading, ToolRefusal,
};
pub use picturing::{Png, PngRefusal};
pub use rendering::{
    Browsing, DatomReading, Drawing, Finishing, LastWord, Lining, Outcome, OutcomeReading, Paging,
    RenderFailure, RenderRefusal, Renderer, RendererReading, Unescaping, Workspace,
};
pub use running::{Run, Running, Seconds, StandardInput};
pub use texting::{Compacting, FlowRequest, MessageContent, PostBody, ThreadRelation};
pub use translating::{
    BudgetMerging, CommunicationTranslator, Limiting, MetaBudgeting, SettingsReading,
    TextBudgetSetting, TranslatorSettings,
};
