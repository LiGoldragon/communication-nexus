//! A Communicate carried through a fake translator.

mod fake;

use communication_nexus::emission::{Emission, Posting_Data};
use communication_nexus::{Remembering as _, Root};
use fake::{Scratch, configure, faculty, nexus, session};
use meta_signal_communication_nexus::Choosing;
use signal_communication_nexus::{
    Answering as _, Communication, ErrorCode, EventId, Failure, HttpStatus, Output, Refusal,
    Refused_Data, Subject, Text,
};

fn communication(domain: &str, subject: &str) -> Communication {
    Communication {
        faculty: faculty(domain),
        subject: Subject(subject.into()),
        text: Text("Reset.2 is published; it holds one question for you.".into()),
    }
}

#[test]
fn a_communicate_before_configuration_is_unconfigured() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    assert_eq!(
        nexus.communicate(&communication("Communication", "The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Unconfigured))
    );
    assert!(nexus.translator.sent().is_empty());
}

#[test]
fn a_faculty_not_listed_is_unchosen() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Listed(vec![faculty("Communication")]));
    assert_eq!(
        nexus.communicate(&communication("Elsewhere", "The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Unchosen(faculty(
            "Elsewhere"
        ))))
    );
    assert!(nexus.translator.sent().is_empty());
    assert!(
        nexus
            .communicate(&communication("Communication", "The reset rule"))
            .is_ok()
    );
}

#[test]
fn communicates_sign_in_once_open_the_room_once_and_keep_each_root() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let first = nexus
        .communicate(&communication("Communication", "The reset rule"))
        .expect("posted");
    let second = nexus
        .communicate(&communication("Belief", "The book"))
        .expect("posted");
    assert_eq!(first, EventId("$post0".into()));
    assert_eq!(second, EventId("$post1".into()));
    let kinds: Vec<&str> = nexus
        .translator
        .sent()
        .iter()
        .map(|emission| match emission {
            Emission::SignIn(_) => "SignIn",
            Emission::OpenRoom(_) => "OpenRoom",
            Emission::Post(_) => "Post",
            Emission::Listen(_) => "Listen",
            Emission::Deliver(_) => "Deliver",
        })
        .collect();
    assert_eq!(kinds, ["SignIn", "OpenRoom", "Post", "Post"]);
    assert_eq!(
        nexus.store.root(&first).expect("readable"),
        Some(Root {
            event_id: first,
            faculty: faculty("Communication"),
            subject: Subject("The reset rule".into()),
        })
    );
    assert_eq!(
        nexus
            .store
            .root(&second)
            .expect("readable")
            .map(|root| root.faculty),
        Some(faculty("Belief"))
    );
}

#[test]
fn a_refused_token_is_forgotten_and_the_next_communicate_signs_in_again() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let refused = Failure::Refused(Refused_Data {
        http_status: HttpStatus(401),
        error_code: ErrorCode("M_UNKNOWN_TOKEN".into()),
    });
    nexus.translator.posts.lock().unwrap().extend([
        Posting_Data::Posted(EventId("$first".into())),
        Posting_Data::Unposted(refused.clone()),
    ]);
    nexus
        .communicate(&communication("Communication", "One"))
        .expect("posted");
    assert_eq!(
        nexus.communicate(&communication("Communication", "Two")),
        Err(Output::CommunicateRefused(Refusal::Unposted(refused)))
    );
    assert_eq!(*nexus.session.lock().unwrap(), None);
    nexus
        .communicate(&communication("Communication", "Three"))
        .expect("posted");
    let signings = nexus
        .translator
        .sent()
        .iter()
        .filter(|emission| matches!(emission, Emission::SignIn(_)))
        .count();
    assert_eq!(signings, 2);
    assert_eq!(*nexus.session.lock().unwrap(), Some(session()));
}
