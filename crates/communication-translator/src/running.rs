//! A program run within a deadline, given its standard input: its output
//! once it ends, or killed when the deadline passes first. The waiting is
//! the child's own end or the deadline, never a poll.

use std::io::Write as _;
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

/// What a program is given on its standard input.
pub enum StandardInput {
    /// Nothing: its standard input is the null device.
    Nothing,
    /// These bytes, then the end of the input.
    Bytes(Vec<u8>),
}

impl StandardInput {
    fn stdio(&self) -> Stdio {
        match self {
            StandardInput::Nothing => Stdio::null(),
            StandardInput::Bytes(_) => Stdio::piped(),
        }
    }
}

pub trait Running {
    /// Runs the command with `input` on its standard input, both outputs
    /// read whole, killed once `within` has passed.
    fn run_within(&mut self, input: StandardInput, within: Duration) -> Run;
}

impl Running for Command {
    fn run_within(&mut self, input: StandardInput, within: Duration) -> Run {
        let mut child = match self
            .stdin(input.stdio())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => return Run::Unstarted(error),
        };
        // The input is written on a thread of its own, so a program that
        // writes before it has read all of it is never blocked on us; a
        // program that stops reading early closes the pipe, and what is left
        // is dropped.
        if let (StandardInput::Bytes(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
            std::thread::spawn(move || {
                let _ = stdin.write_all(&bytes);
            });
        }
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
