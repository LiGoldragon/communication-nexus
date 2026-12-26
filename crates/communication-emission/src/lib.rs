//! The emissions of the Communication Nexus: each call it asks its
//! translator to make in the world, and the outcome it is answered with.
//! They are the contract between the Nexus, which decides when each is
//! made, and its translator, which makes it.
//!
//! With `emitting`, the translator's end: each emission is `Emittable`, the
//! shared adapter's trait, and is carried out as calls of programs, each one
//! a `ProcessCall` within its `Timeout`. Every Matrix call is one run of the
//! Matrix client program (communication-matrix, on mautrix-go): its verb the
//! one argument, its request a JSON object on its standard input, its answer
//! a JSON object on its standard output. The secret reader, the renderer and
//! the Flow program are each one run as well. The password and the access
//! token are never written: not in an argument, not in a failure, not in a
//! log.

mod generated {
    pub mod emission;
    #[cfg(feature = "emitting")]
    pub mod flow;
}
mod markdown;

#[cfg(feature = "emitting")]
mod calling;
#[cfg(feature = "emitting")]
mod emitting;
#[cfg(feature = "emitting")]
mod matrix;
#[cfg(feature = "emitting")]
mod picturing;
#[cfg(feature = "emitting")]
mod texting;

pub use generated::emission::*;
pub use markdown::Markdown;

use meta_signal_communication_nexus::FlowProgram;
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

/// Locate the one receiver for every addressed faculty.
pub trait LocatingFlow {
    fn locate_flow(&self, client: &FlowProgram) -> LocatedFlow;
}

impl LocatingFlow for IngressRouting {
    fn locate_flow(&self, client: &FlowProgram) -> LocatedFlow {
        LocatedFlow {
            program: self.program.clone(),
            flow_socket_variable: self.flow_socket_variable.clone(),
            flow_program: client.clone(),
            flow_socket: self.flow_socket.clone(),
        }
    }
}

#[cfg(feature = "emitting")]
pub use calling::{
    Calling, EndingReading, LastWord, MatrixCalling, Request, Returning, Verb, Waiting,
};
#[cfg(feature = "emitting")]
pub use emitting::{Field, Reading, SecretReading};
#[cfg(feature = "emitting")]
pub use generated::flow::{Context, DIGEST as FLOW_DIGEST, FlowLiving, FlowTaking, MatrixReply};
#[cfg(feature = "emitting")]
pub use matrix::{
    Fielded, Filtering, Hearable, InSession, PostEventReading, RoomMessage, RoomState,
    SessionWriting, Surveyable, Syncing,
};
#[cfg(feature = "emitting")]
pub use picturing::{Png, PngRefusal};
#[cfg(feature = "emitting")]
pub use texting::{Compacting, FlowAnswer, FlowRequest, MessageContent, PostBody, ThreadRelation};
