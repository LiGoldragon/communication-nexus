//! The configuration: one value set at a time, and ready once every value
//! but `Unthreaded` is set. Where his words in no thread go is ready unset,
//! as nowhere.

use meta_signal_communication_nexus::{Configuration, Set, Unthreaded};

use crate::generated::library::ReadyConfiguration;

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
        })
    }
}
