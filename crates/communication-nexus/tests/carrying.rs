//! A Communicate carried through a fake translator.

mod fake;

use communication_nexus::emission::{
    Access, Audience, Batch, Caption, ContentUri, Drawing_Data, Emission, Hearing_Data,
    Hearing_Data_Heard_Data, Height, Picture, Place, PostRelation, Posting_Data, Showing_Data,
    Size, Surveying_Data, Thread_Data, ThreadPurpose, Width, Words, Writing,
};
use communication_nexus::{Heard, Hearing as _, Remembering as _, Root};
use fake::{LIVING, MACHINE, ROOM, Scratch, configure, faculty, nexus, private, session};
use meta_signal_communication_nexus::Choosing;
use nexus::Unobserved;
use signal_communication_nexus::UserId;
use signal_communication_nexus::{
    Answering as _, Communication, ErrorCode, EventId, Failure, HttpStatus, Output, Overhearer,
    Refusal, Refused_Data, Subject, Text, ThreadRoot,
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
        .collect();
    assert_eq!(
        kinds,
        ["SignIn", "OpenRoom", "Survey", "Post", "Survey", "Post"]
    );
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
        Ok(Posting_Data::EventId(EventId("$first".into()))),
        Ok(Posting_Data::Failure(refused.clone())),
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

const CHART: &str = "graph TD\n  A[Question] --> B[Answer]\n";

#[test]
fn an_unobserved_post_is_answered_unobserved_and_nothing_is_kept() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .posts
        .lock()
        .unwrap()
        .push_back(Err(Unobserved::Unanswered));
    assert_eq!(
        nexus.communicate(&communication("Communication", "One")),
        Err(Output::Unobserved(Unobserved::Unanswered))
    );
    assert_eq!(
        nexus
            .store
            .root(&EventId("$post0".into()))
            .expect("readable"),
        None
    );
    assert_eq!(
        nexus
            .communicate(&communication("Communication", "Two"))
            .expect("posted"),
        EventId("$post0".into())
    );
}

fn charted(subject: &str) -> Communication {
    Communication {
        faculty: faculty("Communication"),
        subject: Subject(subject.into()),
        text: Text(format!(
            "The first paragraph.\n\n```mermaid\n{CHART}```\n\nThe second paragraph.\n"
        )),
    }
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

fn unreached() -> Failure {
    Failure::Refused(Refused_Data {
        http_status: HttpStatus(500),
        error_code: ErrorCode("M_UNKNOWN".into()),
    })
}

#[test]
fn a_chart_is_drawn_before_the_text_without_it_is_posted_and_the_picture_shown_after() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let event_id = nexus
        .communicate(&charted("The reset rule"))
        .expect("posted");
    assert_eq!(event_id, EventId("$post0".into()));
    let sent = nexus.translator.sent();
    assert_eq!(
        kinds(&sent),
        [
            "SignIn", "OpenRoom", "Draw", "Survey", "Post", "Survey", "Show"
        ]
    );
    let Emission::Draw(draw) = &sent[2] else {
        panic!("a draw");
    };
    assert_eq!(draw.chart.0, CHART);
    assert_eq!(draw.session, session());
    assert_eq!(draw.renderer, fake::renderer());
    let Emission::Post(post) = &sent[4] else {
        panic!("a post");
    };
    assert!(post.text.0.contains("The first paragraph."));
    assert!(post.text.0.contains("The second paragraph."));
    assert!(!post.text.0.contains("mermaid"));
    assert!(!post.text.0.contains("A[Question]"));
    let Emission::Show(show) = &sent[6] else {
        panic!("a show");
    };
    assert_eq!(
        show.picture,
        Picture {
            content_uri: ContentUri("mxc://example.org/picture0".into()),
            width: Width(640),
            height: Height(480),
            size: Size(12_345),
        }
    );
    assert_eq!(show.caption, Caption("The reset rule".into()));
    assert_eq!(show.room_id.0, ROOM);
    assert_eq!(
        nexus
            .store
            .root(&EventId("$shown0".into()))
            .expect("readable"),
        Some(Root {
            event_id: EventId("$shown0".into()),
            faculty: faculty("Communication"),
            subject: Subject("The reset rule".into()),
        })
    );
}

#[test]
fn several_charts_are_drawn_in_order_then_shown_in_order() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let communication = Communication {
        faculty: faculty("Communication"),
        subject: Subject("Two charts".into()),
        text: Text(
            "One.\n\n```mermaid\ngraph TD\n  A-->B\n```\n\nTwo.\n\n```mermaid\ngraph TD\n  C-->D\n```\n"
                .into(),
        ),
    };
    nexus.communicate(&communication).expect("posted");
    let sent = nexus.translator.sent();
    assert_eq!(
        kinds(&sent),
        [
            "SignIn", "OpenRoom", "Draw", "Draw", "Survey", "Post", "Survey", "Show", "Survey",
            "Show"
        ]
    );
    let sources: Vec<String> = sent
        .iter()
        .filter_map(|emission| match emission {
            Emission::Draw(draw) => Some(draw.chart.0.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sources, ["graph TD\n  A-->B\n", "graph TD\n  C-->D\n"]);
    let uris: Vec<String> = sent
        .iter()
        .filter_map(|emission| match emission {
            Emission::Show(show) => Some(show.picture.content_uri.0.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        uris,
        ["mxc://example.org/picture0", "mxc://example.org/picture1"]
    );
}

#[test]
fn a_reply_in_the_pictures_thread_reaches_the_faculty_of_the_text() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate(&charted("The reset rule"))
        .expect("posted");
    nexus.translator.listens.lock().unwrap().extend([
        Hearing_Data::Heard(Hearing_Data_Heard_Data {
            words_vector: vec![],
            timeline: communication_nexus::emission::Timeline::Whole,
            batch: Batch("b1".into()),
        }),
        Hearing_Data::Heard(Hearing_Data_Heard_Data {
            words_vector: vec![Words {
                event_id: EventId("$reply".into()),
                user_id: UserId(LIVING.into()),
                place: Place::ThreadRoot(ThreadRoot("$shown0".into())),
                text: Text("The chart is clear.".into()),
                writing: Writing::Written,
                incoming_picture_option: None,
            }],
            timeline: communication_nexus::emission::Timeline::Whole,
            batch: Batch("b2".into()),
        }),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].faculty, faculty("Communication"));
    assert_eq!(delivered[0].subject, Subject("The reset rule".into()));
    assert_eq!(delivered[0].text, Text("The chart is clear.".into()));
}

#[test]
fn an_undrawn_chart_refuses_the_whole_communicate_before_anything_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let failure = unreached();
    nexus
        .translator
        .draws
        .lock()
        .unwrap()
        .push_back(Drawing_Data::Failure(failure.clone()));
    assert_eq!(
        nexus.communicate(&charted("The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Undrawn(failure)))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Draw"]
    );
}

#[test]
fn a_second_chart_undrawn_refuses_without_a_post_or_a_show() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let failure = unreached();
    nexus.translator.draws.lock().unwrap().extend([
        Drawing_Data::Picture(Picture {
            content_uri: ContentUri("mxc://example.org/first".into()),
            width: Width(1),
            height: Height(1),
            size: Size(1),
        }),
        Drawing_Data::Failure(failure.clone()),
    ]);
    let communication = Communication {
        faculty: faculty("Communication"),
        subject: Subject("Two charts".into()),
        text: Text(
            "```mermaid\ngraph TD\n  A-->B\n```\n\n```mermaid\ngraph TD\n  C-->D\n```\n".into(),
        ),
    };
    assert_eq!(
        nexus.communicate(&communication),
        Err(Output::CommunicateRefused(Refusal::Undrawn(failure)))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Draw", "Draw"]
    );
}

#[test]
fn a_text_without_a_chart_emits_no_draw_and_no_show() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let communication = Communication {
        faculty: faculty("Communication"),
        subject: Subject("The reset rule".into()),
        text: Text("Plain words.\n\n```rust\nfn main() {}\n```\n".into()),
    };
    nexus.communicate(&communication).expect("posted");
    let sent = nexus.translator.sent();
    assert_eq!(kinds(&sent), ["SignIn", "OpenRoom", "Survey", "Post"]);
    let Emission::Post(post) = &sent[3] else {
        panic!("a post");
    };
    assert_eq!(post.text, communication.text);
}

#[test]
fn a_failed_show_still_answers_with_the_posts_event_id() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .shows
        .lock()
        .unwrap()
        .push_back(Showing_Data::Failure(unreached()));
    assert_eq!(
        nexus.communicate(&charted("The reset rule")),
        Ok(EventId("$post0".into()))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        [
            "SignIn", "OpenRoom", "Draw", "Survey", "Post", "Survey", "Show"
        ]
    );
    assert!(
        nexus
            .store
            .root(&EventId("$post0".into()))
            .expect("readable")
            .is_some()
    );
}

fn overheard_by(outsider: &str) -> Audience {
    Audience {
        user_id_vector: vec![
            UserId(MACHINE.into()),
            UserId(LIVING.into()),
            UserId(outsider.into()),
        ],
        access: Access::Closed,
    }
}

#[test]
fn a_room_holding_another_account_is_overheard_and_nothing_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .surveys
        .lock()
        .unwrap()
        .push_back(Surveying_Data::Audience(overheard_by(
            "@outsider:example.org",
        )));
    assert_eq!(
        nexus.communicate(&charted("The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Overheard(vec![
            Overhearer::UserId(UserId("@outsider:example.org".into()))
        ])))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Draw", "Survey"]
    );
}

#[test]
fn a_room_open_to_anyone_is_overheard_and_nothing_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .surveys
        .lock()
        .unwrap()
        .push_back(Surveying_Data::Audience(Audience {
            access: Access::Open,
            ..private()
        }));
    assert_eq!(
        nexus.communicate(&communication("Communication", "The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Overheard(vec![
            Overhearer::Anyone
        ])))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Survey"]
    );
}

#[test]
fn a_room_whose_members_cannot_be_read_is_unsurveyed_and_nothing_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .surveys
        .lock()
        .unwrap()
        .push_back(Surveying_Data::Failure(unreached()));
    assert_eq!(
        nexus.communicate(&communication("Communication", "The reset rule")),
        Err(Output::CommunicateRefused(Refusal::Unsurveyed(unreached())))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        ["SignIn", "OpenRoom", "Survey"]
    );
}

#[test]
fn an_account_entering_after_the_text_stops_the_pictures() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus.translator.surveys.lock().unwrap().extend([
        Surveying_Data::Audience(private()),
        Surveying_Data::Audience(overheard_by("@outsider:example.org")),
    ]);
    let communication = Communication {
        faculty: faculty("Communication"),
        subject: Subject("Two charts".into()),
        text: Text(
            "One.\n\n```mermaid\ngraph TD\n  A-->B\n```\n\nTwo.\n\n```mermaid\ngraph TD\n  C-->D\n```\n"
                .into(),
        ),
    };
    assert_eq!(
        nexus.communicate(&communication),
        Ok(EventId("$post0".into()))
    );
    assert_eq!(
        kinds(&nexus.translator.sent()),
        [
            "SignIn", "OpenRoom", "Draw", "Draw", "Survey", "Post", "Survey"
        ]
    );
}

#[test]
fn the_survey_is_of_the_kept_room_with_the_session() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate(&communication("Communication", "The reset rule"))
        .expect("posted");
    let surveys: Vec<_> = nexus
        .translator
        .sent()
        .into_iter()
        .filter_map(|emission| match emission {
            Emission::Survey(survey) => Some(survey),
            _ => None,
        })
        .collect();
    assert_eq!(surveys.len(), 1);
    assert_eq!(surveys[0].room_id.0, ROOM);
    assert_eq!(surveys[0].session, session());
}

fn reply(room: &str) -> signal_communication_nexus::ThreadCommunication {
    use signal_communication_nexus::{
        MatrixThread, ReplyTo, ThreadCommunication, ThreadRoom, ThreadRoot,
    };
    ThreadCommunication {
        matrix_thread: MatrixThread {
            thread_room: ThreadRoom(room.into()),
            thread_root: ThreadRoot("$living-root".into()),
            reply_to: ReplyTo("$his-question".into()),
        },
        communication: charted("His question"),
    }
}

#[test]
fn a_thread_reply_and_its_picture_stay_in_his_thread_after_the_audience_check() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .store
        .keep_chat(communication_nexus::Chat {
            room_id: communication_nexus::emission::RoomId(ROOM.into()),
            batch_option: None,
        })
        .expect("existing chat");
    let reply = reply(ROOM);
    nexus
        .communicate_in_thread(&reply)
        .expect("answered in place");
    let emissions = nexus.translator.sent();
    assert_eq!(
        kinds(&emissions),
        ["SignIn", "Draw", "Survey", "Post", "Survey", "Show"]
    );
    let Emission::Post(post) = &emissions[3] else {
        unreachable!()
    };
    let Emission::Show(show) = &emissions[5] else {
        unreachable!()
    };
    assert_eq!(
        post.post_relation,
        PostRelation::Thread(Thread_Data::targeted(
            &reply.matrix_thread,
            ThreadPurpose::Continuation
        ))
    );
    assert_eq!(
        show.matrix_thread_option.as_ref(),
        Some(&reply.matrix_thread)
    );
    let root = nexus
        .store
        .root(&EventId("$living-root".into()))
        .expect("readable")
        .expect("his root kept");
    assert_eq!(root.faculty, reply.communication.faculty);
    assert_eq!(root.subject, reply.communication.subject);
}

#[test]
fn a_reply_never_opens_or_posts_to_a_different_room() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let reply = reply("!former:example.org");
    assert_eq!(
        nexus.communicate_in_thread(&reply),
        Err(Output::CommunicateRefused(Refusal::ThreadRoomChanged))
    );
    nexus
        .store
        .keep_chat(communication_nexus::Chat {
            room_id: communication_nexus::emission::RoomId(ROOM.into()),
            batch_option: None,
        })
        .expect("current chat");
    assert_eq!(
        nexus.communicate_in_thread(&reply),
        Err(Output::CommunicateRefused(Refusal::ThreadRoomChanged))
    );
    assert_eq!(kinds(&nexus.translator.sent()), ["SignIn"]);
}
