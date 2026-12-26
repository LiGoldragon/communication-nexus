//! The place a test's translator runs in: the working directory of the
//! whole test binary, tuned to that test's programs, so one test has it at
//! a time.

use std::sync::{Mutex, MutexGuard, PoisonError};

use communication_emission::{Flow, MatrixClient, Programs, Renderer, SecretReader};
use tempfile::TempDir;
use translator_contract::{PROGRAMS, Path, Program, Resting as _, Word};

static PLACE: Mutex<()> = Mutex::new(());

pub struct Place {
    _directory: TempDir,
    _turn: MutexGuard<'static, ()>,
}

impl Place {
    /// A new one, tuned to nothing yet.
    pub fn untuned() -> Self {
        let turn = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
        let directory = tempfile::tempdir().expect("a place");
        std::env::set_current_dir(directory.path()).expect("in the place");
        Self {
            _directory: directory,
            _turn: turn,
        }
    }

    pub fn tuned(programs: &Programs) -> Self {
        let place = Self::untuned();
        PROGRAMS.write(programs).expect("the programs kept");
        place
    }
}

/// Tuned to no program at all.
pub fn none() -> Programs {
    Programs {
        matrix_client: MatrixClient(None),
        secret_reader: SecretReader(None),
        renderer: Renderer(None),
        flow: Flow(None),
    }
}

/// The shell running `script`; the words of the call are `$0`, `$1`…
pub fn shell(script: &str) -> Option<Program> {
    Some(Program {
        path: Path("/bin/sh".into()),
        word_vector: vec![Word("-c".into()), Word(script.into())],
    })
}
