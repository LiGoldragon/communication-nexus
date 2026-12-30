//! The Communication Nexus served in the place it is started in: signal
//! alone. Its Matrix, its sockets and its translator's are names there.

use std::error::Error;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread;

use communication_nexus::{Diagnosing as _, Hearing as _, Nexus, Opening as _, Store};
use meta_signal_communication_nexus as meta;
use nix::sys::signal::{SigSet, Signal};
use signal_communication_nexus::{Answerable as _, Input, Output, Refusal};
use translator_contract::{
    CLASSIC_STOCK_LIMITS, NEXUS, NEXUS_META, Serving as _, Speaking as _, TRANSLATOR,
};

/// It ends where it is stopped, where the store takes no more, or where the
/// hearing ends; what it took in is answered first.
fn main() -> Result<(), Box<dyn Error>> {
    // Blocked before any other thread is, so that the one below has it.
    let mut stop = SigSet::empty();
    stop.add(Signal::SIGTERM);
    stop.thread_block()?;

    let (end, ended) = mpsc::channel();
    let store = Store::open(Path::new("communication.matrix"), end.clone())
        .map_err(|diagnostic| diagnostic.0)?;
    let nexus = Arc::new(Nexus::new(store, TRANSLATOR));

    let by_meta = nexus.clone();
    NEXUS_META
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(move |mut stream| {
            let input: meta::Input = stream.hear()?;
            stream.say(&meta::Answerable::answer(&input, &*by_meta))
        })?;
    let public = nexus.clone();
    NEXUS
        .with_limits(CLASSIC_STOCK_LIMITS)
        .serve(move |mut stream| {
            let input: Input = stream.hear()?;
            let running = public.intake.enter();
            // The inbox is read while the intake is held, too.
            let output = match (&input, &running) {
                (Input::Inbox(_), _) | (_, Some(_)) => input.answer(&*public),
                (_, None) => Output::CommunicateRefused(Refusal::Held),
            };
            stream.say(&output)
        })?;

    let hearing = nexus.clone();
    let deaf = end.clone();
    thread::spawn(move || deaf.send(Err(hearing.hear())));
    thread::spawn(move || end.send(stop.wait().map(|_| ()).map_err(|error| error.diagnostic())));

    let ended = ended.recv()?;
    nexus.intake.stop();
    ended.map_err(|diagnostic| diagnostic.0.into())
}
