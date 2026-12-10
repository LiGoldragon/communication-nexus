//! A program run within a deadline: its output once it ends, or killed when
//! the deadline passes first. The waiting is the child's own end or the
//! deadline, never a poll.

use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

/// How a program run within a deadline ended.
pub enum Run {
    /// It ended by itself, with this output.
    Finished(Output),
    /// The deadline passed first, and it was killed.
    Overdue,
    /// It could not be started.
    Unstarted(std::io::Error),
}

pub trait Running {
    /// Runs the command with nothing on its standard input, both outputs
    /// read whole, killed once `within` has passed.
    fn run_within(&mut self, within: Duration) -> Run;
}

impl Running for Command {
    fn run_within(&mut self, within: Duration) -> Run {
        let child = match self
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => return Run::Unstarted(error),
        };
        let process = child.id();
        let (ended, end) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ended.send(child.wait_with_output());
        });
        match end.recv_timeout(within) {
            Ok(Ok(output)) => Run::Finished(output),
            Ok(Err(error)) => Run::Unstarted(error),
            Err(_) => {
                if let Ok(process) = i32::try_from(process) {
                    let _ = kill(Pid::from_raw(process), Signal::SIGKILL);
                }
                // The child is reaped by the thread that waits on it.
                Run::Overdue
            }
        }
    }
}

/// Seconds as the configuration names them; a negative count is none.
pub trait Seconds {
    fn seconds(self) -> Duration;
}

impl Seconds for i64 {
    fn seconds(self) -> Duration {
        Duration::from_secs(u64::try_from(self).unwrap_or(0))
    }
}
