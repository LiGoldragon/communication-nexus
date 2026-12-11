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

/// The ingress routes are a private startup declaration, not a Matrix row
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
        let referenced = &routes.referenced_ingress;
        if [
            &routes.program.0,
            &routes.flow_socket.0,
            &referenced.flow_program.0,
            &referenced.flow_socket.0,
        ]
        .into_iter()
        .any(|path| !Path::new(path).is_absolute())
        {
            return Err("ingress programs and sockets must have absolute paths".into());
        }
        if routes.flow_socket == referenced.flow_socket {
            return Err("incumbent and referenced ingress sockets must be distinct".into());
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
