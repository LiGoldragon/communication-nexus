//! The text the translator writes: the post the living reads, and the one
//! argument his words reach Flow with.

use communication_nexus::emission::{
    AccessToken, Deliver_Data, Homeserver, Post_Data, RoomId, Session, UserId,
};
use communication_translator::{FlowRequest as _, PostBody as _};
use meta_signal_communication_nexus::{CallTimeout, Device, FlowProgram, Living};
use signal_communication_nexus::{
    Address_Data, Aspect, Domain, Faculty_Data, Model, Role, Subject, Target, Text, Topic,
};

fn address() -> Target {
    Target::Address(Address_Data {
        aspect: Aspect("Mind".into()),
        topic: Topic("communication".into()),
        model: Model("Opus".into()),
    })
}

fn faculty() -> Target {
    Target::Faculty(Faculty_Data {
        role: Role("Direction".into()),
        domain: Domain("Code".into()),
    })
}

fn delivery(target: Target, subject: &str, text: &str) -> Deliver_Data {
    Deliver_Data {
        flow_program: FlowProgram("/run/current-system/sw/bin/flow".into()),
        target,
        subject: Subject(subject.into()),
        text: Text(text.into()),
        call_timeout: CallTimeout(30),
    }
}

#[test]
fn his_words_reach_an_address_as_one_send() {
    assert_eq!(
        delivery(address(), "The reset rule", "Yes, publish it.").flow_request(),
        "Send.{ { Mind communication Opus } Living.{ «The reset rule» «Yes, publish it.» } }"
    );
}

#[test]
fn his_words_reach_a_faculty_with_no_subject() {
    assert_eq!(
        delivery(faculty(), "", "Good morning.").flow_request(),
        "Send.{ { Direction Code } Living.{ «» «Good morning.» } }"
    );
}

#[test]
fn a_post_reads_subject_target_then_text() {
    let post = Post_Data {
        session: Session {
            homeserver: Homeserver("https://matrix.example.org".into()),
            user_id: UserId("@machine:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("CommunicationNexus".into()),
        },
        room_id: RoomId("!chat:example.org".into()),
        living: Living("@li:example.org".into()),
        target: address(),
        subject: Subject("The reset rule".into()),
        text: Text("Reset.2 is published; it holds one question for you.".into()),
        call_timeout: CallTimeout(30),
    };
    assert_eq!(
        post.body(),
        "The reset rule\nAddress.{ Mind communication Opus }\n\nReset.2 is published; it holds one question for you."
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
