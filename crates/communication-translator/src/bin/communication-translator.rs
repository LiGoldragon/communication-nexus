use communication_translator::CommunicationTranslator;
use translator_serving::{BootstrapReading, TranslatorBootstrap, TranslatorServing};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bootstrap = TranslatorBootstrap::read_standard_input()?;
    CommunicationTranslator::try_from(&bootstrap)?.serve(&bootstrap)?;
    Ok(())
}
