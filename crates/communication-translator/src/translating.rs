//! The Communication Nexus's translator as the shared serving runs it: its
//! public and meta text over the Nexus's two contracts, and its answer to
//! each emission. It keeps nothing: the budget its text is read within is the
//! shared serving's, from the bootstrap.

use communication_nexus::CommunicationNexus;
use communication_nexus::emission::{Emission, Emittable as _, Outcome};
use meta_signal_communication_nexus as meta;
use shared_translator::Caller;
use signal_communication_nexus::{Input, Output};
use translator_serving::{
    EmissionAnswering, MetaTranslating, NexusFailure, PublicTranslating, Translator,
    TranslatorBootstrap,
};

/// The Communication Nexus's translator process: it speaks text for the
/// Nexus, and carries every emission of the Nexus into the world.
pub struct CommunicationTranslator;

/// The translator a bootstrap starts: ready at once, holding nothing; the
/// bootstrap's text limits are read by the shared serving alone.
impl From<&TranslatorBootstrap> for CommunicationTranslator {
    fn from(_bootstrap: &TranslatorBootstrap) -> Self {
        Self
    }
}

impl Translator for CommunicationTranslator {
    type Component = CommunicationNexus;
}

/// The ordinary lane carries the public contract's own query: the Nexus's
/// public socket keeps nobody out and answers every query it is sent, so the
/// caller is answered for here and goes no further.
impl PublicTranslating for CommunicationTranslator {
    type PublicInput = Input;
    type PublicOutput = Output;
    type PublicCall = Input;
    type PublicResponse = Output;

    fn public_call(_caller: Caller, input: Input) -> Input {
        input
    }

    fn public_answered(response: Output) -> Result<Output, NexusFailure> {
        Ok(response)
    }
}

/// Every setting, and Show, is the Nexus's, carried to its meta socket as it
/// was read, each answer written back as it came. The text budget is not
/// set here: the Nexus refuses it, and the translator reads the budget its
/// bootstrap names. Nothing is subscribed, so nothing is announced.
impl MetaTranslating for CommunicationTranslator {
    type MetaInput = meta::Input;
    type MetaOutput = meta::Output;
    type MetaCall = meta::Input;
    type MetaResponse = meta::Output;

    fn meta_call(_caller: Caller, input: meta::Input) -> meta::Input {
        input
    }

    fn meta_answered(response: meta::Output) -> Result<meta::Output, NexusFailure> {
        Ok(response)
    }
}

/// Each emission is one typed value; this is the one place that turns it
/// into its call, and the call's outcome into the value sent back.
impl EmissionAnswering for CommunicationTranslator {
    type Emission = Emission;
    type Outcome = Outcome;

    fn emitted(&self, emission: Emission) -> Outcome {
        match emission {
            Emission::SignIn(signing) => Outcome::Signing(signing.emit(self)),
            Emission::OpenRoom(opening) => Outcome::Opening(opening.emit(self)),
            Emission::Survey(surveying) => Outcome::Surveying(surveying.emit(self)),
            Emission::Draw(drawing) => Outcome::Drawing(drawing.emit(self)),
            Emission::Post(posting) => Outcome::Posting(posting.emit(self)),
            Emission::Show(showing) => Outcome::Showing(showing.emit(self)),
            Emission::Listen(listening) => Outcome::Hearing(listening.emit(self)),
            Emission::Deliver(delivering) => Outcome::Delivering(delivering.emit(self)),
            Emission::Load(loading) => Outcome::Loading(loading.emit(self)),
            Emission::Upload(uploading) => Outcome::Uploading(uploading.emit(self)),
            Emission::Extend(extending) => Outcome::Extending(extending.emit(self)),
        }
    }
}
