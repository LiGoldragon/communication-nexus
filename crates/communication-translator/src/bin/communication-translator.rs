use communication_translator::CommunicationTranslator;
use translator_serving::{TranslatorError, TranslatorRunning};

/// The bootstrap read from standard input, then both sockets served until
/// the ordinary listener fails.
fn main() -> Result<(), TranslatorError> {
    match TranslatorRunning::run(CommunicationTranslator)? {}
}
