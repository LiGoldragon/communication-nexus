//! What stands beside the Communication Nexus's translator, which is
//! `main.rs`: the Nexus as a tool a thread without a shell calls, and the
//! chart renderer, a program of its own.

mod generated {
    pub mod mcp;
    pub mod render;
}
mod mcp;
mod rendering;

pub use generated::mcp::{
    ReferenceTool, RequestDescription, SocketPath, Tool, ToolDescription, ToolName,
};
pub use generated::render::{
    Background, Browser, BrowserFlag, Bundle, Engine, Look, Margin, Scale, Theme, WindowFloor,
};
pub use mcp::{
    McpServer, Method, Protocol, ReferenceSending, Replying, RequestSending, Serving, ToolListing,
    ToolReading, ToolRefusal,
};
pub use rendering::{
    Browsing, Drawing, Finishing, Lining, Outcome, OutcomeReading, Paging, RenderFailure,
    RenderRefusal, Renderer, RendererReading, Unescaping, Workspace,
};
