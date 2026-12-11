//! A recorded sync read into words and edits, an edit placed where the
//! message it edits was, and a reply's fallback taken off.

use communication_nexus::emission::{Batch, Place, RoomId, Words, Writing};
use communication_translator::{
    Calling, Edit, Hearable as _, Message, Resolving as _, Syncing as _, Unquoting as _,
};
use serde_json::{Value, json};
use signal_communication_nexus::UserId;
use signal_communication_nexus::{Diagnostic, EventId, Failure, Text};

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

/// A homeserver that answers every read with the one event it holds, or
/// with a failure.
struct Holding(Result<Value, Failure>);

impl Calling for Holding {
    fn post(&self, _: &str, _: &Value) -> Result<Value, Failure> {
        unreachable!("an edit is placed by reading alone")
    }
    fn put(&self, _: &str, _: &Value) -> Result<Value, Failure> {
        unreachable!("an edit is placed by reading alone")
    }
    fn get(&self, path: &str, _: &[(&str, String)]) -> Result<Value, Failure> {
        assert_eq!(
            path,
            "/_matrix/client/v3/rooms/%21chat%3Aexample.org/event/%24said"
        );
        self.0.clone()
    }
    fn upload(&self, _: &str, _: &str, _: &[u8]) -> Result<Value, Failure> {
        unreachable!("an edit is placed by reading alone")
    }
}

fn his_edit() -> Edit {
    Edit {
        original: EventId("$said".into()),
        user_id: UserId("@li:example.org".into()),
        text: Text("It's in a thread apparently".into()),
    }
}

#[test]
fn an_edit_is_placed_where_the_message_it_edits_was() {
    let original = json!({
        "type": "m.room.message",
        "event_id": "$said",
        "sender": "@li:example.org",
        "content": {
            "msgtype": "m.text",
            "body": "It's in a thread appaj",
            "m.relates_to": { "rel_type": "m.thread", "event_id": "$root",
                              "m.in_reply_to": { "event_id": "$check" }, "is_falling_back": true }
        }
    });
    assert_eq!(
        his_edit().resolved(&Holding(Ok(original)), &RoomId(ROOM.into())),
        Some(Words {
            event_id: EventId("$said".into()),
            user_id: UserId("@li:example.org".into()),
            place: Place::InThread(EventId("$root".into())),
            text: Text("It's in a thread apparently".into()),
            writing: Writing::Edited,
        })
    );
}

#[test]
fn an_edit_of_what_another_account_wrote_is_no_edit() {
    let original = json!({
        "type": "m.room.message",
        "event_id": "$said",
        "sender": "@machine:example.org",
        "content": { "msgtype": "m.text", "body": "The reset rule" }
    });
    assert_eq!(
        his_edit().resolved(&Holding(Ok(original)), &RoomId(ROOM.into())),
        None
    );
}

#[test]
fn an_edit_whose_message_cannot_be_read_is_not_heard() {
    assert_eq!(
        his_edit().resolved(
            &Holding(Err(Failure::Unreached(Diagnostic("gone".into())))),
            &RoomId(ROOM.into())
        ),
        None
    );
}
