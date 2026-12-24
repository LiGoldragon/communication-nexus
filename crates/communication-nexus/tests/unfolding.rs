//! A file communicated as a thread of its own, through a fake translator:
//! the root first, then the file's parts inside its thread, each after the
//! one before it.

mod fake;

use communication_nexus::emission::{
    Access, Audience, Caption, Emission, Extending_Data, Loading_Data, PostRelation,
    Surveying_Data, Uploading_Data,
};
use communication_nexus::{Remembering as _, Root};
use fake::{LIVING, MACHINE, ROOM, Scratch, configure, faculty, nexus, private};
use meta_signal_communication_nexus::Choosing;
use signal_communication_nexus::{
    Answering as _, Communication, Diagnostic, ErrorCode, EventId, Failure, FileCommunication,
    FilePath, HttpStatus, MatrixThread, Output, Refusal, Refused_Data, ReplyTo, Subject, Text,
    ThreadRoom, ThreadRoot, Unloaded_Data, UserId,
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

fn written() -> Text {
    Text(format!(
        "The first part.\n\n```mermaid\n{CHART}```\n\nThe second part, ![an owl](owl.png) in it.\n\nThe last part.\n"
    ))
}

fn kinds(emissions: &[Emission]) -> Vec<&'static str> {
    emissions
        .iter()
        .map(|emission| match emission {
            Emission::SignIn(_) => "SignIn",
            Emission::OpenRoom(_) => "OpenRoom",
            Emission::Survey(_) => "Survey",
            Emission::Draw(_) => "Draw",
            Emission::Post(_) => "Post",
            Emission::Show(_) => "Show",
            Emission::Listen(_) => "Listen",
            Emission::Deliver(_) => "Deliver",
            Emission::Load(_) => "Load",
            Emission::Upload(_) => "Upload",
            Emission::Extend(_) => "Extend",
            Emission::ReadPost(_) => "ReadPost",
            Emission::FetchPicture(_) => "FetchPicture",
        })
        .collect()
}

fn after(event: &str) -> MatrixThread {
    MatrixThread {
        thread_room: ThreadRoom(ROOM.into()),
        thread_root: ThreadRoot("$post0".into()),
        reply_to: ReplyTo(event.into()),
    }
}

fn unreached() -> Failure {
    Failure::Refused(Refused_Data {
        http_status: HttpStatus(500),
        error_code: ErrorCode("M_UNKNOWN".into()),
    })
}

/// What was posted after the root, each as its text or its caption, and
/// the message it follows.
fn posted_after_root(emissions: &[Emission]) -> Vec<(String, MatrixThread)> {
    emissions
        .iter()
        .filter_map(|emission| match emission {
            Emission::Extend(part) => Some((part.text.0.clone(), part.matrix_thread.clone())),
            Emission::Show(show) => Some((
                show.caption.0.clone(),
                show.matrix_thread_option.clone().expect("in the thread"),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_file_is_its_root_then_its_parts_in_order_each_after_the_one_before() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Loaded(written()));
    assert_eq!(
        nexus.communicate_file(&file()),
        Ok(EventId("$post0".into()))
    );
    let sent = nexus.translator.sent();
    assert_eq!(
        kinds(&sent),
        [
            "SignIn", "OpenRoom", "Load", "Draw", "Upload", "Survey", "Post", "Survey", "Extend",
            "Survey", "Show", "Survey", "Extend", "Survey", "Show", "Survey", "Extend"
        ]
    );
    let Emission::Load(load) = &sent[2] else {
        panic!("a load");
    };
    assert_eq!(load.file_path, FilePath(FILE.into()));
    let Emission::Draw(draw) = &sent[3] else {
        panic!("a draw");
    };
    assert_eq!(draw.chart.0, CHART);
    let Emission::Upload(upload) = &sent[4] else {
        panic!("an upload");
    };
    assert_eq!(upload.file_path, FilePath(PICTURE.into()));
    let Emission::Post(root) = &sent[6] else {
        panic!("the root");
    };
    assert_eq!(root.post_relation, PostRelation::Standalone);
    assert_eq!(root.subject, Subject("The mautrix fit".into()));
    assert_eq!(
        root.text,
        Text("What Hermes uses, and how mautrix-go would fit.".into())
    );
    assert_eq!(
        posted_after_root(&sent),
        [
            ("The first part.".to_owned(), after("$post0")),
            ("The mautrix fit".to_owned(), after("$part0")),
            ("The second part,".to_owned(), after("$shown0")),
            ("an owl".to_owned(), after("$part1")),
            (" in it.\n\nThe last part.".to_owned(), after("$shown1")),
        ]
    );
    let Emission::Show(owl) = &sent[14] else {
        panic!("the owl");
    };
    assert_eq!(owl.caption, Caption("an owl".into()));
    assert_eq!(owl.picture.content_uri.0, "mxc://example.org/upload0");
    assert_eq!(
        nexus
            .store
            .root(&EventId("$post0".into()))
            .expect("readable"),
        Some(Root {
            event_id: EventId("$post0".into()),
            faculty: faculty("Communication"),
            subject: Subject("The mautrix fit".into()),
        })
    );
}

#[test]
fn a_file_that_cannot_be_read_is_refused_before_anything_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let diagnostic = Diagnostic("no such file".into());
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Unloaded(diagnostic.clone()));
    assert_eq!(
        nexus.communicate_file(&file()),
        Err(Output::CommunicateRefused(Refusal::Unloaded(
            Unloaded_Data {
                file_path: FilePath(FILE.into()),
                diagnostic,
            }
        )))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Load"]
    );
}

#[test]
fn a_picture_that_is_no_png_is_refused_before_anything_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Loaded(written()));
    let diagnostic = Diagnostic("it does not begin with the PNG signature".into());
    nexus
        .translator
        .uploads
        .lock()
        .unwrap()
        .push_back(Uploading_Data::Unloaded(diagnostic.clone()));
    assert_eq!(
        nexus.communicate_file(&file()),
        Err(Output::CommunicateRefused(Refusal::Unloaded(
            Unloaded_Data {
                file_path: FilePath(PICTURE.into()),
                diagnostic,
            }
        )))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Load", "Draw", "Upload"]
    );
}

#[test]
fn a_picture_the_homeserver_does_not_take_is_refused_undrawn_before_anything_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Loaded(written()));
    nexus
        .translator
        .uploads
        .lock()
        .unwrap()
        .push_back(Uploading_Data::Unuploaded(unreached()));
    assert_eq!(
        nexus.communicate_file(&file()),
        Err(Output::CommunicateRefused(Refusal::Undrawn(unreached())))
    );
    assert!(
        !kinds(&nexus.translator.sent())
            .iter()
            .any(|kind| matches!(*kind, "Post" | "Extend" | "Show"))
    );
}

#[test]
fn a_part_that_fails_is_reported_and_the_rest_follow_the_last_one_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Loaded(written()));
    nexus
        .translator
        .extends
        .lock()
        .unwrap()
        .push_back(Extending_Data::Unextended(unreached()));
    assert_eq!(
        nexus.communicate_file(&file()),
        Ok(EventId("$post0".into()))
    );
    let followed: Vec<ReplyTo> = posted_after_root(&nexus.translator.sent())
        .into_iter()
        .map(|(_, thread)| thread.reply_to)
        .collect();
    assert_eq!(
        followed,
        [
            ReplyTo("$post0".into()),
            ReplyTo("$post0".into()),
            ReplyTo("$shown0".into()),
            ReplyTo("$part0".into()),
            ReplyTo("$shown1".into()),
        ]
    );
}

#[test]
fn a_room_overheard_after_the_root_takes_none_of_the_rest() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .loads
        .lock()
        .unwrap()
        .push_back(Loading_Data::Loaded(written()));
    nexus.translator.surveys.lock().unwrap().extend([
        Surveying_Data::Surveyed(private()),
        Surveying_Data::Surveyed(Audience {
            user_id_vector: vec![
                UserId(MACHINE.into()),
                UserId(LIVING.into()),
                UserId("@outsider:example.org".into()),
            ],
            access: Access::Closed,
        }),
    ]);
    assert_eq!(
        nexus.communicate_file(&file()),
        Ok(EventId("$post0".into()))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        [
            "SignIn", "OpenRoom", "Load", "Draw", "Upload", "Survey", "Post", "Survey"
        ]
    );
}
