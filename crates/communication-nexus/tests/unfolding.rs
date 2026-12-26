//! A file communicated as a thread of its own, through a fake translator:
//! the root first, then the file's parts inside its thread, each after the
//! one before it.

mod fake;

use communication_nexus::Remembering as _;
use communication_nexus::emission::{
    Content, Emission, Loading_Data, PostRelation, Posting_Data, Uploading_Data,
};
use fake::{Fake, LIVING, Scratch, configure, faculty, nexus};
use meta_signal_communication_nexus::{Choosing, Living};
use signal_communication_nexus::{
    Answering as _, Communication, Diagnostic, DrawingFailure, ErrorCode, EventId,
    FileCommunication, FilePath, HttpStatus, MatrixFailure, MessageReference, Output, PostFailure,
    Refusal, Refused_Data, Subject, Text, Unfinished_Data, Unloaded_Data,
};

const FILE: &str = "/home/li/notes/fit.md";
const PICTURE: &str = "/home/li/notes/owl.png";
const CHART: &str = "flowchart TB\n  a --> b\n";

fn file() -> FileCommunication {
    FileCommunication {
        communication: Communication {
            faculty: faculty("Communication"),
            subject: Subject("The mautrix fit".into()),
            text: Text("What Hermes uses, and how mautrix-go would fit.".into()),
        },
        file_path: FilePath(FILE.into()),
    }
}

/// A ready Nexus whose translator reads the file.
fn reading(scratch: &Scratch) -> communication_nexus::Nexus<Fake> {
    let nexus = nexus(scratch);
    configure(&nexus, Choosing::Everyone);
    nexus.translator.loads.lock().unwrap().push_back(Loading_Data::Text(Text(format!(
        "The first part.\n\n```mermaid\n{CHART}```\n\nThe second part, ![an owl](owl.png) in it.\n\nThe last part.\n"
    ))));
    nexus
}

fn refused(status: i64) -> MatrixFailure {
    MatrixFailure::Refused(Refused_Data {
        http_status: HttpStatus(status),
        error_code: ErrorCode("M_UNKNOWN".into()),
    })
}

/// What was posted, each as its text or its caption, and the message in the
/// root's thread that it follows.
fn posted(nexus: &communication_nexus::Nexus<Fake>) -> Vec<(String, Option<String>)> {
    nexus
        .translator
        .posts()
        .into_iter()
        .map(|post| {
            let said = match post.content {
                Content::Written(written) => written.text.0,
                Content::Shown(shown) => shown.caption.0,
            };
            let after = match post.post_relation {
                PostRelation::Standalone => None,
                PostRelation::Thread(thread) => {
                    assert_eq!(thread.thread_root.0, "$post0");
                    Some(thread.reply_to.0)
                }
            };
            (said, after)
        })
        .collect()
}

#[test]
fn a_file_is_its_root_then_its_parts_in_order_each_after_the_one_before() {
    let scratch = Scratch::new();
    let nexus = reading(&scratch);
    assert_eq!(
        nexus.communicate_file_referenced(&file()),
        Ok(MessageReference("post".into()))
    );
    assert_eq!(
        nexus.translator.kinds(),
        [
            "SignIn", "OpenRoom", "Load", "Draw", "Upload", "Survey", "Written", "Written",
            "Shown", "Written", "Shown", "Written"
        ]
    );
    let sent = nexus.translator.sent();
    let (Emission::Load(load), Emission::Draw(draw), Emission::Upload(upload)) =
        (&sent[2], &sent[3], &sent[4])
    else {
        panic!("the file read, its chart drawn, its picture put up");
    };
    assert_eq!(load.file_path, FilePath(FILE.into()));
    assert_eq!(draw.chart.0, CHART);
    assert_eq!(upload.file_path, FilePath(PICTURE.into()));
    let after = |said: &str, event: &str| (said.to_owned(), Some(event.to_owned()));
    assert_eq!(
        posted(&nexus),
        [
            (
                "What Hermes uses, and how mautrix-go would fit.".to_owned(),
                None
            ),
            after("The first part.", "$post0"),
            after("The mautrix fit", "$post1"),
            after("The second part,", "$post2"),
            after("an owl", "$post3"),
            after(" in it.\n\nThe last part.", "$post4"),
        ]
    );
    let called: Vec<_> = nexus
        .translator
        .posts()
        .into_iter()
        .filter_map(|post| post.living_option)
        .collect();
    assert_eq!(called, [Living(LIVING.into())]);
    // A plain reply of his to any part goes where the root goes.
    for event in 0..6 {
        let root = nexus
            .store
            .root(&EventId(format!("$post{event}")))
            .expect("readable")
            .expect("kept");
        assert_eq!(root.faculty, faculty("Communication"));
        assert_eq!(root.subject, Subject("The mautrix fit".into()));
    }
}

#[test]
fn what_cannot_be_read_or_put_up_refuses_the_whole_before_anything_is_posted() {
    let diagnostic = Diagnostic("no such file".into());
    let unloaded = |path: &str| {
        Refusal::Unloaded(Unloaded_Data {
            file_path: FilePath(path.into()),
            diagnostic: diagnostic.clone(),
        })
    };
    let scratch = Scratch::new();
    let nexus = reading(&scratch);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_front(Loading_Data::Unloaded(diagnostic.clone()));
    nexus.translator.uploads.lock().unwrap().extend([
        Uploading_Data::Unloaded(diagnostic.clone()),
        Uploading_Data::Failure(refused(413)),
    ]);
    assert_eq!(
        nexus.communicate_file_referenced(&file()),
        Err(Output::CommunicateRefused(unloaded(FILE)))
    );
    assert_eq!(
        nexus.communicate_file_referenced(&file()),
        Err(Output::CommunicateRefused(unloaded(PICTURE)))
    );
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Text(Text("![an owl](owl.png)".into())));
    assert_eq!(
        nexus.communicate_file_referenced(&file()),
        Err(Output::CommunicateRefused(Refusal::Undrawn(
            DrawingFailure::MatrixFailure(refused(413))
        )))
    );
    assert!(nexus.translator.posts().is_empty());
}

#[test]
fn the_first_part_that_does_not_go_up_ends_it_and_the_answer_names_the_root() {
    let scratch = Scratch::new();
    let nexus = reading(&scratch);
    nexus.translator.postings.lock().unwrap().extend([
        Ok(Posting_Data::EventId(EventId("$post0".into()))),
        Ok(Posting_Data::EventId(EventId("$post1".into()))),
        Ok(Posting_Data::Failure(refused(413))),
    ]);
    assert_eq!(
        nexus.communicate_file_referenced(&file()),
        Err(Output::CommunicateRefused(Refusal::Unfinished(
            Unfinished_Data {
                message_reference_option: Some(MessageReference("post".into())),
                post_failure: PostFailure::Unposted(refused(413)),
            }
        )))
    );
    assert_eq!(nexus.translator.posts().len(), 3);
}
