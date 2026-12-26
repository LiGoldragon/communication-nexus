//! The secret reader, whose words never reach an answer, and Flow, whose
//! answer is what it writes whatever it ends with.

#![cfg(feature = "emitting")]

mod place;

use communication_emission::{Flow, FlowCall, Programs, Request, SecretCall, SecretReader};
use meta_signal_communication_nexus::{Entry, Untaken};
use place::{Place, none, shell};
use signal_communication_nexus::{CallFailure, SecretFailure, SecretField};
use translator_contract::{ExitCode, ProcessCallable as _, StandardOutput, Timeout};

const TIMEOUT: Timeout = Timeout(30_000);

#[test]
fn a_secret_is_its_first_line_and_a_failed_read_of_it_says_nothing_it_wrote() {
    let read = |script: &str, secret_field: SecretField| {
        let _place = Place::tuned(&Programs {
            secret_reader: SecretReader(shell(script)),
            ..none()
        });
        SecretCall {
            entry: Entry("example.org/machine".into()),
            secret_field,
            timeout: TIMEOUT,
        }
        .run()
    };
    assert_eq!(
        read(
            "echo \"$0 $1 $2\"; echo login: machine",
            SecretField::Secret
        ),
        Ok("show -o example.org/machine".into())
    );
    assert_eq!(
        read("echo \"$1 $2\"", SecretField::Login),
        Ok("example.org/machine login".into())
    );
    assert_eq!(read("echo", SecretField::Secret), Err(SecretFailure::Empty));
    assert_eq!(
        read("echo the secret >&2; exit 11", SecretField::Secret),
        Err(SecretFailure::ExitCode(ExitCode(11)))
    );
}

#[test]
fn flows_answer_is_what_it_writes_whatever_it_ends_with() {
    let told = |script: &str| {
        let _place = Place::tuned(&Programs {
            flow: Flow(shell(script)),
            ..none()
        });
        FlowCall {
            request: Request("Send.{ … }".into()),
            timeout: TIMEOUT,
        }
        .run()
    };
    assert_eq!(told("test \"$0\" = 'Send.{ … }' && echo Sent.0a1b"), Ok(()));
    assert_eq!(
        told("echo SendRefused.Unregistered; exit 1"),
        Err(Untaken::Answered(StandardOutput(
            "SendRefused.Unregistered\n".into()
        )))
    );
    assert!(matches!(
        told("echo 'no socket' >&2; exit 1"),
        Err(Untaken::CallFailure(CallFailure::FailedTool(_)))
    ));
}
