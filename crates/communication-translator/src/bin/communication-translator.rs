use calling::Translating as _;
use calls::{Serving as _, TUNING};
use communication_emission::Programs;
use communication_translator::CommunicationTranslator;
use translator_serving::TranslatorRunning;

/// The tuning socket served in the place it is started in, then the
/// bootstrap read from standard input and both sockets served until the
/// ordinary listener fails.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    match TranslatorRunning::run(CommunicationTranslator)? {}
}
