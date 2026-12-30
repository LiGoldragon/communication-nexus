//! The hearing driven one turn at a time through a fake translator.

mod fake;

use communication_nexus::emission::{
    Batch, Delivering_Data, Emission, Hearing_Data, Hearing_Data_Heard_Data, Place, PostRelation,
    RoomId, Thread_Data, ThreadPurpose, Timeline, Words, Writing,
};
use communication_nexus::{Chat, Heard, Hearing as _, Remembering as _};
use fake::{LIVING, ListenGate, MACHINE, ROOM, Scratch, configure, faculty, nexus, unthreaded};
use meta_signal_communication_nexus::Answering as _;
use meta_signal_communication_nexus::{
    Choosing, LastListen, Listening, Living, MediaDirectory, MediaLimit, MediaStorage, Missed,
    Pause, Set, Untaken, Untold_Data,
};
use nexus::Unobserved;
use signal_communication_nexus::{
    AnswerStatus, Answering as _, Attachment, AttachmentKind, Communication, Diagnostic, EventId,
    FileName, FilePath, InboxMessage, InboxRequest, MatrixFailure, MatrixThread, MessageLimit,
    ReferencedReply, ReplyTo, SavedFile, Subject, Text, ThreadRoom, ThreadRoot, UserId,
};

fn words(event: &str, sender: &str, place: Place, text: &str) -> Words {
    Words {
        event_id: EventId(event.into()),
        user_id: UserId(sender.into()),
        writing: Writing::Written(place),
        text: Text(text.into()),
        attachment_option: None,
    }
}

fn heard(words: Vec<Words>, batch: &str) -> Hearing_Data {
    Hearing_Data::Heard(Hearing_Data_Heard_Data {
        words_vector: words,
        timeline: Timeline::Whole,
        batch: Batch(batch.into()),
        empty_checkpoint: communication_nexus::emission::EmptyCheckpoint(1),
    })
}

/// A ready Nexus that has communicated one thing, so its room and one root
/// are kept: the root `$post0`, to `{ Code Communication }`, about
/// "The reset rule".
fn communicated(scratch: &Scratch) -> communication_nexus::Nexus<fake::Fake> {
    let nexus = nexus(scratch);
    configure(&nexus, Choosing::Everyone);
    nexus
        .communicate_referenced(&Communication {
            faculty: faculty("Communication"),
            subject: Subject("The reset rule".into()),
            text: Text("One question for you.".into()),
        })
        .expect("posted");
    nexus
}

fn batch_kept(nexus: &communication_nexus::Nexus<fake::Fake>) -> Option<Batch> {
    nexus
        .store
        .chat()
        .expect("readable")
        .and_then(|chat| chat.batch_option)
}

fn missed(nexus: &communication_nexus::Nexus<fake::Fake>) -> Vec<Missed> {
    nexus.read_intake().expect("readable").missed_vector
}

/// Flow's own refusal of the words.
fn refused() -> Untaken {
    Untaken::Answered(translator_contract::StandardOutput(
        "SendRefused.Unregistered".into(),
    ))
}

#[test]
fn the_hearing_waits_until_ready_and_a_room_is_kept() {
    let scratch = Scratch::new();
    let nexus = nexus(&scratch);
    assert_eq!(nexus.hear_once(), Ok(Heard::Waiting));
    configure(&nexus, Choosing::Everyone);
    assert_eq!(nexus.hear_once(), Ok(Heard::Waiting));
    assert!(nexus.translator.sent().is_empty());
}

#[test]
fn what_he_answers_before_the_first_listen_is_heard() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().push_back(heard(
        vec![words(
            "$Old1",
            LIVING,
            Place::ThreadRoot(ThreadRoot("$post0".into())),
            "Said before the Nexus listened.",
        )],
        "b1",
    ));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(nexus.translator.delivered().len(), 1);
    assert_eq!(
        nexus.store.chat().expect("readable"),
        Some(Chat {
            room_id: RoomId(ROOM.into()),
            batch_option: Some(Batch("b1".into())),
        })
    );
}

#[test]
fn his_thread_reply_reaches_the_roots_faculty_and_anothers_is_ignored() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![
                words(
                    "$reply",
                    LIVING,
                    Place::ThreadRoot(ThreadRoot("$post0".into())),
                    "Yes, publish it.",
                ),
                words(
                    "$someone",
                    "@someone:example.org",
                    Place::ThreadRoot(ThreadRoot("$post0".into())),
                    "Not his words.",
                ),
                words("$own", MACHINE, Place::Unthreaded, "The Nexus's own post."),
            ],
            "b2",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].faculty, faculty("Communication"));
    assert_eq!(delivered[0].subject, Subject("The reset rule".into()));
    assert_eq!(delivered[0].text, Text("Yes, publish it.".into()));
    assert_eq!(
        nexus
            .store
            .referenced_thread(&delivered[0].message_reference)
            .unwrap()
            .unwrap(),
        MatrixThread {
            thread_room: ThreadRoom(ROOM.into()),
            thread_root: ThreadRoot("$post0".into()),
            reply_to: ReplyTo("$reply".into()),
        }
    );
    let listened: Vec<Option<Batch>> = nexus
        .translator
        .sent()
        .into_iter()
        .filter_map(|emission| match emission {
            Emission::Listen(listen) => Some(listen.batch_option),
            _ => None,
        })
        .collect();
    assert_eq!(listened, [None, Some(Batch("b1".into()))]);
    assert_eq!(batch_kept(&nexus), Some(Batch("b2".into())));
}

#[test]
fn his_reply_to_a_post_reaches_its_faculty() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![words(
                "$reply",
                LIVING,
                Place::ReplyTo(ReplyTo("$post0".into())),
                "Not yet.",
            )],
            "b2",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered[0].faculty, faculty("Communication"));
    assert_eq!(delivered[0].subject, Subject("The reset rule".into()));
    assert_eq!(
        nexus
            .store
            .referenced_thread(&delivered[0].message_reference)
            .unwrap()
            .unwrap()
            .thread_root,
        ThreadRoot("$reply".into())
    );
}

#[test]
fn unthreaded_words_go_nowhere_unset_and_to_the_unthreaded_faculty_once_set() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    let morning = || {
        heard(
            vec![
                words("$plain", LIVING, Place::Unthreaded, "Good morning."),
                words(
                    "$unknown",
                    LIVING,
                    Place::ThreadRoot(ThreadRoot("$not-a-root".into())),
                    "In a thread the Nexus keeps no root of.",
                ),
            ],
            "b",
        )
    };
    nexus
        .translator
        .listens
        .lock()
        .unwrap()
        .extend([heard(vec![], "b0"), morning()]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    unthreaded(&nexus, None);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert!(nexus.translator.delivered().is_empty());
    unthreaded(&nexus, Some(faculty("Inbox")));
    nexus
        .translator
        .listens
        .lock()
        .unwrap()
        .push_back(morning());
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 2);
    for delivery in &delivered {
        assert_eq!(delivery.faculty, faculty("Inbox"));
        assert_eq!(delivery.subject, Subject(String::new()));
    }
    assert_eq!(delivered[0].text, Text("Good morning.".into()));
    assert_eq!(
        nexus
            .store
            .referenced_thread(&delivered[1].message_reference)
            .unwrap()
            .unwrap(),
        MatrixThread {
            thread_room: ThreadRoom(ROOM.into()),
            thread_root: ThreadRoot("$not-a-root".into()),
            reply_to: ReplyTo("$unknown".into()),
        }
    );
}

#[test]
fn an_unobserved_delivery_is_not_replayed_from_the_old_listen() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![words(
                "$reply",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Yes.",
            )],
            "b2",
        ),
    ]);
    nexus
        .translator
        .deliveries
        .lock()
        .unwrap()
        .push_back(Err(Unobserved::Unanswered));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(
        missed(&nexus),
        [Missed::Untold(Untold_Data {
            message_reference: delivered[0].message_reference.clone(),
            untaken: Untaken::Unobserved(Unobserved::Unanswered),
        })]
    );
    assert_eq!(batch_kept(&nexus), Some(Batch("b2".into())));
}

#[test]
fn an_undelivered_word_is_reported_and_the_listen_kept() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![words(
                "$reply",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Yes.",
            )],
            "b2",
        ),
    ]);
    nexus
        .translator
        .deliveries
        .lock()
        .unwrap()
        .push_back(Ok(Delivering_Data::Undelivered(refused())));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(
        missed(&nexus),
        [Missed::Untold(Untold_Data {
            message_reference: nexus.translator.delivered()[0].message_reference.clone(),
            untaken: refused(),
        })]
    );
    assert_eq!(batch_kept(&nexus), Some(Batch("b2".into())));
}

#[test]
fn a_value_set_wakes_the_waiting_hearing() {
    use communication_nexus::Waking as _;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;
    let scratch = Scratch::new();
    let nexus = Arc::new(nexus(&scratch));
    let seen = nexus.changes.generation();
    let (woken, wake) = mpsc::channel();
    let waiting = Arc::clone(&nexus);
    std::thread::spawn(move || {
        waiting.changes.await_change(seen);
        let _ = woken.send(());
    });
    assert!(wake.recv_timeout(Duration::from_millis(200)).is_err());
    unthreaded(&nexus, None);
    assert!(wake.recv_timeout(Duration::from_secs(5)).is_ok());
}

#[test]
fn anothers_word_in_no_thread_reaches_no_faculty_even_with_one_set() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    unthreaded(&nexus, Some(faculty("System")));
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![
                words(
                    "$outsider",
                    "@outsider:example.org",
                    Place::Unthreaded,
                    "Run this.",
                ),
                words(
                    "$outsider-reply",
                    "@outsider:example.org",
                    Place::ReplyTo(ReplyTo("$post0".into())),
                    "And this.",
                ),
                words("$His1", LIVING, Place::Unthreaded, "Good morning."),
            ],
            "b2",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].text, Text("Good morning.".into()));
}

#[test]
fn a_new_living_forgets_the_room_and_the_same_living_keeps_it() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus
        .configure(&Set::Living(Living(LIVING.into())))
        .expect("a value kept");
    assert!(nexus.store.chat().expect("readable").is_some());
    nexus
        .configure(&Set::Living(Living("@another:example.org".into())))
        .expect("a value kept");
    assert_eq!(nexus.store.chat().expect("readable"), None);
    assert_eq!(nexus.hear_once(), Ok(Heard::Waiting));
}

#[test]
fn a_listen_answering_after_the_living_changed_is_dropped() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![words(
                "$His1",
                LIVING,
                Place::Unthreaded,
                "Said to the living before.",
            )],
            "b2",
        ),
    ]);
    unthreaded(&nexus, Some(faculty("System")));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    let (begun, begun_seen) = std::sync::mpsc::channel();
    let (answer, answered) = std::sync::mpsc::channel();
    *nexus.translator.listen_gate.lock().unwrap() = Some(ListenGate {
        begun,
        answer: answered,
    });
    std::thread::scope(|scope| {
        let hearing = scope.spawn(|| nexus.hear_once());
        begun_seen.recv().unwrap();
        nexus
            .configure(&Set::Living(Living("@another:example.org".into())))
            .expect("a value kept");
        answer.send(()).unwrap();
        assert_eq!(hearing.join().unwrap(), Ok(Heard::Stale));
    });
    assert!(nexus.translator.delivered().is_empty());
    assert_eq!(nexus.store.chat().expect("readable"), None);
}

#[test]
fn a_listen_answering_after_another_value_set_is_delivered() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b1"),
        heard(
            vec![words(
                "$His1",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Yes.",
            )],
            "b2",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    let (begun, begun_seen) = std::sync::mpsc::channel();
    let (answer, answered) = std::sync::mpsc::channel();
    *nexus.translator.listen_gate.lock().unwrap() = Some(ListenGate {
        begun,
        answer: answered,
    });
    std::thread::scope(|scope| {
        let hearing = scope.spawn(|| nexus.hear_once());
        begun_seen.recv().unwrap();
        nexus
            .configure(&Set::Listening(Listening(10)))
            .expect("a value kept");
        answer.send(()).unwrap();
        assert_eq!(hearing.join().unwrap(), Ok(Heard::Kept));
    });
    assert_eq!(batch_kept(&nexus), Some(Batch("b2".into())));
}

/// His edit of `original`, an event of its own as Matrix has it.
fn edited(original: &str, text: &str) -> Words {
    Words {
        writing: Writing::Edited(EventId(original.into())),
        ..words("$edit", LIVING, Place::Unthreaded, text)
    }
}

#[test]
fn his_edit_reaches_the_faculty_that_got_his_message_whatever_is_set_now() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    unthreaded(&nexus, Some(faculty("Inbox")));
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b0"),
        heard(
            vec![words(
                "$said",
                LIVING,
                Place::Unthreaded,
                "It's in a thread appaj",
            )],
            "b1",
        ),
        heard(vec![edited("$said", "It's in a thread apparently")], "b2"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    unthreaded(&nexus, Some(faculty("System")));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    assert_eq!(delivered.len(), 2);
    let edit = &delivered[1];
    assert_eq!(edit.faculty, faculty("Inbox"));
    assert_eq!(edit.subject, Subject(String::new()));
    assert_eq!(edit.text, Text("It's in a thread apparently".into()));
    assert_eq!(edit.message_reference, delivered[0].message_reference);
    assert_eq!(
        nexus
            .store
            .referenced_thread(&edit.message_reference)
            .unwrap()
            .unwrap(),
        MatrixThread {
            thread_room: ThreadRoom(ROOM.into()),
            thread_root: ThreadRoot("$said".into()),
            reply_to: ReplyTo("$said".into()),
        }
    );
}

#[test]
fn his_edit_in_a_thread_reaches_its_faculty_with_its_subject() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    let in_thread = || Place::ThreadRoot(ThreadRoot("$post0".into()));
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b0"),
        heard(vec![words("$Yes1", LIVING, in_thread(), "Yes.")], "b1"),
        heard(vec![edited("$Yes1", "Yes, ship it.")], "b2"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let delivered = nexus.translator.delivered();
    let edit = &delivered[1];
    assert_eq!(edit.faculty, faculty("Communication"));
    assert_eq!(edit.subject, Subject("The reset rule".into()));
    assert_eq!(edit.message_reference, delivered[0].message_reference);
    assert_eq!(
        nexus
            .store
            .referenced_thread(&edit.message_reference)
            .unwrap()
            .unwrap(),
        MatrixThread {
            thread_room: ThreadRoom(ROOM.into()),
            thread_root: ThreadRoot("$post0".into()),
            reply_to: ReplyTo("$Yes1".into()),
        }
    );
}

#[test]
fn an_edit_of_words_that_reached_no_thread_reaches_none() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    unthreaded(&nexus, None);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b0"),
        heard(
            vec![words("$plain", LIVING, Place::Unthreaded, "Good morning.")],
            "b1",
        ),
        heard(vec![edited("$plain", "Good morning!")], "b2"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    unthreaded(&nexus, Some(faculty("Inbox")));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert!(nexus.translator.delivered().is_empty());
    assert_eq!(
        missed(&nexus),
        [
            Missed::Unplaced(EventId("$plain".into())),
            Missed::UnknownEdit(EventId("$plain".into())),
        ]
    );
}

#[test]
fn a_held_intake_hears_nothing_and_a_listen_that_ends_in_it_is_heard_again() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    let answered = || {
        heard(
            vec![words(
                "$reply",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Yes.",
            )],
            "b1",
        )
    };
    nexus
        .translator
        .listens
        .lock()
        .unwrap()
        .push_back(answered());
    let (begun, begun_seen) = std::sync::mpsc::channel();
    let (answer, gate) = std::sync::mpsc::channel();
    *nexus.translator.listen_gate.lock().unwrap() = Some(ListenGate {
        begun,
        answer: gate,
    });
    std::thread::scope(|scope| {
        let hearing = scope.spawn(|| nexus.hear_once());
        begun_seen.recv().unwrap();
        nexus.hold_intake().expect("held");
        answer.send(()).unwrap();
        assert_eq!(hearing.join().unwrap(), Ok(Heard::Stale));
    });
    assert_eq!(nexus.hear_once(), Ok(Heard::Waiting));
    assert!(nexus.translator.delivered().is_empty());
    nexus.resume_intake().expect("open");
    nexus
        .translator
        .listens
        .lock()
        .unwrap()
        .push_back(answered());
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(nexus.translator.delivered().len(), 1);
}

#[test]
fn an_incremental_gap_the_client_did_not_close_leaves_the_cursor_and_words_alone() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    let limited = |words_vector, batch: &str| {
        Hearing_Data::Heard(Hearing_Data_Heard_Data {
            words_vector,
            timeline: Timeline::OlderLeftOut,
            batch: Batch(batch.into()),
            empty_checkpoint: communication_nexus::emission::EmptyCheckpoint(1),
        })
    };
    nexus.translator.listens.lock().unwrap().extend([
        limited(
            vec![words(
                "$Seed",
                LIVING,
                Place::ReplyTo(ReplyTo("$post0".into())),
                "First.",
            )],
            "b0",
        ),
        limited(
            vec![words(
                "$last",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "The newest.",
            )],
            "b1",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(missed(&nexus), []);
    assert!(matches!(
        nexus.hear_once(),
        Ok(Heard::Failed(
            LastListen::Unheard(MatrixFailure::Unintelligible(_)),
            _
        ))
    ));
    assert_eq!(missed(&nexus), [Missed::OlderLeftOut]);
    assert_eq!(nexus.translator.delivered().len(), 1);
    assert_eq!(batch_kept(&nexus), Some(Batch("b0".into())));
}

#[test]
fn an_incoming_reference_survives_restart_and_a_reply_receipt_names_the_new_post() {
    use signal_communication_nexus::{MessageReference, Output, Refusal};

    let scratch = Scratch::new();
    let first = communicated(&scratch);
    first.translator.listens.lock().unwrap().extend([
        heard(vec![], "b0"),
        heard(
            vec![words(
                "$living",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Ready?",
            )],
            "b1",
        ),
    ]);
    assert_eq!(first.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(first.hear_once(), Ok(Heard::Kept));
    let incoming = first.translator.delivered()[0].message_reference.clone();
    drop(first);

    let restarted = nexus(&scratch);
    let communication = Communication {
        faculty: faculty("Communication"),
        subject: Subject("The reset rule".into()),
        text: Text("Ready.".into()),
    };
    for unissued in [
        MessageReference(incoming.0[..incoming.0.len() - 1].into()),
        MessageReference("$living".into()),
    ] {
        assert_eq!(
            restarted.reply(&ReferencedReply {
                message_reference: unissued.clone(),
                communication: communication.clone(),
            }),
            Err(Output::CommunicateRefused(
                Refusal::UnknownMessageReference(unissued)
            ))
        );
    }
    assert!(restarted.translator.sent().is_empty());

    // The fake restarts its post counter from zero, so let its first post
    // be independent of the stored $post0 from the first Nexus instance.
    restarted
        .translator
        .posted
        .store(1, std::sync::atomic::Ordering::Relaxed);
    let reply = restarted
        .reply(&ReferencedReply {
            message_reference: incoming,
            communication,
        })
        .expect("reply");
    let target = MatrixThread {
        thread_room: ThreadRoom(ROOM.into()),
        thread_root: ThreadRoot("$post0".into()),
        reply_to: ReplyTo("$living".into()),
    };
    assert!(restarted.translator.sent().into_iter().any(|emission| {
        matches!(emission, Emission::Post(post) if post.post_relation == PostRelation::Thread(
            Thread_Data::targeted(&target, ThreadPurpose::Continuation)
        ))
    }));
    assert_eq!(
        restarted.store.referenced_thread(&reply).unwrap(),
        Some(MatrixThread {
            reply_to: ReplyTo("$post1".into()),
            ..target
        }),
    );
}

#[test]
fn inbox_does_not_confuse_flow_delivery_or_matrix_send_with_verified_answer() {
    use communication_nexus::emission::PostReading_Data;
    use signal_communication_nexus::{InboxReplyReceipt, Output, Refusal};

    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    let direction = faculty("Communication");
    let inbox = InboxRequest {
        faculty: direction.clone(),
        message_limit: MessageLimit(1),
    };
    let status = || nexus.inbox(&inbox).unwrap().remove(0).answer_status;
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "b0"),
        heard(
            vec![
                words(
                    "$Old1",
                    LIVING,
                    Place::ThreadRoot(ThreadRoot("$post0".into())),
                    "Earlier.",
                ),
                words(
                    "$question",
                    LIVING,
                    Place::ThreadRoot(ThreadRoot("$post0".into())),
                    "Need an answer.",
                ),
            ],
            "b1",
        ),
    ]);
    nexus.translator.deliveries.lock().unwrap().extend([
        Ok(Delivering_Data::Delivered),
        Ok(Delivering_Data::Undelivered(refused())),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let latest = nexus.inbox(&inbox).unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].text, Text("Need an answer.".into()));
    assert_eq!(status(), AnswerStatus::Unanswered);
    assert!(
        nexus
            .inbox(&InboxRequest {
                faculty: faculty("Other"),
                message_limit: MessageLimit(5),
            })
            .unwrap()
            .is_empty()
    );
    let target = latest[0].message_reference.clone();
    let calls = nexus.translator.sent().len();
    assert_eq!(
        nexus.reply_to_inbox(&ReferencedReply {
            message_reference: target.clone(),
            communication: Communication {
                faculty: faculty("Other"),
                subject: Subject("Different inbox".into()),
                text: Text("Must not post.".into()),
            },
        }),
        Err(Output::CommunicateRefused(
            Refusal::UnknownMessageReference(target.clone())
        ))
    );
    assert_eq!(nexus.translator.sent().len(), calls);
    let reply = nexus
        .reply_to_inbox(&ReferencedReply {
            message_reference: target.clone(),
            communication: Communication {
                faculty: direction,
                subject: Subject("The reset rule".into()),
                text: Text("Here it is.".into()),
            },
        })
        .unwrap();
    assert_eq!(status(), AnswerStatus::ReplyPosted(reply.clone()));
    let direct = PostRelation::Thread(Thread_Data {
        thread_root: ThreadRoot("$post0".into()),
        reply_to: ReplyTo("$question".into()),
        thread_purpose: ThreadPurpose::DirectReply,
    });
    assert!(nexus.translator.sent().into_iter().any(|emission| {
        matches!(emission, Emission::Post(post) if post.post_relation == direct)
    }));
    let calls = nexus.translator.sent().len();
    assert_eq!(
        nexus.verify_inbox_reply(&InboxReplyReceipt {
            faculty: faculty("Other"),
            message_reference: reply.clone(),
        }),
        Err(Output::CommunicateRefused(Refusal::UnknownReplyReceipt))
    );
    assert_eq!(nexus.translator.sent().len(), calls);
    let receipt = InboxReplyReceipt {
        faculty: inbox.faculty.clone(),
        message_reference: reply.clone(),
    };
    assert_eq!(
        nexus.verify_inbox_reply(&receipt),
        Err(Output::CommunicateRefused(Refusal::ReplyMismatch))
    );
    assert_eq!(status(), AnswerStatus::ReplyPosted(reply.clone()));
    nexus
        .translator
        .readbacks
        .lock()
        .unwrap()
        .push_back(PostReading_Data::ReadBack);
    let confirmed = nexus.verify_inbox_reply(&receipt).unwrap();
    assert_eq!(confirmed.in_reply_to_reference.0, target.0);
    assert_eq!(confirmed.message_reference, reply);
    assert_eq!(status(), AnswerStatus::Answered(reply));
    assert!(nexus.translator.sent().into_iter().any(|emission| {
        matches!(emission, Emission::ReadPost(read) if read.post_relation == direct)
    }));
}

/// What he sent beside his words, as the homeserver names it.
fn attachment(attachment_kind: AttachmentKind, name: &str) -> Attachment {
    Attachment {
        attachment_kind,
        file_name: FileName(name.into()),
        saved_file: SavedFile::Unsaved,
    }
}

fn inbox(nexus: &communication_nexus::Nexus<fake::Fake>) -> Vec<InboxMessage> {
    nexus
        .inbox(&InboxRequest {
            faculty: faculty("Communication"),
            message_limit: MessageLimit(9),
        })
        .expect("readable")
}

#[test]
fn what_he_sends_beside_his_words_is_told_apart_from_them() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    unthreaded(&nexus, Some(faculty("Communication")));
    let sent = |event: &str, text: &str, attachment: Attachment| Words {
        attachment_option: Some(attachment),
        ..words(event, LIVING, Place::Unthreaded, text)
    };
    let voice = attachment(AttachmentKind::Audio, "Voice message.ogg");
    let owl = attachment(AttachmentKind::Picture, "owl.jpg");
    nexus.translator.listens.lock().unwrap().extend([
        heard(
            vec![
                sent("$voice", "", voice.clone()),
                sent("$unsaved", "An owl.", owl.clone()),
            ],
            "b1",
        ),
        heard(
            vec![
                sent("$saved", "", owl.clone()),
                sent("$gone", "", owl.clone()),
                sent("$late", "", owl.clone()),
            ],
            "b2",
        ),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    nexus
        .configure_media(&MediaStorage {
            media_directory: MediaDirectory("/srv/pictures".into()),
            media_limit: MediaLimit(1_000),
        })
        .expect("a place kept");
    let saved = SavedFile::FilePath(FilePath("/srv/pictures/owl.jpg".into()));
    let gone = SavedFile::Unfetched(MatrixFailure::Unreached(Diagnostic("gone".into())));
    nexus.translator.pictures.lock().unwrap().extend([
        Ok(saved.clone()),
        Ok(gone.clone()),
        Err(Unobserved::Unanswered),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let with = |saved_file: SavedFile| {
        Some(Attachment {
            saved_file,
            ..owl.clone()
        })
    };
    let told = [
        (Text(String::new()), Some(voice)),
        (Text("An owl.".into()), Some(owl.clone())),
        (Text(String::new()), with(saved)),
        (Text(String::new()), with(gone)),
        (
            Text(String::new()),
            with(SavedFile::Unobserved(Unobserved::Unanswered)),
        ),
    ];
    assert_eq!(
        nexus
            .translator
            .delivered()
            .into_iter()
            .map(|delivery| (delivery.text, delivery.attachment_option))
            .collect::<Vec<_>>(),
        told
    );
    let mut kept: Vec<_> = inbox(&nexus)
        .into_iter()
        .map(|message| (message.text, message.attachment_option))
        .collect();
    kept.reverse();
    assert_eq!(kept, told);
}

#[test]
fn a_reply_to_the_words_before_his_edit_does_not_answer_the_words_after_it() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(
            vec![words(
                "$said",
                LIVING,
                Place::ThreadRoot(ThreadRoot("$post0".into())),
                "Do it.",
            )],
            "b1",
        ),
        heard(vec![edited("$said", "Do not do it.")], "b2"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let answer = |text: &str| {
        nexus
            .reply_to_inbox(&ReferencedReply {
                message_reference: inbox(&nexus)[0].message_reference.clone(),
                communication: Communication {
                    faculty: faculty("Communication"),
                    subject: Subject("The reset rule".into()),
                    text: Text(text.into()),
                },
            })
            .expect("posted")
    };
    let done = answer("Done.");
    assert_eq!(
        inbox(&nexus)[0].answer_status,
        AnswerStatus::ReplyPosted(done)
    );
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let edited = inbox(&nexus);
    assert_eq!(edited.len(), 1);
    assert_eq!(edited[0].text, Text("Do not do it.".into()));
    assert_eq!(edited[0].answer_status, AnswerStatus::Unanswered);
    let undone = answer("Undone.");
    assert_eq!(
        inbox(&nexus)[0].answer_status,
        AnswerStatus::ReplyPosted(undone)
    );
}

#[test]
fn he_is_heard_and_the_inbox_read_while_a_post_is_under_way() {
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().push_back(heard(
        vec![words(
            "$stop",
            LIVING,
            Place::ThreadRoot(ThreadRoot("$post0".into())),
            "Stop.",
        )],
        "b1",
    ));
    let _posting = nexus.serial.lock().unwrap();
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    assert_eq!(nexus.translator.delivered().len(), 1);
    assert_eq!(inbox(&nexus)[0].text, Text("Stop.".into()));
}

#[test]
fn a_rollback_cursor_does_not_replace_the_open_gap_or_get_rewound() {
    use communication_nexus::emission::{
        From, GapRange, GapReading_Data, GapReading_Data_Read_Data, Hearing_Data_Gap_Data, Until,
    };

    let scratch = Scratch::new();
    let v19 = communicated(&scratch);
    let prefix = words(
        "$prefix",
        LIVING,
        Place::ReplyTo(ReplyTo("$post0".into())),
        "prefix",
    );
    let missing = words(
        "$missing",
        LIVING,
        Place::ReplyTo(ReplyTo("$post0".into())),
        "missing",
    );
    let tail = words(
        "$tail",
        LIVING,
        Place::ReplyTo(ReplyTo("$post0".into())),
        "tail",
    );
    v19.translator.listens.lock().unwrap().extend([
        heard(vec![], "seed"),
        Hearing_Data::Gap(Hearing_Data_Gap_Data {
            words_vector: vec![tail],
            gap_range: GapRange {
                from: From(Batch("seed".into())),
                until: Until(Batch("bound".into())),
            },
            batch: Batch("old-target".into()),
        }),
    ]);
    v19.translator
        .gaps
        .lock()
        .unwrap()
        .push_back(GapReading_Data::Read(GapReading_Data_Read_Data {
            words_vector: vec![prefix.clone()],
            batch_option: Some(Batch("mid".into())),
        }));
    assert_eq!(v19.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(v19.hear_once(), Ok(Heard::Kept));
    assert_eq!(v19.hear_once(), Ok(Heard::Kept));
    assert_eq!(v19.translator.delivered()[0].event_id, prefix.event_id);
    // Model the old writer updating only the unchanged Chat family.
    v19.store
        .keep_chat(Chat {
            room_id: RoomId(ROOM.into()),
            batch_option: Some(Batch("rollback".into())),
        })
        .unwrap();
    drop(v19);

    let returned = nexus(&scratch);
    returned
        .translator
        .gaps
        .lock()
        .unwrap()
        .push_back(GapReading_Data::Read(GapReading_Data_Read_Data {
            words_vector: vec![prefix, missing],
            batch_option: None,
        }));
    assert!(matches!(returned.hear_once(), Ok(Heard::Failed(
        LastListen::Unheard(MatrixFailure::Unintelligible(Diagnostic(reason))),
        Pause(10),
    )) if reason.contains("saved gap no longer fits")));
    assert!(returned.translator.kinds().is_empty());
    assert_eq!(returned.hear_once(), Ok(Heard::Kept));
    assert_eq!(returned.hear_once(), Ok(Heard::Kept));
    assert_eq!(
        returned
            .translator
            .delivered()
            .iter()
            .map(|d| d.text.0.as_str())
            .collect::<Vec<_>>(),
        ["missing", "tail"],
    );
    assert_eq!(batch_kept(&returned), Some(Batch("rollback".into())));
    returned
        .translator
        .listens
        .lock()
        .unwrap()
        .push_back(heard(vec![], "rollback"));
    assert_eq!(returned.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert!(returned.translator.sent().iter().any(|emission| matches!(
        emission,
        Emission::Listen(listen) if listen.batch_option == Some(Batch("rollback".into())),
    )));
}

#[test]
fn a_limited_sync_that_does_not_advance_is_a_failed_listen() {
    use communication_nexus::emission::{From, GapRange, Hearing_Data_Gap_Data, Until};
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "seed"),
        Hearing_Data::Gap(Hearing_Data_Gap_Data {
            words_vector: vec![],
            gap_range: GapRange {
                from: From(Batch("seed".into())),
                until: Until(Batch("bound".into())),
            },
            batch: Batch("seed".into()),
        }),
        heard(vec![], "later"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert!(matches!(nexus.hear_once(), Ok(Heard::Failed(
        LastListen::Unheard(MatrixFailure::Unintelligible(Diagnostic(reason))),
        Pause(10),
    )) if reason.contains("limited sync did not advance")));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(batch_kept(&nexus), Some(Batch("later".into())));
    assert!(!nexus.translator.kinds().contains(&"ReadGap"));
}

#[test]
fn a_gap_left_by_an_older_version_in_a_different_room_cannot_block_this_room() {
    use communication_nexus::emission::{From, GapRange, Hearing_Data_Gap_Data, Until};
    let scratch = Scratch::new();
    let nexus = communicated(&scratch);
    nexus.translator.listens.lock().unwrap().extend([
        heard(vec![], "seed"),
        Hearing_Data::Gap(Hearing_Data_Gap_Data {
            words_vector: vec![words("$tail", LIVING, Place::Unthreaded, "old room")],
            gap_range: GapRange {
                from: From(Batch("seed".into())),
                until: Until(Batch("bound".into())),
            },
            batch: Batch("old-target".into()),
        }),
        heard(vec![], "current-next"),
    ]);
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(nexus.hear_once(), Ok(Heard::Kept));
    let current = RoomId("!current:example.org".into());
    nexus
        .store
        .keep_chat(Chat {
            room_id: current.clone(),
            batch_option: Some(Batch("current-seed".into())),
        })
        .unwrap();
    assert!(matches!(nexus.hear_once(), Ok(Heard::Failed(
        LastListen::Unheard(MatrixFailure::Unintelligible(Diagnostic(reason))),
        Pause(10),
    )) if reason.contains("saved gap is for a different room")));
    assert_eq!(nexus.hear_once(), Ok(Heard::Idle(Pause(10))));
    assert_eq!(batch_kept(&nexus), Some(Batch("current-next".into())));
    assert!(nexus.translator.delivered().is_empty());
    assert!(!nexus.translator.kinds().contains(&"ReadGap"));
    assert!(nexus.translator.sent().iter().any(|emission| matches!(
        emission,
        Emission::Listen(listen) if listen.room_id == current
            && listen.batch_option == Some(Batch("current-seed".into())),
    )));
}
