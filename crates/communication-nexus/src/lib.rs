//! The Communication Nexus: what it keeps in its Matrix, the room the living
//! is reached in, how far that room is heard and the root of each thing
//! communicated; how a Communicate, and a file communicated as a thread of
//! its own, is carried through its translator's emissions; and how what the
//! living says in the room is heard and delivered to the thread that asked.
//! The Nexus holds no word of Matrix's or Flow's: each emission is one call
//! the translator makes.

// A dependent names the emission's types as `emission::`.
pub extern crate self as emission;

mod generated {
    pub mod emission;
    pub mod library;
    pub mod matrix;
}
mod carried;
mod carrying;
mod configuring;
mod diagnosing;
mod figuring;
mod hearing;
mod naming;
mod nexus;
mod parting;
mod store;
mod surveying;
mod unfolding;

pub use carried::Carried;
pub use carrying::{Begun, Carrying, Letting, Signing, TokenRefusing, Uncarried};
pub use configuring::{Applying, Readying, Rebinding};
pub use diagnosing::Diagnosing;
pub use figuring::{Destination, Figure, Figures, Figuring, Markdown, Placed};
pub use generated::emission::*;
pub use generated::library::*;
pub use generated::matrix::*;
pub use hearing::{Heard, Hearing, HearingFailure, Placing};
pub use naming::CommunicationNexus;
pub use nexus::{Changes, Locking, Nexus, Waking};
pub use parting::{FrontMatter, Part, Parting};
pub use store::{
    ConfigurationBeforeRenderer, Familial, Opening, Remembering, Store,
    StoredConfigurationBeforeRenderer,
};
pub use surveying::{Overhearing, Surveying};
pub use unfolding::Unfolding;
