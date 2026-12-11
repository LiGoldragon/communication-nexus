//! The emissions of the Communication Nexus: each call it asks its
//! translator to make in the world, and the outcome it is answered with.
//! They are the contract between the Nexus, which decides when each is
//! made, and its translator, which makes it.
//!
//! With `emitting`, the translator's end: each emission is `Emittable`, the
//! shared adapter's trait, and is carried out as calls of programs, each one
//! a `ProcessCall` within its `Bounds`. Every Matrix call is one run of the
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

#[cfg(feature = "emitting")]
pub use calling::{Called, Calling, LastWord, MatrixCalling, Request, Verb, Waiting};
#[cfg(feature = "emitting")]
pub use emitting::{Field, Reading, SecretReading};
#[cfg(feature = "emitting")]
pub use generated::flow;
// Flow's digest belongs to its Library, not to the Emission at this root.
// Keep the existing Flow types, archives and resolvers at their public paths.
#[cfg(feature = "emitting")]
pub use flow::{
    ArchivedContext, ArchivedFlowContext, ArchivedFlowLiving, ArchivedMatrixEdit_Data,
    ArchivedMatrixThread_Data, Context, ContextResolver, FlowContext, FlowContextResolver,
    FlowLiving, FlowLivingResolver, MatrixEdit_Data, MatrixEdit_DataResolver, MatrixThread_Data,
    MatrixThread_DataResolver,
};
#[cfg(feature = "emitting")]
pub use matrix::{
    Edit, Editing, Fielded, Filtering, Hearable, InSession, Listenable, Message, Resolving,
    RoomMessage, RoomState, SessionWriting, Surveyable, Syncing, Unquoting,
};
#[cfg(feature = "emitting")]
pub use picturing::{Png, PngRefusal};
#[cfg(feature = "emitting")]
pub use texting::{Compacting, FlowRequest, MessageContent, PostBody, ThreadRelation};
