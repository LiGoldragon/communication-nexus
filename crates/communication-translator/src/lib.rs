//! The Communication Nexus's translator: the process in front of the Nexus
//! that speaks text for it on the serving every translator shares
//! (`translator-serving`), and carries each emission of the Nexus into the
//! world through the emission's own `Emittable` (communication-emission):
//! the Matrix client program, the secret reader, the renderer and the Flow
//! program, each one call of the shared adapter. Its CLIs are on the client
//! end (`translator-client`), and the chart renderer is its own program.

mod generated {
    pub mod mcp;
    pub mod render;
}
mod mcp;
mod rendering;
mod translating;

pub use communication_nexus::CommunicationNexus;
pub use generated::mcp::{ReferenceTool, RequestDescription, Tool, ToolDescription, ToolName};
pub use generated::render::{
    Background, Browser, BrowserFlag, Bundle, Engine, Look, Margin, Scale, Theme, WindowFloor,
};
pub use mcp::{
    Exchanging, FileSending, McpServer, Method, ProcessSending, Protocol, ReferenceSending,
    Replying, RequestSending, Serving, ToolListing, ToolReading, ToolRefusal,
    run_reference_command,
};
pub use rendering::{
    Browsing, DatomReading, Drawing, Finishing, Lining, Outcome, OutcomeReading, Paging,
    RenderFailure, RenderRefusal, Renderer, RendererReading, Unescaping, Workspace,
};
pub use translating::CommunicationTranslator;
