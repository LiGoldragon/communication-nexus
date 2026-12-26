//! The Communication Nexus's translator, beside the Nexus: text in and out,
//! its tuning, and each emission of the Nexus carried into the world.

use std::io;

use communication_emission::{Emission, Programs};
use meta_signal_communication_nexus as meta;
use signal_communication_nexus::{Input, Output};
use translator::Translating as _;
use translator_contract::{NEXUS, NEXUS_META, Serving as _, TRANSLATOR, TRANSLATOR_META, TUNING};

fn main() -> io::Result<()> {
    TUNING.serve(|stream| stream.tune::<Programs>())?;
    TRANSLATOR_META.serve(|stream| stream.carry::<meta::Input, meta::Output>(&NEXUS_META))?;
    TRANSLATOR
        .serve(|stream| match stream.brings_signal()? {
            true => stream.emit::<Emission>(),
            false => stream.carry::<Input, Output>(&NEXUS),
        })?
        .join()
        .map_err(|_| io::Error::other("translator"))
}
