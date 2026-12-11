//! The Communication Nexus: what it keeps in its Matrix, the room the living
//! is reached in, how far that room is heard and the root of each thing
//! communicated; how a Communicate is carried through its translator's
//! emissions; and how what the living says in the room is heard and
//! delivered to the thread that asked. The Nexus holds no word of Matrix's
//! or Flow's: each emission is one call the translator makes.

// The generated Matrix names the emission's types as `emission::`, and a
// dependent names them so too.
pub extern crate self as emission;

mod generated {
    pub mod emission;
    pub mod library;
    pub mod matrix;
}
mod carrying;
mod configuring;
mod diagnosing;
mod failing;
mod figuring;
mod hearing;
mod naming;
mod nexus;
mod store;
mod surveying;

pub use carrying::{Carrying, Letting, Signing, TokenRefusing};
pub use configuring::{Applying, Readying, Rebinding};
pub use diagnosing::Diagnosing;
pub use figuring::{Figures, Figuring, Markdown};
pub use generated::emission::*;
pub use generated::library::*;
pub use generated::matrix::*;
pub use hearing::{Heard, Hearing, HearingFailure, Placing};
pub use naming::CommunicationNexus;
pub use nexus::{Changes, Locking, Nexus, Waking};
pub use store::{
    ConfigurationBeforeRenderer, Familial, Opening, Remembering, Store,
    StoredConfigurationBeforeRenderer,
};
pub use surveying::{Overhearing, Surveying};
