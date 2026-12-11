//! The text the translator writes: the post the living reads, and the one
//! argument his words reach Flow with.

use communication_nexus::emission::{
    AccessToken, Deliver_Data, Homeserver, Post_Data, RoomId, Session,
};
use communication_translator::{FlowRequest as _, PostBody as _};
use meta_signal_communication_nexus::{CallTimeout, Device, FlowProgram, Living};
use signal_communication_nexus::UserId;
use signal_communication_nexus::{Domain, Faculty, Role, Subject, Text};

fn faculty() -> Faculty {
    Faculty {
        role: Role("Code".into()),
        domain: Domain("Communication".into()),
    }
}

fn delivery(faculty: Faculty, subject: &str, text: &str) -> Deliver_Data {
    Deliver_Data {
        flow_program: FlowProgram("/run/current-system/sw/bin/flow".into()),
        faculty,
        subject: Subject(subject.into()),
        text: Text(text.into()),
        call_timeout: CallTimeout(30),
    }
}

#[test]
fn his_words_reach_a_faculty_as_one_send() {
    assert_eq!(
        delivery(faculty(), "The reset rule", "Yes, publish it.").flow_request(),
        "Send.{ { Code Communication } Living.{ «The reset rule» «Yes, publish it.» } }"
    );
}

#[test]
fn his_words_reach_a_faculty_with_no_subject() {
    assert_eq!(
        delivery(faculty(), "", "Good morning.").flow_request(),
        "Send.{ { Code Communication } Living.{ «» «Good morning.» } }"
    );
}

#[test]
fn a_post_reads_subject_faculty_then_text() {
    let post = Post_Data {
        session: Session {
            homeserver: Homeserver("https://matrix.example.org".into()),
            user_id: UserId("@machine:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("CommunicationNexus".into()),
        },
        room_id: RoomId("!chat:example.org".into()),
        living: Living("@li:example.org".into()),
        faculty: faculty(),
        subject: Subject("The reset rule".into()),
        text: Text("Reset.2 is published; it holds one question for you.".into()),
        call_timeout: CallTimeout(30),
    };
    assert_eq!(
        post.body(),
        "The reset rule\n{ Code Communication }\n\nReset.2 is published; it holds one question for you."
    );
}

#[test]
fn words_with_guillemets_are_quoted_so_they_read_back() {
    use communication_translator::{Compacting as _, FlowLiving};
    use datom_codec::{Actualizing as _, Budget, Potential};
    use protos::ReaderBudget;
    let living = FlowLiving {
        subject: Subject("«Reset» rule".into()),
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
}

#[test]
fn a_post_is_shown_as_html_its_heading_escaped() {
    let post = Post_Data {
        session: Session {
            homeserver: Homeserver("https://matrix.example.org".into()),
            user_id: UserId("@machine:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("CommunicationNexus".into()),
        },
        room_id: RoomId("!chat:example.org".into()),
        living: Living("@li:example.org".into()),
        faculty: faculty(),
        subject: Subject("The <reset> rule".into()),
        text: Text("**Reset.2** is published:\n\n- one question\n- `one` answer".into()),
        call_timeout: CallTimeout(30),
    };
    assert_eq!(
        post.formatted_body(),
        "<p><strong>The &lt;reset&gt; rule</strong><br />\n<code>{ Code Communication }</code></p>\n\
         <p><strong>Reset.2</strong> is published:</p>\n\
         <ul>\n<li>one question</li>\n<li><code>one</code> answer</li>\n</ul>\n"
    );
}
