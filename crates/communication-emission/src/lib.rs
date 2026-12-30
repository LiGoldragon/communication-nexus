//! The emissions of the Communication Nexus: each call it asks its
//! translator to make in the world, and the outcome it is answered with.
//! They are the contract between the Nexus, which decides when each is
//! made, and its translator, which makes it.
//!
//! With `emitting`, the translator's end: each emission is `Emittable`, and
//! is carried out as calls of programs, each call a type of its own that is
//! `ProcessCallable`. The programs are the ones the translator is tuned to,
//! `Programs`, looked up at each call: none of them is in an emission. The
//! password and the access token are never written: not in an argument, not
//! in a failure, not in a log.

mod generated {
    pub mod emission;
    #[cfg(feature = "emitting")]
    pub mod flow;
    #[cfg(feature = "emitting")]
    pub mod programs;
}
mod markdown;

#[cfg(feature = "emitting")]
mod calling;
#[cfg(feature = "emitting")]
mod delivery;
#[cfg(feature = "emitting")]
mod emitting;
#[cfg(feature = "emitting")]
mod matrix;
#[cfg(feature = "emitting")]
mod picturing;
#[cfg(feature = "emitting")]
mod policy;
#[cfg(feature = "emitting")]
mod texting;

pub use generated::emission::*;
pub use markdown::Markdown;

use signal_communication_nexus::MatrixThread;

impl Thread_Data {
    /// In that thread, replying to the message it names.
    pub fn targeted(thread: &MatrixThread, thread_purpose: ThreadPurpose) -> Self {
        Self {
            thread_root: thread.thread_root.clone(),
            reply_to: thread.reply_to.clone(),
            thread_purpose,
        }
    }
}

#[cfg(feature = "emitting")]
pub use generated::flow::{Context, DIGEST as FLOW_DIGEST, FlowLiving, FlowTaking, MatrixReply};
#[cfg(feature = "emitting")]
pub use generated::programs::{
    Flow, FlowCall, MatrixCall, MatrixClient, Mermaid, Programs, RenderCall, Renderer, Request,
    SecretCall, SecretReader, Verb,
};
#[cfg(feature = "emitting")]
pub use matrix::{
    Fielded, Filtering, Hearable, InSession, PostEventReading, RoomMessage, RoomState,
    SessionWriting, Surveyable, Syncing,
};
#[cfg(feature = "emitting")]
pub use picturing::{Png, PngRefusal};
#[cfg(feature = "emitting")]
pub use texting::{FlowRequest, MessageContent, PostBody, ThreadRelation};
