//! The configuration: one value set at a time, and ready once every value
//! but `Unthreaded` is set. Where his words in no thread go is ready unset,
//! as nowhere.

use calls::Timeout;
use meta_signal_communication_nexus::{Configuration, Set, Unthreaded};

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
            Set::Living(living) => self
                .living_option
                .as_ref()
                .is_some_and(|kept| kept != living),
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
            Set::Living(value) => Self {
                living_option: Some(value),
                ..self
            },
            Set::Device(value) => Self {
                device_option: Some(value),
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
            living: self.living_option.clone()?,
            device: self.device_option.clone()?,
            listening: self.listening_option?,
            call_timeout: self.call_timeout_option?,
            pause: self.pause_option?,
            choosing: self.choosing_option.clone()?,
            unthreaded: self.unthreaded_option.clone().unwrap_or(Unthreaded(None)),
        })
    }
}

/// The timeout of each program call the translator makes, in milliseconds.
pub trait Timing {
    fn timeout(&self) -> Timeout;
}

impl Timing for ReadyConfiguration {
    fn timeout(&self) -> Timeout {
        Timeout(
            self.call_timeout
                .0
                .saturating_mul(Self::MILLISECONDS_IN_A_SECOND),
        )
    }
}

impl ReadyConfiguration {
    /// A call timeout is set in seconds; a bound is kept in milliseconds.
    const MILLISECONDS_IN_A_SECOND: i64 = 1000;
}
