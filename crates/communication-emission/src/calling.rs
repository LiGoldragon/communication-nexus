//! A program called through the shared adapter: one `ProcessCall`, run as a
//! process group of its own within its bounds, and what it answered. The
//! Matrix client's answer is read here as the homeserver's JSON, or as the
//! `Failure` it was; every other program's output is read by its emission.

use meta_signal_communication_nexus::MatrixClient;
use serde_json::Value;
use signal_communication_nexus::{Diagnostic, ErrorCode, Failure, HttpStatus, Refused_Data};
use translator_contract::{
    Argument, Arguments, Bounds, Emittable as _, ProcessCall, ProcessOutcome, Program, Returned,
    StandardInput, Timeout, Unfinished, Unstarted,
};

/// A program's run, once it ended by itself: its status and both its
/// outputs. A run that did not end by itself is said in words, which its
/// caller puts after the program's name.
pub trait Called {
    fn called(&self) -> Result<Returned, Diagnostic>;
}

impl Called for ProcessCall {
    fn called(&self) -> Result<Returned, Diagnostic> {
        match self.emit() {
            ProcessOutcome::Returned(returned) => Ok(returned),
            ProcessOutcome::Unstarted(Unstarted::Bounds) => Err(Diagnostic(format!(
                "was not started: its bounds are not a timeout and an output limit ({:?})",
                self.bounds
            ))),
            ProcessOutcome::Unstarted(Unstarted::Spawn(error)) => {
                Err(Diagnostic(format!("could not be started: {error}")))
            }
            ProcessOutcome::Unfinished(Unfinished::Deadline) => Err(Diagnostic(format!(
                "did not finish within {} milliseconds",
                self.bounds.timeout.0
            ))),
            ProcessOutcome::Unfinished(Unfinished::OutputLimit) => Err(Diagnostic(format!(
                "wrote more than {} bytes",
                self.bounds.output_limit.0
            ))),
            ProcessOutcome::Unfinished(Unfinished::Pipe(error)) => {
                Err(Diagnostic(format!("could not be read: {error}")))
            }
            ProcessOutcome::Unfinished(Unfinished::Wait(error)) => {
                Err(Diagnostic(format!("could not be waited on: {error}")))
            }
        }
    }
}

/// One call of a program the configuration names, given its arguments and
/// what is on its standard input.
pub trait Calling {
    fn call(
        &self,
        arguments: Vec<String>,
        standard_input: StandardInput,
        bounds: &Bounds,
    ) -> ProcessCall;
}

impl Calling for str {
    fn call(
        &self,
        arguments: Vec<String>,
        standard_input: StandardInput,
        bounds: &Bounds,
    ) -> ProcessCall {
        ProcessCall {
            program: Program(self.to_owned()),
            arguments: Arguments(arguments.into_iter().map(Argument).collect()),
            standard_input,
            bounds: bounds.clone(),
        }
    }
}

/// What the Matrix client is asked to do: its one argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Login,
    Whoami,
    CreateRoom,
    State,
    Send,
    Upload,
    Sync,
    Event,
    FetchPicture,
}

impl Verb {
    /// The verb as the client reads it.
    pub fn name(self) -> &'static str {
        match self {
            Verb::Login => "login",
            Verb::Whoami => "whoami",
            Verb::CreateRoom => "create-room",
            Verb::State => "state",
            Verb::Send => "send",
            Verb::Upload => "upload",
            Verb::Sync => "sync",
            Verb::Event => "event",
            Verb::FetchPicture => "fetch-picture",
        }
    }
}

/// A Matrix call's request: the JSON object the client reads on its
/// standard input, the session among it.
pub struct Request(pub Value);

/// A Matrix call made through the client program.
pub trait MatrixCalling {
    /// The homeserver's answer to `verb`, or the failure it was.
    fn matrix(&self, verb: Verb, request: Request, bounds: &Bounds) -> Result<Value, Failure>;
}

impl MatrixCalling for MatrixClient {
    fn matrix(&self, verb: Verb, request: Request, bounds: &Bounds) -> Result<Value, Failure> {
        let unreached =
            |what: String| Failure::Unreached(Diagnostic(format!("the Matrix client {what}")));
        let returned = self
            .0
            .0
            .call(
                vec![verb.name().to_owned()],
                StandardInput::Text(request.0.to_string()),
                bounds,
            )
            .called()
            .map_err(|diagnostic| unreached(diagnostic.0))?;
        if !returned.status.success() {
            return Err(unreached(format!(
                "ended with {}: {}",
                returned.status,
                returned.stderr.last_word()
            )));
        }
        serde_json::from_slice::<Answer>(&returned.stdout)
            .map_err(|error| {
                Failure::Unintelligible(Diagnostic(format!(
                    "the Matrix client's answer is not one answer object: {error}"
                )))
            })?
            .answer()
    }
}

/// The client's answer, as the wire writes it: one object of one key, what
/// it answered or how it failed. Anything else is not an answer.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Answer {
    Answered(Value),
    Failed(Failed),
}

/// How a call failed, as the client read it: the homeserver's refusal with
/// its status and errcode, both written, the errcode empty where the
/// homeserver gave none; no answer reached; or one that could not be read.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Failed {
    Refused { status: i64, errcode: String },
    Unreached(String),
    Unintelligible(String),
}

/// The client's answer read: what it answered, or the failure it was.
trait Answering {
    fn answer(self) -> Result<Value, Failure>;
}

impl Answering for Answer {
    fn answer(self) -> Result<Value, Failure> {
        match self {
            Self::Answered(answered) => Ok(answered),
            Self::Failed(Failed::Refused { status, errcode }) => {
                Err(Failure::Refused(Refused_Data {
                    http_status: HttpStatus(status),
                    error_code: ErrorCode(errcode),
                }))
            }
            Self::Failed(Failed::Unreached(diagnostic)) => {
                Err(Failure::Unreached(Diagnostic(diagnostic)))
            }
            Self::Failed(Failed::Unintelligible(diagnostic)) => {
                Err(Failure::Unintelligible(Diagnostic(diagnostic)))
            }
        }
    }
}

/// The bounds of a call that first waits on the homeserver for `waiting`
/// milliseconds: the wait, and the call's own bounds beyond it.
pub trait Waiting {
    fn beyond(&self, waiting: i64) -> Bounds;
}

impl Waiting for Bounds {
    fn beyond(&self, waiting: i64) -> Bounds {
        Bounds {
            timeout: Timeout(self.timeout.0.saturating_add(waiting)),
            output_limit: self.output_limit,
        }
    }
}

/// The last thing a program said on its standard error, as one line.
pub trait LastWord {
    fn last_word(&self) -> String;
}

impl LastWord for [u8] {
    fn last_word(&self) -> String {
        String::from_utf8_lossy(self)
            .lines()
            .map(str::trim)
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("nothing on standard error")
            .to_owned()
    }
}
