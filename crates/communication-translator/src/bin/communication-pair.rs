use translator_serving::{LaunchFailure, PairReading, PairRunning, Pairing};

fn main() -> Result<(), LaunchFailure> {
    match Pairing::launch(Pairing::from_arguments(std::env::args().skip(1).collect())?)? {}
}
