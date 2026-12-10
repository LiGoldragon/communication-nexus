//! The Communication Nexus as the shared serving and the shared translator
//! name it: communication.sock, communication-meta.sock and its
//! translator's two, each in its place's runtime directory; and its Matrix,
//! communication.matrix, in its place's state directory.

use nexus_exchange::{ComponentName, ComponentTitle, Named};

/// The Communication Nexus, as its sockets and its Matrix are named.
pub struct CommunicationNexus;

impl Named for CommunicationNexus {
    fn name() -> ComponentName {
        ComponentName("communication".into())
    }

    fn title() -> ComponentTitle {
        ComponentTitle("Communication Nexus".into())
    }
}
