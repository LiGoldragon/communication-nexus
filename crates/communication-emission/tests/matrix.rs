//! A recorded sync read into words and edits, an edit placed where the
//! message it edits was, a reply's fallback taken off, and the Matrix
//! client's answer read as the wire writes it.

#![cfg(feature = "emitting")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use communication_emission::{
    AccessToken, Batch, Edit, Hearable as _, Homeserver, InSession, MatrixCalling as _, Message,
    Place, Request, Resolving as _, RoomId, Session, Syncing as _, Unquoting as _, Verb, Words,
    Writing,
};
use meta_signal_communication_nexus::{Device, MatrixClient, Program};
use serde_json::{Value, json};
use signal_communication_nexus::UserId;
use signal_communication_nexus::{EventId, Failure, Text};
use translator_contract::{Bounds, OutputLimit, Timeout};

const ROOM: &str = "!chat:example.org";

/// A sync as a homeserver answers it: the room's timeline holds a thread
/// reply, a rich reply with its fallback, a message in no thread, an edit,
/// and a message of the Nexus's own; another room's timeline is not read.
const SYNC: &str = r##"{
  "next_batch": "s72595_4483_1934",
  "rooms": {
    "join": {
      "!chat:example.org": {
        "timeline": {
          "limited": false,
          "prev_batch": "t34-23535_0_0",
          "events": [
            {
              "type": "m.room.message",
              "event_id": "$thread-reply",
              "sender": "@li:example.org",
              "origin_server_ts": 1765380000000,
              "content": {
                "msgtype": "m.text",
                "body": "Yes, publish it.",
                "m.relates_to": {
                  "rel_type": "m.thread",
                  "event_id": "$root",
                  "is_falling_back": true,
                  "m.in_reply_to": { "event_id": "$root" }
                }
              }
            },
            {
              "type": "m.room.message",
              "event_id": "$rich-reply",
              "sender": "@li:example.org",
              "origin_server_ts": 1765380001000,
              "content": {
                "msgtype": "m.text",
                "body": "> <@machine:example.org> The reset rule\n> { Code Communication }\n\nNot yet.\nAsk me tomorrow.",
                "m.relates_to": { "m.in_reply_to": { "event_id": "$root" } }
              }
            },
            {
              "type": "m.room.message",
              "event_id": "$plain",
              "sender": "@li:example.org",
              "origin_server_ts": 1765380002000,
              "content": { "msgtype": "m.text", "body": "Good morning." }
            },
            {
              "type": "m.room.message",
              "event_id": "$edit",
              "sender": "@li:example.org",
              "origin_server_ts": 1765380003000,
              "content": {
                "msgtype": "m.text",
                "body": " * Good morning!",
                "m.new_content": { "msgtype": "m.text", "body": "Good morning!" },
                "m.relates_to": { "rel_type": "m.replace", "event_id": "$plain" }
              }
            },
            {
              "type": "m.room.message",
              "event_id": "$own",
              "sender": "@machine:example.org",
              "origin_server_ts": 1765380004000,
              "content": {
                "msgtype": "m.text",
                "body": "The reset rule",
                "m.mentions": { "user_ids": ["@li:example.org"] }
              },
              "unsigned": { "transaction_id": "communication.1.2.3" }
            }
          ]
        }
      },
      "!other:example.org": {
        "timeline": {
          "events": [
            {
              "type": "m.room.message",
              "event_id": "$elsewhere",
              "sender": "@li:example.org",
              "content": { "msgtype": "m.text", "body": "Elsewhere." }
            }
          ]
        }
      }
    }
  }
}"##;

fn words(event: &str, sender: &str, place: Place, text: &str) -> Words {
    Words {
        event_id: EventId(event.into()),
        user_id: UserId(sender.into()),
        place,
        text: Text(text.into()),
        writing: Writing::Written,
        incoming_picture_option: None,
    }
}

fn written(event: &str, sender: &str, place: Place, text: &str) -> Message {
    Message::Written(words(event, sender, place, text))
}

#[test]
fn a_sync_is_read_into_words_by_their_place() {
    let sync: serde_json::Value = serde_json::from_str(SYNC).expect("the recorded sync");
    let (heard, batch) = sync
        .heard(&RoomId(ROOM.into()))
        .expect("an intelligible sync");
    assert_eq!(batch, Batch("s72595_4483_1934".into()));
    assert_eq!(
        heard,
        vec![
            written(
                "$thread-reply",
                "@li:example.org",
                Place::InThread(EventId("$root".into())),
                "Yes, publish it.",
            ),
            written(
                "$rich-reply",
                "@li:example.org",
                Place::Replying(EventId("$root".into())),
                "Not yet.\nAsk me tomorrow.",
            ),
            written(
                "$plain",
                "@li:example.org",
                Place::Unthreaded,
                "Good morning."
            ),
            Message::Edit(Edit {
                original: EventId("$plain".into()),
                user_id: UserId("@li:example.org".into()),
                text: Text("Good morning!".into()),
                picture: None,
            }),
            written(
                "$own",
                "@machine:example.org",
                Place::Unthreaded,
                "The reset rule",
            ),
        ]
    );
}

#[test]
fn a_sync_without_the_room_is_heard_empty() {
    let sync: serde_json::Value =
        serde_json::from_str(r#"{ "next_batch": "s1" }"#).expect("a sync");
    let (heard, batch) = sync
        .heard(&RoomId(ROOM.into()))
        .expect("an intelligible sync");
    assert!(heard.is_empty());
    assert_eq!(batch, Batch("s1".into()));
}

#[test]
fn a_sync_without_its_batch_is_unintelligible() {
    let sync: serde_json::Value = serde_json::from_str(r#"{ "rooms": {} }"#).expect("a sync");
    assert!(matches!(
        sync.heard(&RoomId(ROOM.into())),
        Err(signal_communication_nexus::Failure::Unintelligible(_))
    ));
}

#[test]
fn a_reaction_is_no_words() {
    let reaction: serde_json::Value = serde_json::from_str(
        r#"{ "type": "m.reaction", "event_id": "$r", "sender": "@li:example.org",
             "content": { "m.relates_to": { "rel_type": "m.annotation", "event_id": "$root", "key": "+1" } } }"#,
    )
    .expect("an event");
    assert_eq!(reaction.words(), None);
}

#[test]
fn a_reply_loses_its_fallback_and_nothing_else() {
    assert_eq!("> <@a:b> quoted\n\nreply".without_fallback(), "reply");
    assert_eq!("> one\n> two\nreply".without_fallback(), "reply");
    assert_eq!(
        "no fallback\n\n> later quote".without_fallback(),
        "no fallback\n\n> later quote"
    );
}

/// Taken by every client before its program is written, and held until it
/// is dropped: a program written while another thread forks a call can be
/// busy (ETXTBSY) when it is run, so one client is written and run at a
/// time.
static CLIENTS: Mutex<()> = Mutex::new(());

/// A Matrix client program that answers every call with the one answer it
/// holds, in a directory of its own that is removed when it is dropped.
struct Client {
    directory: PathBuf,
    program: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Client {
    fn answering(name: &str, answer: &Value) -> Self {
        let turn = CLIENTS.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = answer.to_string().replace('\'', r"'\''");
        let directory = std::env::temp_dir().join(format!(
            "communication-emission-matrix-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).expect("a directory for the client");
        let program = directory.join("communication-matrix");
        std::fs::write(
            &program,
            format!("#!/bin/sh\ncat > /dev/null\nprintf '%s\\n' '{answer}'\n"),
        )
        .expect("the client program");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("an executable client program");
        Self {
            directory,
            program,
            _turn: turn,
        }
    }

    fn matrix_client(&self) -> MatrixClient {
        MatrixClient(Program(self.program.to_string_lossy().into_owned()))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn session() -> Session {
    Session {
        homeserver: Homeserver("https://matrix.example.org".into()),
        user_id: UserId("@machine:example.org".into()),
        access_token: AccessToken("unused".into()),
        device: Device("CommunicationNexus".into()),
    }
}

/// The edit resolved through a client that answers with `answer`.
fn resolved(name: &str, answer: Value) -> Option<Words> {
    let client = Client::answering(name, &answer);
    let matrix_client = client.matrix_client();
    let session = session();
    let matrix = InSession {
        client: &matrix_client,
        session: &session,
        bounds: Bounds {
            timeout: Timeout(30_000),
            output_limit: OutputLimit(16_777_216),
        },
    };
    his_edit().resolved(&matrix, &RoomId(ROOM.into()))
}

fn his_edit() -> Edit {
    Edit {
        original: EventId("$said".into()),
        user_id: UserId("@li:example.org".into()),
        text: Text("It's in a thread apparently".into()),
        picture: None,
    }
}

#[test]
fn an_edit_is_placed_where_the_message_it_edits_was() {
    let original = json!({ "answered": {
        "type": "m.room.message",
        "event_id": "$said",
        "sender": "@li:example.org",
        "content": {
            "msgtype": "m.text",
            "body": "It's in a thread appaj",
            "m.relates_to": { "rel_type": "m.thread", "event_id": "$root",
                              "m.in_reply_to": { "event_id": "$check" }, "is_falling_back": true }
        }
    } });
    assert_eq!(
        resolved("placed", original),
        Some(Words {
            event_id: EventId("$said".into()),
            user_id: UserId("@li:example.org".into()),
            place: Place::InThread(EventId("$root".into())),
            text: Text("It's in a thread apparently".into()),
            writing: Writing::Edited,
            incoming_picture_option: None,
        })
    );
}

#[test]
fn an_edit_of_what_another_account_wrote_is_no_edit() {
    let original = json!({ "answered": {
        "type": "m.room.message",
        "event_id": "$said",
        "sender": "@machine:example.org",
        "content": { "msgtype": "m.text", "body": "The reset rule" }
    } });
    assert_eq!(resolved("another", original), None);
}

#[test]
fn an_edit_whose_message_cannot_be_read_is_not_heard() {
    let failed = json!({ "failed": { "refused": { "status": 404, "errcode": "M_NOT_FOUND" } } });
    assert_eq!(resolved("unread", failed), None);
}

/// The Matrix client's answer to one whoami, through a client that answers
/// with `answer`.
fn called(name: &str, answer: Value) -> Result<Value, Failure> {
    let client = Client::answering(name, &answer);
    client.matrix_client().matrix(
        Verb::Whoami,
        Request(json!({ "session": {} })),
        &Bounds {
            timeout: Timeout(30_000),
            output_limit: OutputLimit(16_777_216),
        },
    )
}

#[test]
fn what_the_client_answered_is_the_answer() {
    let answer = called(
        "answered",
        json!({ "answered": { "user_id": "@machine:example.org" } }),
    );
    assert_eq!(answer, Ok(json!({ "user_id": "@machine:example.org" })));
}

#[test]
fn a_refusal_with_no_errcode_keeps_its_empty_one() {
    let answer = called(
        "refused",
        json!({ "failed": { "refused": { "status": 503, "errcode": "" } } }),
    );
    assert!(matches!(
        answer,
        Err(Failure::Refused(refused))
            if refused.http_status.0 == 503 && refused.error_code.0.is_empty()
    ));
}

#[test]
fn an_answer_that_both_answered_and_failed_is_unintelligible() {
    let answer = called(
        "both",
        json!({ "answered": {}, "failed": { "unreached": "gone" } }),
    );
    assert!(matches!(answer, Err(Failure::Unintelligible(_))));
}

#[test]
fn a_refusal_without_its_status_is_unintelligible() {
    let answer = called(
        "statusless",
        json!({ "failed": { "refused": { "errcode": "M_FORBIDDEN" } } }),
    );
    assert!(matches!(answer, Err(Failure::Unintelligible(_))));
}

#[test]
fn reply_readback_checks_the_immediate_target_not_only_the_thread() {
    use communication_emission::{
        PostEventReading as _, PostRelation, ReadPost_Data, Thread_Data, ThreadPurpose,
    };
    use signal_communication_nexus::{ReplyTo, ThreadRoot};

    let target = Thread_Data {
        thread_root: ThreadRoot("$root".into()),
        reply_to: ReplyTo("$original".into()),
        thread_purpose: ThreadPurpose::Continuation,
    };
    let post = ReadPost_Data {
        matrix_client: MatrixClient(Program("/unused".into())),
        session: Session {
            homeserver: Homeserver("https://example.org".into()),
            user_id: UserId("@bot:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("fixture".into()),
        },
        room_id: RoomId("!fixture:example.org".into()),
        event_id: EventId("$posted".into()),
        bounds: Bounds {
            timeout: Timeout(1),
            output_limit: OutputLimit(1),
        },
        post_relation: PostRelation::Thread(target.clone()),
    };
    let mut event = serde_json::json!({
        "type": "m.room.message",
        "room_id": post.room_id.0,
        "sender": post.session.user_id.0,
        "event_id": post.event_id.0,
        "content": {
            "msgtype": "m.text",
            "body": "A reply",
            "m.relates_to": {
                "rel_type": "m.thread",
                "event_id": target.thread_root.0,
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": target.reply_to.0 },
            },
        },
    });
    assert!(event.matches_post(&post));
    event["content"]["m.relates_to"]["m.in_reply_to"]["event_id"] = "$wrong".into();
    assert!(!event.matches_post(&post));
    event["content"]["m.relates_to"]["m.in_reply_to"]["event_id"] = "$original".into();
    event["sender"] = "@other:example.org".into();
    assert!(!event.matches_post(&post));

    let standalone = ReadPost_Data {
        post_relation: PostRelation::Standalone,
        ..post
    };
    event["sender"] = json!(standalone.session.user_id.0);
    assert!(!event.matches_post(&standalone));
    event["content"]
        .as_object_mut()
        .unwrap()
        .remove("m.relates_to");
    assert!(event.matches_post(&standalone));
    event["room_id"] = "!other:example.org".into();
    assert!(!event.matches_post(&standalone));
}
