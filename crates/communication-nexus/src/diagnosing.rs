//! A failure as the Nexus is told it: its text.

use signal_communication_nexus::Diagnostic;

pub trait Diagnosing {
    fn diagnostic(&self) -> Diagnostic;
}

impl<Failure: std::fmt::Display> Diagnosing for Failure {
    fn diagnostic(&self) -> Diagnostic {
        Diagnostic(self.to_string())
    }
}
