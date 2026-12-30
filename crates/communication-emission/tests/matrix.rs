//! A recorded sync read into his words as he wrote them, his edits and what
//! he sent beside them, and the Matrix client's answer read as the wire
//! writes it.

#![cfg(feature = "emitting")]

mod place;

use communication_emission::{
    AccessToken, Batch, Hearable as _, Hearing_Data_Heard_Data, Homeserver, MatrixCall,
    MatrixClient, Place, Programs, Request, RoomId, Session, Syncing as _, Timeline, Verb, Words,
    Writing,
};
use meta_signal_communication_nexus::Device;
use serde_json::{Value, json};
use signal_communication_nexus::{
    Attachment, AttachmentKind, CallFailure, EventId, FailedTool_Data, FileName, MatrixFailure,
    ReplyTo, SavedFile, Text, ThreadRoot, UserId,
};
use translator_contract::{ExitCode, ProcessCallable as _, Timeout};

const ROOM: &str = "!chat:example.org";

/// A sync as a homeserver answers it: the room's timeline holds a thread
/// reply, a reply that begins with a line he quotes, a message in no thread,
/// an edit,
/// and a message of the Nexus's own; another room's timeline is not read.
const SYNC: &str = r##"{
  "next_batch": "s72595_4483_1934",
  "rooms": {
    "join": {
      "!chat:example.org": {
        "timeline": {
          "limited": true,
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
                "body": "> The reset rule\n\nNot yet.\nAsk me tomorrow.",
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

fn words(event: &str, sender: &str, writing: Writing, text: &str) -> Words {
    Words {
        event_id: EventId(event.into()),
        user_id: UserId(sender.into()),
        writing,
        text: Text(text.into()),
        attachment_option: None,
    }
}

#[test]
fn a_sync_is_read_into_words_as_he_wrote_them() {
    let sync: Value = serde_json::from_str(SYNC).expect("the recorded sync");
    let li = "@li:example.org";
    assert_eq!(
        sync.heard(
            &RoomId(ROOM.into()),
            communication_emission::EmptyCheckpoint(1)
        ),
        Ok(Hearing_Data_Heard_Data {
            words_vector: vec![
                words(
                    "$thread-reply",
                    li,
                    Writing::Written(Place::ThreadRoot(ThreadRoot("$root".into()))),
                    "Yes, publish it.",
                ),
                words(
                    "$rich-reply",
                    li,
                    Writing::Written(Place::ReplyTo(ReplyTo("$root".into()))),
                    "> The reset rule\n\nNot yet.\nAsk me tomorrow.",
                ),
                words(
                    "$plain",
                    li,
                    Writing::Written(Place::Unthreaded),
                    "Good morning."
                ),
                words(
                    "$edit",
                    li,
                    Writing::Edited(EventId("$plain".into())),
                    "Good morning!"
                ),
                words(
                    "$own",
                    "@machine:example.org",
                    Writing::Written(Place::Unthreaded),
                    "The reset rule",
                ),
            ],
            timeline: Timeline::OlderLeftOut,
            batch: Batch("s72595_4483_1934".into()),
            empty_checkpoint: communication_emission::EmptyCheckpoint(1),
        })
    );
}

#[test]
fn a_sync_without_the_room_is_heard_empty() {
    assert_eq!(
        json!({ "next_batch": "s1" }).heard(
            &RoomId(ROOM.into()),
            communication_emission::EmptyCheckpoint(1)
        ),
        Ok(Hearing_Data_Heard_Data {
            words_vector: vec![],
            timeline: Timeline::Whole,
            batch: Batch("s1".into()),
            empty_checkpoint: communication_emission::EmptyCheckpoint(1),
        })
    );
}

#[test]
fn a_sync_without_its_batch_is_unintelligible() {
    assert!(matches!(
        json!({ "rooms": {} }).heard(
            &RoomId(ROOM.into()),
            communication_emission::EmptyCheckpoint(1)
        ),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn what_he_sends_beside_his_words_is_named_by_its_kind_and_never_as_his_words() {
    for (msgtype, attachment_kind) in [
        ("m.image", AttachmentKind::Picture),
        ("m.audio", AttachmentKind::Audio),
        ("m.video", AttachmentKind::Video),
        ("m.file", AttachmentKind::File),
    ] {
        let read = |content: Value| {
            let words = json!({
                "type": "m.room.message", "event_id": "$sent", "sender": "@li:example.org",
                "content": content
            })
            .words()
            .expect("a message");
            let attachment = words.attachment_option.expect("an attachment");
            assert_eq!(
                attachment,
                Attachment {
                    attachment_kind: attachment_kind.clone(),
                    file_name: FileName("owl.bin".into()),
                    saved_file: SavedFile::Unsaved,
                }
            );
            words.text
        };
        assert_eq!(
            read(json!({ "msgtype": msgtype, "body": "owl.bin" })),
            Text(String::new())
        );
        assert_eq!(
            read(json!({ "msgtype": msgtype, "body": "owl.bin", "filename": "owl.bin" })),
            Text(String::new())
        );
        assert_eq!(
            read(json!({ "msgtype": msgtype, "body": "At dusk.", "filename": "owl.bin" })),
            Text("At dusk.".into())
        );
    }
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

/// The end of one whoami, with the shell running `script` as the client.
fn called(script: &str) -> Result<Value, MatrixFailure> {
    let _place = place::Place::tuned(&Programs {
        matrix_client: MatrixClient(place::shell(script)),
        ..place::none()
    });
    MatrixCall {
        verb: Verb::Whoami,
        request: Request(json!({ "session": {} }).to_string()),
        timeout: Timeout(30_000),
    }
    .run()
}

fn answered(answer: &Value) -> Result<Value, MatrixFailure> {
    called(&format!("cat > /dev/null; printf '%s\\n' '{answer}'"))
}

#[test]
fn the_client_reads_the_verb_and_the_request() {
    assert_eq!(
        called("printf '{\"answered\": {\"%s\": %s}}' \"$0\" \"$(cat)\""),
        Ok(json!({ "whoami": { "session": {} } }))
    );
}

#[test]
fn a_client_that_failed_or_was_never_tuned_is_told_as_the_call_ended() {
    assert_eq!(
        called("echo 'no such verb' >&2; exit 2"),
        Err(MatrixFailure::CallFailure(CallFailure::FailedTool(
            FailedTool_Data {
                exit_code: ExitCode(2),
                standard_error: translator_contract::StandardError("no such verb\n".into()),
            }
        )))
    );
    let _place = place::Place::untuned();
    let call = MatrixCall {
        verb: Verb::Whoami,
        request: Request("{}".into()),
        timeout: Timeout(30_000),
    };
    assert_eq!(
        call.run(),
        Err(MatrixFailure::CallFailure(CallFailure::Untuned))
    );
}

#[test]
fn what_the_client_answered_is_the_answer() {
    let answer = answered(&json!({ "answered": { "user_id": "@machine:example.org" } }));
    assert_eq!(answer, Ok(json!({ "user_id": "@machine:example.org" })));
}

#[test]
fn a_refusal_with_no_errcode_keeps_its_empty_one() {
    let answer = answered(&json!({ "failed": { "refused": { "status": 503, "errcode": "" } } }));
    assert!(matches!(
        answer,
        Err(MatrixFailure::Refused(refused))
            if refused.http_status.0 == 503 && refused.error_code.0.is_empty()
    ));
}

#[test]
fn an_answer_that_both_answered_and_failed_is_unintelligible() {
    let answer = answered(&json!({ "answered": {}, "failed": { "unreached": "gone" } }));
    assert!(matches!(answer, Err(MatrixFailure::Unintelligible(_))));
}

#[test]
fn a_refusal_without_its_status_is_unintelligible() {
    let answer = answered(&json!({ "failed": { "refused": { "errcode": "M_FORBIDDEN" } } }));
    assert!(matches!(answer, Err(MatrixFailure::Unintelligible(_))));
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
        session: Session {
            homeserver: Homeserver("https://example.org".into()),
            user_id: UserId("@bot:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("fixture".into()),
        },
        room_id: RoomId("!fixture:example.org".into()),
        event_id: EventId("$posted".into()),
        timeout: Timeout(1),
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
