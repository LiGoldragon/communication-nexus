use std::fs::OpenOptions;
use std::io::{Read, Write};

use communication_translator::{Drawing as _, Renderer, RendererReading as _};

fn main() -> std::process::ExitCode {
    let renderer = match Renderer::from_arguments(std::env::args().skip(1)) {
        Ok(renderer) => renderer,
        Err(refusal) => {
            eprintln!("{refusal}");
            return std::process::ExitCode::from(2);
        }
    };
    let mut chart = String::new();
    if let Err(error) = std::io::stdin().lock().read_to_string(&mut chart) {
        eprintln!("the chart could not be read: {error}");
        return std::process::ExitCode::FAILURE;
    }
    let picture = match renderer.draw(&chart) {
        Ok(picture) => picture,
        Err(failure) => {
            eprintln!("{failure}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let written = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&renderer.output)
        .and_then(|mut file| file.write_all(&picture));
    match written {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the picture could not be written: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
