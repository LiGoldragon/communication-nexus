//! The call of each program the translator is tuned to, and every way it
//! can end. The program is looked up at the call.

use std::io;

use meta_signal_communication_nexus::Untaken;
use serde_json::Value;
use signal_communication_nexus::{
    CallFailure, Diagnostic, DrawingFailure, ErrorCode, FailedTool_Data, HttpStatus, MatrixFailure,
    Refused_Data, SecretFailure, SecretField,
};
use translator::{Calling as _, Worded as _};
use translator_contract::{
    Ending, ExitCode, PROGRAMS, ProcessCallEnd, ProcessCallable, Program, Resting as _,
    StandardOutput,
};

use crate::generated::flow::FlowTaking;
use crate::generated::programs::{FlowCall, MatrixCall, Programs, RenderCall, SecretCall, Verb};
use crate::picturing::Png;

/// One of the programs the translator is tuned to; none before it was ever
/// tuned.
fn tuned(one: impl FnOnce(Programs) -> Option<Program>) -> Result<Program, CallFailure> {
    PROGRAMS
        .read::<Programs>()
        .ok()
        .and_then(one)
        .ok_or(CallFailure::Untuned)
}

/// What a program wrote, where it ended with 0.
trait Written {
    fn written(self) -> Result<String, CallFailure>;
}

impl Written for ProcessCallEnd {
    fn written(self) -> Result<String, CallFailure> {
        let returned = match self {
            Self::Unstarted(unstarted) => return Err(CallFailure::Unstarted(unstarted)),
            Self::Stopped(stopped) => return Err(CallFailure::Stopped(stopped)),
            Self::ProcessReturn(returned) => returned,
        };
        match returned.ending {
            Ending::ExitCode(ExitCode(0)) => Ok(returned.standard_output.0),
            Ending::ExitCode(exit_code) => Err(CallFailure::FailedTool(FailedTool_Data {
                exit_code,
                standard_error: returned.standard_error,
            })),
            Ending::ProcessSignal(signal) => Err(CallFailure::ProcessSignal(signal)),
        }
    }
}

impl Verb {
    /// The verb as the Matrix client reads it.
    fn word(&self) -> &'static str {
        match self {
            Verb::Login => "login",
            Verb::Whoami => "whoami",
            Verb::CreateRoom => "create-room",
            Verb::State => "state",
            Verb::Send => "send",
            Verb::Upload => "upload",
            Verb::Sync => "sync",
            Verb::GapPart => "gap-part",
            Verb::Event => "event",
            Verb::FetchPicture => "fetch-picture",
        }
    }
}

/// A pinned executable from an older bundle names the packaged client,
/// not a custom selection. A new bundle carries its matching protocol
/// implementation; use its executable without rewriting the saved argv.
fn packaged_matrix(mut program: Program) -> Program {
    let path = std::path::Path::new(&program.path.0);
    let package = path.parent().and_then(std::path::Path::parent);
    let from_bundle = package.is_some_and(|package| {
        path.file_name()
            .is_some_and(|name| name == "communication-matrix")
            && path
                .parent()
                .and_then(std::path::Path::file_name)
                .is_some_and(|name| name == "bin")
            && package.parent() == Some(std::path::Path::new("/nix/store"))
            && package
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .and_then(|name| name.split_once('-'))
                .is_some_and(|(_, name)| {
                    matches!(
                        name,
                        "communication-nexus"
                            | "communication-matrix-0.18.6"
                            | "communication-matrix-0.18.7"
                    )
                })
    });
    if from_bundle && let Ok(current) = std::env::var("COMMUNICATION_PACKAGED_MATRIX") {
        program.path.0 = current;
    }
    program
}

impl ProcessCallable for MatrixCall {
    type End = Result<Value, MatrixFailure>;

    fn run(&self) -> Self::End {
        let answer = tuned(|programs| programs.matrix_client.0)
            .map(packaged_matrix)
            .and_then(|program| {
                program
                    .call(
                        &[self.verb.word().to_owned()],
                        &self.request.0,
                        Some(self.timeout),
                    )
                    .written()
            })
            .map_err(MatrixFailure::CallFailure)?;
        serde_json::from_str::<Answer>(&answer)
            .map_err(|error| {
                MatrixFailure::Unintelligible(Diagnostic(format!(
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
    fn answer(self) -> Result<Value, MatrixFailure>;
}

impl Answering for Answer {
    fn answer(self) -> Result<Value, MatrixFailure> {
        match self {
            Self::Answered(answered) => Ok(answered),
            Self::Failed(Failed::Refused { status, errcode }) => {
                Err(MatrixFailure::Refused(Refused_Data {
                    http_status: HttpStatus(status),
                    error_code: ErrorCode(errcode),
                }))
            }
            Self::Failed(Failed::Unreached(diagnostic)) => {
                Err(MatrixFailure::Unreached(Diagnostic(diagnostic)))
            }
            Self::Failed(Failed::Unintelligible(diagnostic)) => {
                Err(MatrixFailure::Unintelligible(Diagnostic(diagnostic)))
            }
        }
    }
}

/// One field of the credential's entry: the secret is its first line, and
/// the others are kept by their name.
impl ProcessCallable for SecretCall {
    type End = Result<String, SecretFailure>;

    fn run(&self) -> Self::End {
        let words = match self.secret_field {
            SecretField::Secret => ["show", "-o", &self.entry.0],
            SecretField::Login => ["show", &self.entry.0, "login"],
            SecretField::Homeserver => ["show", &self.entry.0, "homeserver"],
        };
        let answer = tuned(|programs| programs.secret_reader.0)
            .and_then(|program| {
                program
                    .call(&words.map(str::to_owned), "", Some(self.timeout))
                    .written()
            })
            .map_err(CallFailure::secretly)?;
        let value = match self.secret_field {
            SecretField::Secret => answer.lines().next().unwrap_or_default(),
            SecretField::Login | SecretField::Homeserver => answer.trim(),
        };
        match value {
            "" => Err(SecretFailure::Empty),
            value => Ok(value.to_owned()),
        }
    }
}

/// How the secret reader failed, without what it said.
trait Secretly {
    fn secretly(self) -> SecretFailure;
}

impl Secretly for CallFailure {
    fn secretly(self) -> SecretFailure {
        match self {
            Self::Untuned => SecretFailure::Untuned,
            Self::Unstarted(unstarted) => SecretFailure::Unstarted(unstarted),
            Self::Stopped(stopped) => SecretFailure::Stopped(stopped),
            Self::ProcessSignal(signal) => SecretFailure::ProcessSignal(signal),
            Self::FailedTool(failed) => SecretFailure::ExitCode(failed.exit_code),
        }
    }
}

/// The picture is a file of the call's own, in a directory of its own where
/// the renderer may leave what it works with.
impl ProcessCallable for RenderCall {
    type End = Result<Png, DrawingFailure>;

    fn run(&self) -> Self::End {
        let pictureless =
            |error: io::Error| DrawingFailure::Pictureless(Diagnostic(error.to_string()));
        let directory = tempfile::tempdir_in(".").map_err(pictureless)?;
        let picture = directory.path().join("chart.png");
        tuned(|programs| programs.renderer.0)
            .and_then(|program| {
                program
                    .call(
                        &[picture.to_string_lossy().into_owned()],
                        &self.mermaid.0,
                        Some(self.timeout),
                    )
                    .written()
            })
            .map_err(DrawingFailure::CallFailure)?;
        let bytes = std::fs::read(&picture).map_err(pictureless)?;
        Png::try_from(bytes)
            .map_err(|refusal| DrawingFailure::Pictureless(Diagnostic(refusal.to_string())))
    }
}

/// Flow says on its standard output what it did with the request, whatever
/// it then ends with; its taking of it, read as its type, is the delivery.
impl ProcessCallable for FlowCall {
    type End = Result<(), Untaken>;

    fn run(&self) -> Self::End {
        let end = tuned(|programs| programs.flow.0).map(|program| {
            program.call(
                std::slice::from_ref(&self.request.0),
                "",
                Some(self.timeout),
            )
        });
        let answer = match end {
            Ok(ProcessCallEnd::ProcessReturn(returned))
                if !returned.standard_output.0.is_empty() =>
            {
                returned.standard_output.0
            }
            end => end
                .and_then(ProcessCallEnd::written)
                .map_err(Untaken::CallFailure)?,
        };
        if FlowTaking::read(&answer).is_ok() {
            Ok(())
        } else {
            Err(Untaken::Answered(StandardOutput(answer)))
        }
    }
}
