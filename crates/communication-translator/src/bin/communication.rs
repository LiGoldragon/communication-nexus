use communication_translator::CommunicationNexus;
use translator_client::{TextCommand, TextInvocation, TextLane};

fn main() -> std::process::ExitCode {
    TextInvocation::run::<CommunicationNexus>(TextLane::PublicText, std::env::args().skip(1))
}
