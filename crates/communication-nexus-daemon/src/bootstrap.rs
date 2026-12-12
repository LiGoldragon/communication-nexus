//! The frame the Nexus is started with: the shared Nexus bootstrap, which
//! the pair launcher writes on standard input.

use std::path::Path;

use communication_emission::IngressRouting;
use datom_codec::{Actualizing, Budget, Potential};
use nexus_serving::{BootstrapReading as _, NexusBootstrap};

pub trait StandardInputReading: Sized {
    /// Reads the one bootstrap frame from standard input, within Signal's
    /// largest frame, then closes standard input.
    fn read_standard_input() -> Result<Self, Box<dyn std::error::Error>>;
}

impl StandardInputReading for NexusBootstrap {
    fn read_standard_input() -> Result<Self, Box<dyn std::error::Error>> {
        let mut input = std::io::stdin().lock();
        let bootstrap = Self::read_bootstrap(&mut input)?;
        drop(input);
        nix::unistd::close(0)?;
        Ok(bootstrap)
    }
}

/// The ingress receiver and context are a private startup declaration, not a Matrix row
/// or a setting on either public socket.
pub trait IngressReading: Sized {
    fn read_ingress_routes() -> Result<Self, Box<dyn std::error::Error>>;
}

impl IngressReading for IngressRouting {
    fn read_ingress_routes() -> Result<Self, Box<dyn std::error::Error>> {
        let field = "COMMUNICATION_INGRESS_ROUTES_FILE";
        let file = std::env::var_os(field).ok_or_else(|| format!("{field} is not set"))?;
        if !Path::new(&file).is_absolute() {
            return Err(format!("{field} must name an absolute path").into());
        }
        let text = std::fs::read_to_string(file)?;
        let mut budget = Budget {
            remaining: i64::try_from(signal::MAXIMUM_SIGNAL_BYTES)?,
            reader: protos::ReaderBudget::try_from(signal::MAXIMUM_SIGNAL_BYTES)?,
            depth: 0,
            maximum_depth: i64::try_from(signal::MAXIMUM_SIGNAL_DEPTH)?,
        };
        let routes = Potential::<Self>::from(text.trim())
            .actualize(&mut budget)
            .map_err(|error| format!("invalid ingress routing declaration: {error:?}"))?;
        if [&routes.program.0, &routes.flow_socket.0]
            .into_iter()
            .any(|path| !Path::new(path).is_absolute())
        {
            return Err("the ingress launcher and socket must have absolute paths".into());
        }
        let mut name = routes.flow_socket_variable.0.bytes();
        if !name
            .next()
            .is_some_and(|byte| byte == b'_' || byte.is_ascii_alphabetic())
            || !name.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
        {
            return Err("the ingress socket variable is not an environment name".into());
        }
        Ok(routes)
    }
}

/// The start of a handoff may declare a held owner. An open declaration does
/// not override an existing durable hold.
pub trait InitialIntakeReading: Sized {
    fn read_initial_intake() -> Result<Option<Self>, Box<dyn std::error::Error>>;
}

impl InitialIntakeReading for meta_signal_communication_nexus::IntakeMode {
    fn read_initial_intake() -> Result<Option<Self>, Box<dyn std::error::Error>> {
        let field = "COMMUNICATION_INITIAL_INTAKE";
        let text = match std::env::var(field) {
            Ok(text) => text,
            Err(std::env::VarError::NotPresent) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut budget = Budget {
            remaining: i64::try_from(signal::MAXIMUM_SIGNAL_BYTES)?,
            reader: protos::ReaderBudget::try_from(signal::MAXIMUM_SIGNAL_BYTES)?,
            depth: 0,
            maximum_depth: i64::try_from(signal::MAXIMUM_SIGNAL_DEPTH)?,
        };
        let mode = Potential::<Self>::from(text.trim())
            .actualize(&mut budget)
            .map_err(|error| format!("invalid initial intake declaration: {error:?}"))?;
        if mode == Self::Quarantining {
            return Err("Communication quarantine must be requested on the held owner".into());
        }
        Ok(Some(mode))
    }
}
