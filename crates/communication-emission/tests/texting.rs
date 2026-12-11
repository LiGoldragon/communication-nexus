//! The text the translator writes: the post the living reads, its Matrix
//! thread relation, and the one argument his words reach Flow with.

#![cfg(feature = "emitting")]

use communication_emission::{
    AccessToken, Caption, ContentUri, Deliver_Data, DeliveryContext, Extend_Data, FlowRequest as _,
    FlowSocket, FlowSocketVariable, Height, Homeserver, LocatedFlow, MessageContent as _, Picture,
    Post_Data, PostBody as _, RoomId, Session, Show_Data, Size, Width, Writing,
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
        delivery_context: DeliveryContext::Referenced,
        faculty,
        message_reference: message_reference(),
        subject: Subject(subject.into()),
        text: Text(text.into()),
        writing: Writing::Written,
        bounds: bounds(),
    }
}

fn post(matrix_thread_option: Option<MatrixThread>) -> Post_Data {
    Post_Data {
        matrix_client: matrix_client(),
        session: session(),
        room_id: RoomId("!destination:example.org".into()),
        living: Living("@li:example.org".into()),
        subject: Subject("The reset rule".into()),
        text: Text("Reset.2 is published; it holds one question for you.".into()),
        matrix_thread_option,
        bounds: bounds(),
    }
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
fn his_words_reach_a_faculty_with_only_a_message_reference_as_context() {
    assert_eq!(
        delivery(faculty(), "The reset rule", "Yes, publish it.").flow_request(),
        "Send.{ { Code Communication } Living.{ «MatrixMessage.{ m01ab23cd «The reset rule» }» «Yes, publish it.» } }"
    );
}

#[test]
fn his_edit_reaches_a_faculty_marked_with_the_same_reference() {
    let edit = Deliver_Data {
        writing: Writing::Edited,
        ..delivery(faculty(), "The reset rule", "Yes, publish it now.")
    };
    assert_eq!(
        edit.flow_request(),
        "Send.{ { Code Communication } Living.{ «MatrixMessageEdit.{ m01ab23cd «The reset rule» }» «Yes, publish it now.» } }"
    );
}

#[test]
fn empty_subject_does_not_change_the_verbatim_words() {
    assert_eq!(
        delivery(faculty(), "", "Good morning.").flow_request(),
        "Send.{ { Code Communication } Living.{ «MatrixMessage.{ m01ab23cd «» }» «Good morning.» } }"
    );
}

#[test]
fn a_root_reads_its_subject_then_its_text() {
    assert_eq!(
        post(None).body(),
        "The reset rule\n\nReset.2 is published; it holds one question for you."
    );
}

#[test]
fn a_post_inside_a_thread_is_its_text_alone() {
    let post = post(Some(matrix_thread()));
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
fn words_with_guillemets_are_quoted_so_they_read_back() {
    use communication_emission::{
        Compacting as _, Context, FlowContext, FlowLiving, MatrixMessage_Data,
    };
    use datom_codec::{Actualizing as _, Budget, Potential};
    use protos::ReaderBudget;
    let context = FlowContext::MatrixMessage(MatrixMessage_Data {
        message_reference: message_reference(),
        subject: Subject("«Reset» rule".into()),
    })
    .compact_text();
    let living = FlowLiving {
        context: Context(context.clone()),
        text: Text("He said «go», then \\ and » alone.\nA second line.".into()),
    };
    let text = living.compact_text();
    let mut budget = Budget {
        remaining: 4096,
        reader: ReaderBudget::try_from(4096usize).expect("a reader budget"),
        depth: 0,
        maximum_depth: 64,
    };
    let read = Potential::<FlowLiving>::from(text.as_str())
        .actualize(&mut budget)
        .expect("the words read back");
    assert_eq!(read, living, "{text}");
    assert!(text.contains("«MatrixMessage."), "{text}");
    let context = Potential::<FlowContext>::from(context.as_str())
        .actualize(&mut budget)
        .expect("the tagged Matrix thread reads back from Context");
    let FlowContext::MatrixMessage(context) = context else {
        panic!("the MatrixMessage variant")
    };
    assert_eq!(context.message_reference, message_reference());
    assert_eq!(context.subject, Subject("«Reset» rule".into()));
}

#[test]
fn a_post_is_shown_as_html_its_heading_escaped() {
    let mut post = post(None);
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
    let post = post(Some(matrix_thread()));
    assert_eq!(post.content()["m.relates_to"], relation());
    // The context's room is not used as a replacement for the request's
    // destination room.
    assert_eq!(post.room_id.0, "!destination:example.org");
}

#[test]
fn a_root_post_has_no_matrix_relationship() {
    assert!(post(None).content().get("m.relates_to").is_none());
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
