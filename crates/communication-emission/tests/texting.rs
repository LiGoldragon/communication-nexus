//! The text the translator writes: the post the living reads, its Matrix
//! thread relation, and the one argument his words reach Flow with.

#![cfg(feature = "emitting")]

use communication_emission::{
    AccessToken, Caption, Content, ContentUri, Deliver_Data, DeliveryContext, FlowAnswer as _,
    FlowRequest as _, FlowSocket, FlowSocketVariable, Height, Homeserver, LocatedFlow,
    MessageContent as _, Picture, Post_Data, PostBody as _, PostRelation, RoomId, Session,
    Shown_Data, Size, Thread_Data, ThreadPurpose, Width, Written_Data,
};
use meta_signal_communication_nexus::{Device, FlowProgram, Living, MatrixClient, Program};
use signal_communication_nexus::{
    Attachment, AttachmentKind, Domain, Faculty, FileName, FilePath, MatrixThread,
    MessageReference, ReplyTo, Role, SavedFile, Subject, Text, ThreadRoom, ThreadRoot, UserId,
};
use translator_contract::{Milliseconds, Timeout};

fn matrix_client() -> MatrixClient {
    MatrixClient(Program(
        "/run/current-system/sw/bin/communication-matrix".into(),
    ))
}

fn timeout() -> Timeout {
    Timeout(Milliseconds(30_000))
}

fn faculty() -> Faculty {
    Faculty {
        role: Role("Code".into()),
        domain: Domain("Communication".into()),
    }
}

fn matrix_thread() -> MatrixThread {
    MatrixThread {
        thread_room: ThreadRoom("!chat:example.org".into()),
        thread_root: ThreadRoot("$root".into()),
        reply_to: ReplyTo("$reply".into()),
    }
}

fn message_reference() -> MessageReference {
    MessageReference("m01ab23cd".into())
}

fn session() -> Session {
    Session {
        homeserver: Homeserver("https://matrix.example.org".into()),
        user_id: UserId("@machine:example.org".into()),
        access_token: AccessToken("unused".into()),
        device: Device("CommunicationNexus".into()),
    }
}

fn delivery(faculty: Faculty, subject: &str, text: &str) -> Deliver_Data {
    Deliver_Data {
        located_flow: LocatedFlow {
            program: Program("/usr/bin/env".into()),
            flow_socket_variable: FlowSocketVariable("FLOW_SOCKET".into()),
            flow_program: FlowProgram("/run/current-system/sw/bin/flow".into()),
            flow_socket: FlowSocket("/fixture/flow.sock".into()),
        },
        delivery_context: DeliveryContext::ShortReference,
        faculty,
        message_reference: message_reference(),
        subject: Subject(subject.into()),
        text: Text(text.into()),
        attachment_option: None,
        timeout: timeout(),
    }
}

fn written(subject: Option<&str>, text: &str) -> Written_Data {
    Written_Data {
        subject_option: subject.map(|subject| Subject(subject.into())),
        text: Text(text.into()),
    }
}

fn post(content: Content, post_relation: PostRelation) -> Post_Data {
    Post_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!destination:example.org".into()),
        content,
        post_relation,
        living_option: None,
        timeout: timeout(),
    }
}

#[test]
fn short_reference_keeps_the_reference_and_genuine_subject_in_context() {
    assert_eq!(
        delivery(faculty(), "The reset rule", "Yes, publish it.").flow_request(),
        "Send.{ { Code Communication } Living.{ «MatrixReply.{ m01ab23cd Some.«The reset rule» }» «Yes, publish it.» } }"
    );
}

#[test]
fn restoring_subject_only_never_includes_the_handle() {
    let restored = Deliver_Data {
        delivery_context: DeliveryContext::SubjectOnly,
        ..delivery(faculty(), "The reset rule", "Yes, publish it now.")
    };
    assert_eq!(
        restored.flow_request(),
        "Send.{ { Code Communication } Living.{ «The reset rule» «Yes, publish it now.» } }"
    );
}

#[test]
fn empty_subject_does_not_change_the_verbatim_words() {
    for subject in ["", " \t"] {
        assert_eq!(
            delivery(faculty(), subject, "Good morning.").flow_request(),
            "Send.{ { Code Communication } Living.{ «MatrixReply.{ m01ab23cd None }» «Good morning.» } }"
        );
    }
}

#[test]
fn what_he_sent_beside_his_words_follows_them_as_a_datom_of_its_own() {
    let voice = Attachment {
        attachment_kind: AttachmentKind::Audio,
        file_name: FileName("Voice message.ogg".into()),
        saved_file: SavedFile::Unsaved,
    };
    let sent = |text: &str, attachment: Attachment| {
        Deliver_Data {
            attachment_option: Some(attachment),
            ..delivery(faculty(), "", text)
        }
        .flow_request()
    };
    assert_eq!(
        sent("", voice),
        "Send.{ { Code Communication } Living.{ «MatrixReply.{ m01ab23cd None }» «Attachment.{ Audio «Voice message.ogg» Unsaved }» } }"
    );
    assert_eq!(
        sent(
            "An owl.",
            Attachment {
                attachment_kind: AttachmentKind::Picture,
                file_name: FileName("owl.jpg".into()),
                saved_file: SavedFile::FilePath(FilePath("/srv/pictures/owl.jpg".into())),
            }
        ),
        "Send.{ { Code Communication } Living.{ «MatrixReply.{ m01ab23cd None }» «An owl.\nAttachment.{ Picture owl.jpg FilePath./srv/pictures/owl.jpg }» } }"
    );
}

#[test]
fn only_flows_taking_of_a_notice_is_one() {
    for (answer, taken) in [
        ("Sent.0a1b", true),
        ("SendRefused.Unregistered", false),
        ("", false),
    ] {
        assert_eq!(answer.is_taking(), taken, "{answer}");
    }
}

#[test]
fn a_text_with_a_subject_reads_the_subject_then_the_text() {
    assert_eq!(
        written(Some("The reset rule"), "It holds one question.").body(),
        "The reset rule\n\nIt holds one question."
    );
    assert_eq!(written(Some("The reset rule"), "").body(), "The reset rule");
}

#[test]
fn a_text_without_a_subject_is_itself_alone() {
    let written = written(None, "It holds one question.");
    assert_eq!(written.body(), "It holds one question.");
    assert_eq!(written.formatted_body(), "<p>It holds one question.</p>\n");
}

#[test]
fn both_presentations_keep_multiline_words_verbatim() {
    use communication_emission::{Context, FlowLiving, MatrixReply};
    use datom_codec::{Actualizing as _, Budget, Potential};
    use protos::ReaderBudget;

    let subject = "«Reset» rule";
    let words = "He said «go», then \\ and » alone.\nA second line.";
    for delivery_context in [
        DeliveryContext::SubjectOnly,
        DeliveryContext::ShortReference,
    ] {
        let delivery = Deliver_Data {
            delivery_context: delivery_context.clone(),
            ..delivery(faculty(), subject, words)
        };
        let request = delivery.flow_request();
        let living = request
            .strip_prefix("Send.{ { Code Communication } Living.")
            .and_then(|text| text.strip_suffix(" }"))
            .expect("one Flow Living request");
        let mut budget = Budget {
            remaining: 4096,
            reader: ReaderBudget::try_from(4096usize).expect("a reader budget"),
            depth: 0,
            maximum_depth: 64,
        };
        let read = Potential::<FlowLiving>::from(living)
            .actualize(&mut budget)
            .expect("the words read back");
        match delivery_context {
            DeliveryContext::SubjectOnly => assert_eq!(read.context, Context(subject.into())),
            DeliveryContext::ShortReference => {
                let reply = read
                    .context
                    .0
                    .strip_prefix("MatrixReply.")
                    .expect("typed context");
                let reply = Potential::<MatrixReply>::from(reply)
                    .actualize(&mut budget)
                    .expect("the reply metadata read back");
                assert_eq!(reply.message_reference, message_reference());
                assert_eq!(reply.subject_option, Some(Subject(subject.into())));
            }
        }
        assert_eq!(read.text, Text(words.into()));
    }
}

#[test]
fn a_text_is_shown_as_html_its_heading_escaped() {
    assert_eq!(
        written(
            Some("The <reset> rule"),
            "**Reset.2** is published:\n\n- one question\n- `one` answer"
        )
        .formatted_body(),
        "<p><strong>The &lt;reset&gt; rule</strong></p>\n\
         <p><strong>Reset.2</strong> is published:</p>\n\
         <ul>\n<li>one question</li>\n<li><code>one</code> answer</li>\n</ul>\n"
    );
}

fn words() -> Content {
    Content::Written(written(None, "It holds one question."))
}

fn owl() -> Content {
    Content::Shown(Shown_Data {
        picture: Picture {
            content_uri: ContentUri("mxc://example.org/owl".into()),
            width: Width(320),
            height: Height(240),
            size: Size(2_048),
        },
        caption: Caption("An owl at dusk".into()),
    })
}

#[test]
fn a_post_in_a_thread_names_its_root_and_the_message_before_it() {
    for (purpose, falling_back) in [
        (ThreadPurpose::Continuation, true),
        (ThreadPurpose::DirectReply, false),
    ] {
        for content in [words(), owl()] {
            let thread = Thread_Data::targeted(&matrix_thread(), purpose.clone());
            let content = post(content, PostRelation::Thread(thread)).content();
            assert_eq!(
                content["m.relates_to"],
                serde_json::json!({
                    "rel_type": "m.thread",
                    "event_id": "$root",
                    "is_falling_back": falling_back,
                    "m.in_reply_to": { "event_id": "$reply" },
                })
            );
        }
    }
}

#[test]
fn a_post_in_the_room_has_no_relation_and_calls_whom_it_names() {
    for content in [words(), owl()] {
        let mut post = post(content, PostRelation::Standalone);
        assert!(post.content().get("m.relates_to").is_none());
        assert_eq!(post.content()["m.mentions"], serde_json::json!({}));
        post.living_option = Some(Living("@li:example.org".into()));
        assert_eq!(
            post.content()["m.mentions"],
            serde_json::json!({ "user_ids": ["@li:example.org"] })
        );
    }
}

#[test]
fn a_picture_is_shown_with_its_caption() {
    let content = owl().content();
    assert_eq!(content["msgtype"], "m.image");
    assert_eq!(content["body"], "An owl at dusk");
    assert_eq!(content["filename"], "An owl at dusk.png");
}
