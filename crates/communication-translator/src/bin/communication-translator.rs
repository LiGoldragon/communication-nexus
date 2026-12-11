use communication_translator::CommunicationTranslator;
use translator_serving::{BootstrapReading, TranslatorBootstrap, TranslatorServing};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bootstrap = TranslatorBootstrap::read_standard_input()?;
    CommunicationTranslator::from(&bootstrap).serve(&bootstrap)?;
    Ok(())
}
