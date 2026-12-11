//! The Communication Nexus's translator as the shared serving runs it: its
//! settings, its public and meta text over the Nexus's two contracts, the
//! text budget it writes into every configuration the Nexus shows, and its
//! answer to each emission.

use std::sync::{PoisonError, RwLock};

use communication_nexus::CommunicationNexus;
use communication_nexus::emission::{Emission, Emittable as _, Outcome};
use meta_signal_communication_nexus as meta;
use shared_translator::Caller;
use signal_communication_nexus::{Input, Output};
use translator_serving::{
    DepthLimit, EmissionAnswering, MetaTranslating, NexusFailure, NodeLimit, PublicTranslating,
    Settling, TextBudgeting, TextLimits, Translator, TranslatorBootstrap, ValidTextBudget,
};

/// The translator's settings: the budget every ordinary request's text is
/// read within, the translator's own setting on the meta socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TranslatorSettings {
    pub text_budget: ValidTextBudget,
}

impl TextBudgeting for TranslatorSettings {
    fn text_budget(&self) -> ValidTextBudget {
        self.text_budget
    }
}

/// The Communication Nexus's translator process: it speaks text for the
/// Nexus, and carries every emission of the Nexus into the world. Its
/// settings change when the meta socket sets one.
pub struct CommunicationTranslator {
    pub settings: RwLock<TranslatorSettings>,
}

/// The translator a bootstrap starts: ready at once, its text budget starting
/// at the bootstrap's text limits, which the pair launcher takes from its
/// configuration.
impl TryFrom<&TranslatorBootstrap> for CommunicationTranslator {
    type Error = &'static str;

    fn try_from(bootstrap: &TranslatorBootstrap) -> Result<Self, Self::Error> {
        let text_budget = ValidTextBudget::try_from(&bootstrap.text_limits)?;
        Ok(Self {
            settings: RwLock::new(TranslatorSettings { text_budget }),
        })
    }
}

/// The limits a meta text budget names, as the shared serving validates
/// them.
pub trait Limiting {
    fn text_limits(&self) -> TextLimits;
}

impl Limiting for meta::TextBudget {
    fn text_limits(&self) -> TextLimits {
        TextLimits {
            node_limit: NodeLimit(self.node_limit.0),
            depth_limit: DepthLimit(self.depth_limit.0),
        }
    }
}

/// A budget the shared serving validated, as the meta contract names it.
pub trait MetaBudgeting {
    fn meta_budget(&self) -> meta::TextBudget;
}

impl MetaBudgeting for ValidTextBudget {
    fn meta_budget(&self) -> meta::TextBudget {
        meta::TextBudget {
            node_limit: meta::NodeLimit(
                i64::try_from(self.nodes).expect("a valid node limit fits i64"),
            ),
            depth_limit: meta::DepthLimit(
                i64::try_from(self.depth).expect("a valid depth limit fits i64"),
            ),
        }
    }
}

/// A configuration the Nexus showed, with the translator's own setting as
/// it stands: the Nexus holds no text budget, so the configuration it sends
/// has none until the translator writes its own in.
pub trait BudgetMerging {
    fn with_text_budget(self, text_budget: meta::TextBudget) -> Self;
}

impl BudgetMerging for meta::Configuration {
    fn with_text_budget(self, text_budget: meta::TextBudget) -> Self {
        Self {
            text_budget_option: Some(text_budget),
            ..self
        }
    }
}

/// The translator's own setting, set on the meta socket.
pub trait TextBudgetSetting {
    /// Sets the budget every later ordinary request is read within, or
    /// refuses a budget out of Signal's bounds.
    fn set_text_budget(&self, budget: meta::TextBudget) -> meta::Output;
}

impl TextBudgetSetting for CommunicationTranslator {
    fn set_text_budget(&self, budget: meta::TextBudget) -> meta::Output {
        match ValidTextBudget::try_from(&budget.text_limits()) {
            Ok(text_budget) => {
                let mut settings = self
                    .settings
                    .write()
                    .unwrap_or_else(PoisonError::into_inner);
                settings.text_budget = text_budget;
                meta::Output::Configured(meta::Set::TextBudget(budget))
            }
            Err(_) => meta::Output::ConfigureRefused(
                meta::ConfigurationRefusal::InvalidTextBudget(budget),
            ),
        }
    }
}

impl Translator for CommunicationTranslator {
    type Component = CommunicationNexus;
    type Ready = TranslatorSettings;

    fn ready(&self) -> Option<TranslatorSettings> {
        Some(self.current_settings())
    }
}

/// The translator's settings as they stand.
pub trait SettingsReading {
    fn current_settings(&self) -> TranslatorSettings;
}

impl SettingsReading for CommunicationTranslator {
    fn current_settings(&self) -> TranslatorSettings {
        *self.settings.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The ordinary lane carries the public contract's own query: the Nexus's
/// public socket admits this translator alone and answers every query it
/// carries, so the caller is answered for here and goes no further.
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

/// The text budget is the translator's own setting, answered here; every
/// other setting, and Show, is the Nexus's, carried to its meta socket as
/// it was read, each answer written back as it came, the configuration it
/// shows with the translator's text budget written in. Nothing is
/// subscribed, so nothing is announced.
impl MetaTranslating for CommunicationTranslator {
    type MetaInput = meta::Input;
    type MetaOutput = meta::Output;
    type NexusMetaInput = meta::Input;
    type MetaCall = meta::Input;
    type MetaResponse = meta::Output;

    fn settle(&self, input: meta::Input) -> Settling<meta::Output, meta::Input> {
        match input {
            meta::Input::Configure(meta::Set::TextBudget(budget)) => {
                Settling::Answered(self.set_text_budget(budget))
            }
            nexus_input @ (meta::Input::Configure(_) | meta::Input::Show) => {
                Settling::Forwarded(nexus_input)
            }
        }
    }

    fn meta_call(_caller: Caller, input: meta::Input) -> meta::Input {
        input
    }

    fn meta_answered(&self, response: meta::Output) -> Result<meta::Output, NexusFailure> {
        Ok(match response {
            meta::Output::Shown(configuration) => meta::Output::Shown(
                configuration.with_text_budget(self.current_settings().text_budget.meta_budget()),
            ),
            response @ (meta::Output::Configured(_) | meta::Output::ConfigureRefused(_)) => {
                response
            }
        })
    }

    fn announced(&self, _answered: &meta::Output) -> Option<meta::Output> {
        None
    }
}

/// Each emission is one typed value; this is the one place that turns it
/// into its call, and the call's outcome into the value sent back.
impl EmissionAnswering for CommunicationTranslator {
    type Emission = Emission;
    type Outcome = Outcome;

    fn emitted(&self, _ready: &TranslatorSettings, emission: Emission) -> Outcome {
        match emission {
            Emission::SignIn(signing) => Outcome::Signing(signing.emit(self)),
            Emission::OpenRoom(opening) => Outcome::Opening(opening.emit(self)),
            Emission::Survey(surveying) => Outcome::Surveying(surveying.emit(self)),
            Emission::Draw(drawing) => Outcome::Drawing(drawing.emit(self)),
            Emission::Post(posting) => Outcome::Posting(posting.emit(self)),
            Emission::Show(showing) => Outcome::Showing(showing.emit(self)),
            Emission::Listen(listening) => Outcome::Hearing(listening.emit(self)),
            Emission::Deliver(delivering) => Outcome::Delivering(delivering.emit(self)),
        }
    }
}
