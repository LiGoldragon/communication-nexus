//! A thing communicated, carried through a fake translator.

mod fake;

use communication_nexus::emission::{
    Access, Audience, Batch, Caption, Content, ContentUri, Drawing_Data, Emission, Hearing_Data,
    Hearing_Data_Heard_Data, Height, Picture, Place, PostRelation, Posting_Data, RoomId,
    Shown_Data, Size, Surveying_Data, Thread_Data, ThreadPurpose, Timeline, Width, Words, Writing,
    Written_Data,
};
use communication_nexus::{Chat, Heard, Hearing as _, Remembering as _, Root};
use fake::{LIVING, MACHINE, ROOM, Scratch, configure, faculty, nexus, private, session};
use meta_signal_communication_nexus::{Answering as _, Choosing, Device, Living, Set};
use nexus::Unobserved;
use signal_communication_nexus::{
    Answering as _, CallFailure, Communication, DrawingFailure, ErrorCode, EventId, HttpStatus,
    MatrixFailure, MatrixThread, MessageReference, Output, Overhearer, PostFailure,
    ReferencedReply, Refusal, Refused_Data, ReplyTo, Subject, Text, ThreadPost, ThreadRoom,
    ThreadRoot, ThreadStart, Unfinished_Data, UserId,
};
use translator_contract::Stopped;

const CHART: &str = "graph TD\n  A[Question] --> B[Answer]\n";
const TWO_CHARTS: &str =
    "One.\n\n```mermaid\ngraph TD\n  A-->B\n```\n\nTwo.\n\n```mermaid\ngraph TD\n  C-->D\n```\n";

fn worded(domain: &str, subject: &str, text: &str) -> Communication {
    Communication {
        faculty: faculty(domain),
        subject: Subject(subject.into()),
        text: Text(text.into()),
    }
}

fn communication(domain: &str, subject: &str) -> Communication {
    worded(
        domain,
        subject,
        "Reset.2 is published; it holds one question for you.",
    )
}

fn charted(subject: &str) -> Communication {
    worded(
        "Communication",
        subject,
        &format!("The first paragraph.\n\n```mermaid\n{CHART}```\n\nThe second paragraph.\n"),
    )
}

fn answered(status: i64) -> MatrixFailure {
    MatrixFailure::Refused(Refused_Data {
        http_status: HttpStatus(status),
        error_code: ErrorCode("M_UNKNOWN".into()),
    })
}

fn reference(text: &str) -> MessageReference {
    MessageReference(text.into())
}

fn refused<Answer>(refusal: Refusal) -> Result<Answer, Output> {
    Err(Output::CommunicateRefused(refusal))
}

fn unfinished<Answer>(first: Option<&str>, post_failure: PostFailure) -> Result<Answer, Output> {
    refused(Refusal::Unfinished(Unfinished_Data {
        message_reference_option: first.map(reference),
        post_failure,
    }))
}

fn root(nexus: &communication_nexus::Nexus<fake::Fake>, event: &str) -> Option<Root> {
    nexus.store.root(&EventId(event.into())).expect("readable")
}

fn keep_room(nexus: &communication_nexus::Nexus<fake::Fake>) {
    nexus
        .store
        .keep_chat(Chat {
            room_id: RoomId(ROOM.into()),
            batch_option: None,
        })
        .expect("a room kept");
}

#[test]
fn before_configuration_it_is_unconfigured() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    assert_eq!(
        nexus.communicate_referenced(&communication("Communication", "The reset rule")),
        refused(Refusal::Unconfigured)
    );
    assert!(nexus.translator.sent().is_empty());
}

#[test]
fn a_faculty_not_listed_is_unchosen() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Listed(vec![faculty("Communication")]));
    assert_eq!(
        nexus.communicate_referenced(&communication("Elsewhere", "The reset rule")),
        refused(Refusal::Unchosen(faculty("Elsewhere")))
    );
    assert!(nexus.translator.sent().is_empty());
    assert!(
        nexus
            .communicate_referenced(&communication("Communication", "The reset rule"))
            .is_ok()
    );
}

#[test]
fn it_signs_in_once_opens_the_room_once_and_keeps_each_root() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    assert_eq!(
        nexus.communicate_referenced(&communication("Communication", "The reset rule")),
        Ok(reference("post"))
    );
    assert_eq!(
        nexus.communicate_referenced(&communication("Belief", "The book")),
        Ok(reference("post1"))
    );
    assert_eq!(
        nexus.translator.kinds(),
        [
            "SignIn", "OpenRoom", "Survey", "Written", "Survey", "Written"
        ]
    );
    assert_eq!(
        root(&nexus, "$post0"),
        Some(Root {
            event_id: EventId("$post0".into()),
            faculty: faculty("Communication"),
            subject: Subject("The reset rule".into()),
        })
    );
    assert_eq!(
        root(&nexus, "$post1").map(|root| root.faculty),
        Some(faculty("Belief"))
    );
}

#[test]
fn a_refused_token_is_forgotten_and_the_next_signs_in_again() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .postings
        .lock()
        .unwrap()
        .push_back(Ok(Posting_Data::Failure(answered(401))));
    assert_eq!(
        nexus.communicate_referenced(&communication("Communication", "One")),
        unfinished(None, PostFailure::Unposted(answered(401)))
    );
    assert_eq!(*nexus.session.lock().unwrap(), None);
    nexus
        .communicate_referenced(&communication("Communication", "Two"))
        .expect("posted");
    assert_eq!(
        nexus.translator.kinds(),
        [
            "SignIn", "OpenRoom", "Survey", "Written", "SignIn", "Survey", "Written"
        ]
    );
    assert_eq!(*nexus.session.lock().unwrap(), Some(session()));
}

#[test]
fn a_value_set_drops_the_session_and_the_next_signs_in_with_it() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate_referenced(&communication("Communication", "One"))
        .expect("posted");
    nexus
        .configure(&Set::Device(Device("Another".into())))
        .expect("a value kept");
    nexus
        .communicate_referenced(&communication("Communication", "Two"))
        .expect("posted");
    let devices: Vec<Device> = nexus
        .translator
        .sent()
        .into_iter()
        .filter_map(|emission| match emission {
            Emission::SignIn(signing) => Some(signing.device),
            _ => None,
        })
        .collect();
    assert_eq!(
        devices,
        [
            Device("CommunicationNexus".into()),
            Device("Another".into())
        ]
    );
}

#[test]
fn only_a_client_that_never_ran_and_the_homeservers_own_refusal_say_that_a_post_is_not_up() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let unread =
        MatrixFailure::Unintelligible(signal_communication_nexus::Diagnostic("<html>".into()));
    for (posting, post_failure) in [
        (
            Ok(Posting_Data::Failure(answered(429))),
            PostFailure::Unposted(answered(429)),
        ),
        (
            Ok(Posting_Data::Failure(MatrixFailure::CallFailure(
                CallFailure::Untuned,
            ))),
            PostFailure::Unposted(MatrixFailure::CallFailure(CallFailure::Untuned)),
        ),
        (
            Ok(Posting_Data::Failure(MatrixFailure::CallFailure(
                CallFailure::Stopped(Stopped::TimedOut),
            ))),
            PostFailure::PerhapsPosted(MatrixFailure::CallFailure(CallFailure::Stopped(
                Stopped::TimedOut,
            ))),
        ),
        (
            Ok(Posting_Data::Failure(answered(502))),
            PostFailure::PerhapsPosted(answered(502)),
        ),
        (
            Ok(Posting_Data::Failure(unread.clone())),
            PostFailure::PerhapsPosted(unread),
        ),
        (
            Err(Unobserved::Unanswered),
            PostFailure::Unobserved(Unobserved::Unanswered),
        ),
    ] {
        nexus.translator.postings.lock().unwrap().push_back(posting);
        assert_eq!(
            nexus.communicate_referenced(&communication("Communication", "One")),
            unfinished(None, post_failure)
        );
    }
    assert_eq!(root(&nexus, "$post0"), None);
}

#[test]
fn a_chart_is_drawn_before_the_text_without_it_goes_up_and_the_picture_after() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    assert_eq!(
        nexus.communicate_referenced(&charted("The reset rule")),
        Ok(reference("post"))
    );
    assert_eq!(
        nexus.translator.kinds(),
        ["SignIn", "OpenRoom", "Draw", "Survey", "Written", "Shown"]
    );
    let Emission::Draw(draw) = &nexus.translator.sent()[2] else {
        panic!("a draw");
    };
    assert_eq!(draw.chart.0, CHART);
    assert_eq!(draw.session, session());
    let posts = nexus.translator.posts();
    let Content::Written(written) = &posts[0].content else {
        panic!("the text");
    };
    assert_eq!(
        written.subject_option,
        Some(Subject("The reset rule".into()))
    );
    assert!(written.text.0.contains("The first paragraph."));
    assert!(written.text.0.contains("The second paragraph."));
    assert!(!written.text.0.contains("A[Question]"));
    assert_eq!(
        posts[1].content,
        Content::Shown(Shown_Data {
            picture: Picture {
                content_uri: ContentUri("mxc://example.org/picture0".into()),
                width: Width(640),
                height: Height(480),
                size: Size(12_345),
            },
            caption: Caption("The reset rule".into()),
        })
    );
    assert_eq!(
        root(&nexus, "$post1").map(|root| (root.faculty, root.subject)),
        Some((faculty("Communication"), Subject("The reset rule".into())))
    );
}

#[test]
fn several_charts_go_up_in_order_in_the_room_and_the_first_message_calls_him() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate_referenced(&worded("Communication", "Two charts", TWO_CHARTS))
        .expect("posted");
    assert_eq!(
        nexus.translator.kinds(),
        [
            "SignIn", "OpenRoom", "Draw", "Draw", "Survey", "Written", "Shown", "Shown"
        ]
    );
    let posts = nexus.translator.posts();
    let uris: Vec<&str> = posts
        .iter()
        .filter_map(|post| match &post.content {
            Content::Shown(shown) => Some(shown.picture.content_uri.0.as_str()),
            Content::Written(_) => None,
        })
        .collect();
    assert_eq!(
        uris,
        ["mxc://example.org/picture0", "mxc://example.org/picture1"]
    );
    assert_eq!(
        posts
            .iter()
            .map(|post| post.living_option.clone())
            .collect::<Vec<_>>(),
        [Some(Living(LIVING.into())), None, None]
    );
    assert!(
        posts
            .iter()
            .all(|post| post.post_relation == PostRelation::Standalone)
    );
}

#[test]
fn a_reply_in_the_pictures_thread_reaches_the_faculty_of_the_text() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate_referenced(&charted("The reset rule"))
        .expect("posted");
    nexus
        .translator
        .listens
        .lock()
        .unwrap()
        .push_back(Hearing_Data::Heard(Hearing_Data_Heard_Data {
            words_vector: vec![Words {
                event_id: EventId("$reply".into()),
                user_id: UserId(LIVING.into()),
                writing: Writing::Written(Place::ThreadRoot(ThreadRoot("$post1".into()))),
                text: Text("The chart is clear.".into()),
                attachment_option: None,
            }],
            timeline: Timeline::Whole,
            batch: Batch("b1".into()),
            empty_checkpoint: communication_nexus::emission::EmptyCheckpoint(1),
        }));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].faculty, faculty("Communication"));
    assert_eq!(delivered[0].subject, Subject("The reset rule".into()));
    assert_eq!(delivered[0].text, Text("The chart is clear.".into()));
}

#[test]
fn an_undrawn_chart_refuses_the_whole_before_anything_is_posted() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus.translator.draws.lock().unwrap().extend([
        Drawing_Data::Picture(Picture {
            content_uri: ContentUri("mxc://example.org/first".into()),
            width: Width(1),
            height: Height(1),
            size: Size(1),
        }),
        Drawing_Data::Failure(DrawingFailure::MatrixFailure(answered(500))),
    ]);
    assert_eq!(
        nexus.communicate_referenced(&worded("Communication", "Two charts", TWO_CHARTS)),
        refused(Refusal::Undrawn(DrawingFailure::MatrixFailure(answered(
            500
        ))))
    );
    assert_eq!(
        nexus.translator.kinds(),
        ["SignIn", "OpenRoom", "Draw", "Draw"]
    );
}

#[test]
fn a_text_without_a_chart_goes_up_as_it_is() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let communication = worded(
        "Communication",
        "",
        "Plain words.\n\n```rust\nfn main() {}\n```\n",
    );
    nexus
        .communicate_referenced(&communication)
        .expect("posted");
    assert_eq!(
        nexus.translator.kinds(),
        ["SignIn", "OpenRoom", "Survey", "Written"]
    );
    assert_eq!(
        nexus.translator.posts()[0].content,
        Content::Written(Written_Data {
            subject_option: None,
            text: communication.text,
        })
    );
}

#[test]
fn the_first_that_does_not_go_up_ends_it_and_the_answer_names_what_is_up() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus.translator.postings.lock().unwrap().extend([
        Ok(Posting_Data::EventId(EventId("$post0".into()))),
        Ok(Posting_Data::Failure(answered(429))),
    ]);
    assert_eq!(
        nexus.communicate_referenced(&worded("Communication", "Two charts", TWO_CHARTS)),
        unfinished(Some("post"), PostFailure::Unposted(answered(429)))
    );
    assert_eq!(
        nexus.translator.kinds(),
        [
            "SignIn", "OpenRoom", "Draw", "Draw", "Survey", "Written", "Shown"
        ]
    );
    assert!(root(&nexus, "$post0").is_some());
}

#[test]
fn nothing_to_post_is_refused_and_a_chart_alone_is_no_empty_message() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    assert_eq!(
        nexus.communicate_referenced(&worded("Communication", " ", "\n")),
        refused(Refusal::Empty)
    );
    assert!(nexus.translator.posts().is_empty());
    let thread = nexus
        .start_thread(&ThreadStart {
            faculty: faculty("Communication"),
            subject: Subject("The reset rule".into()),
        })
        .expect("started");
    nexus
        .post_in_thread(&ThreadPost {
            faculty: faculty("Communication"),
            message_reference: thread,
            text: Text(format!("```mermaid\n{CHART}```\n")),
        })
        .expect("posted");
    let posts = nexus.translator.posts();
    assert_eq!(posts.len(), 2);
    assert!(matches!(posts[1].content, Content::Shown(_)));
}

fn audience(accounts: &[&str], access: Access) -> Surveying_Data {
    Surveying_Data::Audience(Audience {
        user_id_vector: accounts
            .iter()
            .map(|account| UserId((*account).into()))
            .collect(),
        access,
    })
}

#[test]
fn a_room_that_is_not_theirs_alone_takes_nothing() {
    let outsider = "@outsider:example.org";
    for (survey, refusal) in [
        (
            audience(&[MACHINE, LIVING, outsider], Access::Closed),
            Refusal::Overheard(vec![Overhearer::UserId(UserId(outsider.into()))]),
        ),
        (
            audience(&[MACHINE, LIVING], Access::Open),
            Refusal::Overheard(vec![Overhearer::Anyone]),
        ),
        (audience(&[MACHINE], Access::Closed), Refusal::LivingAbsent),
        (
            Surveying_Data::Failure(answered(500)),
            Refusal::Unsurveyed(answered(500)),
        ),
    ] {
        let scratch = Scratch::new();
        let nexus = nexus(&scratch);
        configure(&nexus, Choosing::Everyone);
        nexus.translator.surveys.lock().unwrap().push_back(survey);
        assert_eq!(
            nexus.communicate_referenced(&communication("Communication", "The reset rule")),
            refused(refusal)
        );
        assert_eq!(nexus.translator.kinds(), ["SignIn", "OpenRoom", "Survey"]);
    }
}

#[test]
fn the_survey_is_of_the_kept_room_with_the_session() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .translator
        .surveys
        .lock()
        .unwrap()
        .push_back(Surveying_Data::Audience(private()));
    nexus
        .communicate_referenced(&communication("Communication", "The reset rule"))
        .expect("posted");
    let Emission::Survey(survey) = &nexus.translator.sent()[2] else {
        panic!("a survey");
    };
    assert_eq!(survey.room_id.0, ROOM);
    assert_eq!(survey.session, session());
}

/// His question, in a thread of his own, and the reference it is known by.
fn asked(
    nexus: &communication_nexus::Nexus<fake::Fake>,
    room: &str,
) -> (MatrixThread, ReferencedReply) {
    let question = MatrixThread {
        thread_room: ThreadRoom(room.into()),
        thread_root: ThreadRoot("$living-root".into()),
        reply_to: ReplyTo("$his-question".into()),
    };
    let reply = ReferencedReply {
        message_reference: nexus
            .store
            .issue_reference(question.clone())
            .expect("a reference issued"),
        communication: charted("His question"),
    };
    (question, reply)
}

#[test]
fn a_reply_and_its_picture_stay_in_his_thread() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    keep_room(&nexus);
    let (question, reply) = asked(&nexus, ROOM);
    nexus.reply(&reply).expect("answered in place");
    assert_eq!(
        nexus.translator.kinds(),
        ["SignIn", "Draw", "Survey", "Written", "Shown"]
    );
    let after = |reply_to: &str| {
        PostRelation::Thread(Thread_Data {
            thread_root: question.thread_root.clone(),
            reply_to: ReplyTo(reply_to.into()),
            thread_purpose: ThreadPurpose::Continuation,
        })
    };
    let relations: Vec<PostRelation> = nexus
        .translator
        .posts()
        .into_iter()
        .map(|post| post.post_relation)
        .collect();
    assert_eq!(relations, [after("$his-question"), after("$post0")]);
    assert_eq!(root(&nexus, "$living-root"), None);
}

#[test]
fn a_reply_never_opens_or_posts_to_a_different_room() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    configure(&nexus, Choosing::Everyone);
    let (_, reply) = asked(&nexus, "!former:example.org");
    assert_eq!(nexus.reply(&reply), refused(Refusal::ThreadRoomChanged));
    keep_room(&nexus);
    assert_eq!(nexus.reply(&reply), refused(Refusal::ThreadRoomChanged));
    assert_eq!(nexus.translator.kinds(), ["SignIn"]);
}
