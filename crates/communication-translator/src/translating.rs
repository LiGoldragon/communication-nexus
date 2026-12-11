//! The Communication Nexus's translator as the shared serving runs it: what
//! it names, and nothing else. Its public and meta text go over the Nexus's
//! two contracts, each call carried as it was read and each answer written
//! back as it came; each emission is carried out by its own `Emittable`, in
//! communication-emission. It keeps nothing: the budget its text is read
//! within is the shared serving's, from the bootstrap.

use communication_nexus::CommunicationNexus;
use communication_nexus::emission::Emission;
use meta_signal_communication_nexus as meta;
use signal_communication_nexus::Input;
use translator_serving::{Translating, Translator};

/// The Communication Nexus's translator process: it speaks text for the
/// Nexus, and carries every emission of the Nexus into the world.
pub struct CommunicationTranslator;

impl Translator for CommunicationTranslator {
    type Component = CommunicationNexus;
}

/// The ordinary lane carries the public contract's own query: the Nexus's
/// public socket keeps nobody out and answers every query it is sent. Every
/// setting, and Show, is the Nexus's, carried to its meta socket; the text
/// budget is not set here, since the Nexus refuses it and the translator
/// reads the budget its bootstrap names.
impl Translating for CommunicationTranslator {
    type PublicCall = Input;
    type MetaCall = meta::Input;
    type Emission = Emission;
}
