//! The configuration: one value set at a time, and ready once every value
//! but `Unthreaded` is set. Where his words in no thread go is ready unset,
//! as nowhere.

use meta_signal_communication_nexus::{Configuration, Set, Unthreaded};
use translator_contract::{Bounds, Timeout};

use crate::generated::library::ReadyConfiguration;

/// Whether a value set ends the room kept: the room was opened for the
/// living, inviting him alone, so another living is reached in a room of
/// his own and never in the room of the one before.
pub trait Rebinding {
    fn forgets_room(&self, set: &Set) -> bool;
}

impl Rebinding for Configuration {
    fn forgets_room(&self, set: &Set) -> bool {
        match set {
            Set::Living(living) => self.living_option.as_ref() != Some(living),
            _ => false,
        }
    }
}

/// The configuration after one value is set; every other value stays.
pub trait Applying {
    fn applied(self, set: Set) -> Self;
}

impl Applying for Configuration {
    fn applied(self, set: Set) -> Self {
        match set {
            Set::TextBudget(value) => Self {
                text_budget_option: Some(value),
                ..self
            },
            Set::Credential(value) => Self {
                credential_option: Some(value),
                ..self
            },
            Set::SecretReader(value) => Self {
                secret_reader_option: Some(value),
                ..self
            },
            Set::Living(value) => Self {
                living_option: Some(value),
                ..self
            },
            Set::Device(value) => Self {
                device_option: Some(value),
                ..self
            },
            Set::FlowProgram(value) => Self {
                flow_program_option: Some(value),
                ..self
            },
            Set::Listening(value) => Self {
                listening_option: Some(value),
                ..self
            },
            Set::CallTimeout(value) => Self {
                call_timeout_option: Some(value),
                ..self
            },
            Set::Pause(value) => Self {
                pause_option: Some(value),
                ..self
            },
            Set::Choosing(value) => Self {
                choosing_option: Some(value),
                ..self
            },
            Set::Unthreaded(value) => Self {
                unthreaded_option: Some(value),
                ..self
            },
            Set::Renderer(value) => Self {
                renderer_option: Some(value),
                ..self
            },
            Set::MatrixClient(value) => Self {
                matrix_client_option: Some(value),
                ..self
            },
            Set::OutputLimit(value) => Self {
                output_limit_option: Some(value),
                ..self
            },
        }
    }
}

/// The configuration as the Nexus acts on it, once it is ready.
pub trait Readying {
    fn ready(&self) -> Option<ReadyConfiguration>;
}

impl Readying for Configuration {
    fn ready(&self) -> Option<ReadyConfiguration> {
        Some(ReadyConfiguration {
            credential: self.credential_option.clone()?,
            secret_reader: self.secret_reader_option.clone()?,
            living: self.living_option.clone()?,
            device: self.device_option.clone()?,
            flow_program: self.flow_program_option.clone()?,
            listening: self.listening_option?,
            call_timeout: self.call_timeout_option?,
            pause: self.pause_option?,
            choosing: self.choosing_option.clone()?,
            unthreaded: self.unthreaded_option.clone().unwrap_or(Unthreaded(None)),
            renderer: self.renderer_option.clone()?,
            matrix_client: self.matrix_client_option.clone()?,
            output_limit: self.output_limit_option?,
        })
    }
}

/// What bounds each program call the translator makes: the call timeout, in
/// milliseconds, and the output limit.
pub trait Bounding {
    fn bounds(&self) -> Bounds;
}

impl Bounding for ReadyConfiguration {
    fn bounds(&self) -> Bounds {
        Bounds {
            timeout: Timeout(
                self.call_timeout
                    .0
                    .saturating_mul(Self::MILLISECONDS_IN_A_SECOND),
            ),
            output_limit: translator_contract::OutputLimit(self.output_limit.0),
        }
    }
}

impl ReadyConfiguration {
    /// A call timeout is set in seconds; a bound is kept in milliseconds.
    const MILLISECONDS_IN_A_SECOND: i64 = 1000;
}
