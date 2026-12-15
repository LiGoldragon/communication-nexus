//! The text the translator writes: the post the living reads, its Matrix
//! thread relation, and the one argument his words reach Flow with.

#![cfg(feature = "emitting")]

use communication_emission::{
    AccessToken, Caption, ContentUri, Deliver_Data, DeliveryContext, Extend_Data, FlowRequest as _,
    FlowSocket, FlowSocketVariable, Height, Homeserver, LocatedFlow, MessageContent as _, Picture,
    Post_Data, PostBody as _, PostRelation, RoomId, Session, Show_Data, Size, Thread_Data,
    ThreadPurpose, Width,
};
use meta_signal_communication_nexus::{Device, FlowProgram, Living, MatrixClient, Program};
use signal_communication_nexus::{
    Domain, Faculty, MatrixThread, MessageReference, ReplyTo, Role, Subject, Text, ThreadRoom,
    ThreadRoot, UserId,
};
use translator_contract::{Bounds, OutputLimit, Timeout};

fn matrix_client() -> MatrixClient {
    MatrixClient(Program(
        "/run/current-system/sw/bin/communication-matrix".into(),
    ))
}

fn bounds() -> Bounds {
    Bounds {
        timeout: Timeout(30_000),
        output_limit: OutputLimit(16_777_216),
    }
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
        bounds: bounds(),
    }
}

fn post(post_relation: PostRelation) -> Post_Data {
    Post_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!destination:example.org".into()),
        living: Living("@li:example.org".into()),
        subject: Subject("The reset rule".into()),
        text: Text("Reset.2 is published; it holds one question for you.".into()),
        post_relation,
        bounds: bounds(),
    }
}

fn in_thread(purpose: ThreadPurpose) -> PostRelation {
    PostRelation::Thread(Thread_Data::targeted(&matrix_thread(), purpose))
}

fn relation() -> serde_json::Value {
    serde_json::json!({
        "rel_type": "m.thread",
        "event_id": "$root",
        "is_falling_back": true,
        "m.in_reply_to": { "event_id": "$reply" },
    })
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
fn a_root_reads_its_subject_then_its_text() {
    assert_eq!(
        post(PostRelation::Standalone).body(),
        "The reset rule\n\nReset.2 is published; it holds one question for you."
    );
}

#[test]
fn a_room_post_has_no_empty_heading_or_relation() {
    let post = Post_Data {
        subject: Subject(String::new()),
        ..post(PostRelation::Standalone)
    };
    assert_eq!(post.body(), post.text.0);
    assert_eq!(post.formatted_body(), format!("<p>{}</p>\n", post.text.0));
    assert!(post.content().get("m.relates_to").is_none());
}

#[test]
fn a_post_inside_a_thread_is_its_text_alone() {
    let post = post(in_thread(ThreadPurpose::Continuation));
    assert_eq!(
        post.body(),
        "Reset.2 is published; it holds one question for you."
    );
    assert_eq!(
        post.formatted_body(),
        "<p>Reset.2 is published; it holds one question for you.</p>\n"
    );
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
fn a_post_is_shown_as_html_its_heading_escaped() {
    let mut post = post(PostRelation::Standalone);
    post.subject = Subject("The <reset> rule".into());
    post.text = Text("**Reset.2** is published:\n\n- one question\n- `one` answer".into());
    assert_eq!(
        post.formatted_body(),
        "<p><strong>The &lt;reset&gt; rule</strong></p>\n\
         <p><strong>Reset.2</strong> is published:</p>\n\
         <ul>\n<li>one question</li>\n<li><code>one</code> answer</li>\n</ul>\n"
    );
}

#[test]
fn a_post_in_an_existing_thread_names_its_root_and_its_reply_only_as_fallback() {
    let post = post(in_thread(ThreadPurpose::Continuation));
    assert_eq!(post.content()["m.relates_to"], relation());
    // The context's room is not used as a replacement for the request's
    // destination room.
    assert_eq!(post.room_id.0, "!destination:example.org");
}

#[test]
fn a_root_post_has_no_matrix_relationship() {
    let content = post(PostRelation::Standalone).content();
    assert!(content.get("m.relates_to").is_none());
    assert_eq!(
        content["m.mentions"],
        serde_json::json!({ "user_ids": ["@li:example.org"] })
    );
}

#[test]
fn a_direct_reply_names_the_same_root_and_exact_target_without_mentioning_anyone() {
    let content = post(in_thread(ThreadPurpose::DirectReply)).content();
    let mut expected = relation();
    expected["is_falling_back"] = false.into();
    assert_eq!(content["m.relates_to"], expected);
    assert_eq!(content["m.mentions"], serde_json::json!({}));
}

#[test]
fn a_picture_in_an_existing_thread_has_the_same_relationship() {
    let show = Show_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!chat:example.org".into()),
        picture: Picture {
            content_uri: ContentUri("mxc://example.org/chart".into()),
            width: Width(640),
            height: Height(480),
            size: Size(12_345),
        },
        caption: Caption("The chart".into()),
        matrix_thread_option: Some(matrix_thread()),
        bounds: bounds(),
    };
    assert_eq!(show.content()["m.relates_to"], relation());
}

#[test]
fn a_part_of_a_file_is_its_text_alone_mentioning_no_one_after_the_one_before_it() {
    let part = Extend_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!chat:example.org".into()),
        text: Text("**Then** the second part.".into()),
        matrix_thread: matrix_thread(),
        bounds: bounds(),
    };
    let content = part.content();
    assert_eq!(content["msgtype"], "m.text");
    assert_eq!(content["body"], "**Then** the second part.");
    assert_eq!(
        content["formatted_body"],
        "<p><strong>Then</strong> the second part.</p>\n"
    );
    assert_eq!(content["m.mentions"], serde_json::json!({}));
    assert_eq!(content["m.relates_to"], relation());
}

#[test]
fn a_picture_is_shown_with_its_caption() {
    let show = Show_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!chat:example.org".into()),
        picture: Picture {
            content_uri: ContentUri("mxc://example.org/owl".into()),
            width: Width(320),
            height: Height(240),
            size: Size(2_048),
        },
        caption: Caption("An owl at dusk".into()),
        matrix_thread_option: None,
        bounds: bounds(),
    };
    let content = show.content();
    assert_eq!(content["body"], "An owl at dusk");
    assert_eq!(content["filename"], "An owl at dusk.png");
    assert!(content.get("m.relates_to").is_none());
}
