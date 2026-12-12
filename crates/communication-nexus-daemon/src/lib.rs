//! The Communication Nexus served: started from its bootstrap, its meta and
//! public sockets bound at start, its hearing on a thread of its own, and
//! each emission carried to its paired translator.
//!
//! The serving itself is nexus-serving's. What is written here is this
//! Nexus's bodies: the meta answer, the public answer, whose authority a
//! caller of the public socket has, and the hearing started.

mod bootstrap;
mod emitting;
mod serving;

pub use bootstrap::{IngressReading, InitialIntakeReading, StandardInputReading};
pub use communication_nexus::CommunicationNexus;
pub use emitting::{Answered, Carrying, PairedTranslator};
pub use serving::{Bounds, Daemon, DaemonStarting, ListenerFailure, Serving};
