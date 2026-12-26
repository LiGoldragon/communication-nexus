//! Matrix as the translator reads it: the session written as the JSON
//! the Matrix client reads, the filter a listen is made with, a room's
//! state read as its audience, and a sync read as the words heard. The
//! client program makes every call; the access token goes to it on its
//! standard input alone and is never written into a failure.

use meta_signal_communication_nexus::MatrixClient;
use serde_json::{Value, json};
use signal_communication_nexus::{Diagnostic, EventId, Failure, ReplyTo, Text, ThreadRoot, UserId};
use translator_contract::Timeout;

use crate::calling::{MatrixCalling as _, Request, Verb};
use crate::{
    Access, Audience, Batch, IncomingPicture, PictureName, Place, PostRelation, ReadPost_Data,
    RoomId, Session, ThreadPurpose, Timeline, Words, Writing,
};

/// The session as the Matrix client reads it: the homeserver, the access
/// token, the account and its device.
pub trait SessionWriting {
    fn json(&self) -> Value;
}

impl SessionWriting for Session {
    fn json(&self) -> Value {
        json!({
            "homeserver": self.homeserver.0,
            "access_token": self.access_token.0,
            "user_id": self.user_id.0,
            "device_id": self.device.0,
        })
    }
}

/// One emission's calls in its session: the client each is made through,
/// the session it acts in, and the bounds of each.
pub struct InSession<'emission> {
    pub client: &'emission MatrixClient,
    pub session: &'emission Session,
    pub timeout: Timeout,
}

impl InSession<'_> {
    /// The homeserver's answer to `verb`, the session written into
    /// `request`.
    pub fn call(&self, verb: Verb, mut request: Value) -> Result<Value, Failure> {
        request["session"] = self.session.json();
        self.client.matrix(verb, Request(request), &self.timeout)
    }
}
/// One string field of the homeserver's answer, or the answer is
/// unintelligible.
pub trait Fielded {
    fn field(&self, name: &str) -> Result<String, Failure>;
}

impl Fielded for Value {
    fn field(&self, name: &str) -> Result<String, Failure> {
        self.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                Failure::Unintelligible(Diagnostic(format!("the answer holds no {name}")))
            })
    }
}

/// A room message, as Matrix names its event type.
pub struct RoomMessage;

impl RoomMessage {
    pub const TYPE: &str = "m.room.message";
}

/// Exact homeserver evidence for a standalone post or a reply.
/// The room endpoint already scopes the request;
/// compare a room ID in the answer as well if the homeserver includes one.
pub trait PostEventReading {
    fn matches_post(&self, post: &ReadPost_Data) -> bool;
}

impl PostEventReading for Value {
    fn matches_post(&self, post: &ReadPost_Data) -> bool {
        let field = |path| self.pointer(path).and_then(Value::as_str);
        field("/type") == Some(RoomMessage::TYPE)
            && field("/sender") == Some(post.session.user_id.0.as_str())
            && field("/event_id") == Some(post.event_id.0.as_str())
            && self
                .get("room_id")
                .is_none_or(|room| room.as_str() == Some(post.room_id.0.as_str()))
            && match &post.post_relation {
                PostRelation::Standalone => {
                    field("/content/msgtype") == Some("m.text")
                        && field("/content/body").is_some()
                        && self.pointer("/content/m.relates_to").is_none()
                }
                PostRelation::Thread(target) => {
                    field("/content/m.relates_to/rel_type") == Some("m.thread")
                        && field("/content/m.relates_to/event_id")
                            == Some(target.thread_root.0.as_str())
                        && field("/content/m.relates_to/m.in_reply_to/event_id")
                            == Some(target.reply_to.0.as_str())
                        && match target.thread_purpose {
                            ThreadPurpose::Continuation => {
                                self.pointer("/content/m.relates_to/is_falling_back")
                                    == Some(&Value::Bool(true))
                            }
                            ThreadPurpose::DirectReply => {
                                matches!(
                                    self.pointer("/content/m.relates_to/is_falling_back"),
                                    None | Some(Value::Bool(false))
                                ) && self
                                    .pointer("/content/m.mentions")
                                    .and_then(Value::as_object)
                                    .is_some_and(serde_json::Map::is_empty)
                            }
                        }
                }
            }
    }
}

/// The filter every listen is made with: the one room, its messages alone.
pub trait Filtering {
    fn filter(&self) -> Value;
}

impl Filtering for RoomId {
    fn filter(&self) -> Value {
        json!({
            "presence": { "types": [] },
            "account_data": { "types": [] },
            "room": {
                "rooms": [self.0],
                "timeline": { "types": [RoomMessage::TYPE], "limit": 100 },
                "state": { "types": [] },
                "ephemeral": { "types": [] },
                "account_data": { "types": [] }
            }
        })
    }
}

/// The words of a room's state its audience is read from, as Matrix names
/// them.
pub struct RoomState;

impl RoomState {
    pub const MEMBER: &str = "m.room.member";
    pub const JOIN_RULES: &str = "m.room.join_rules";
    pub const HISTORY_VISIBILITY: &str = "m.room.history_visibility";
    /// The state key of a room's one join rule and one history visibility.
    pub const OF_THE_ROOM: &str = "";
    pub const JOINED: &str = "join";
    pub const INVITED: &str = "invite";
    /// The join rules under which an account enters only when a member
    /// invites it.
    pub const CLOSED_JOIN_RULES: [&str; 2] = ["invite", "knock"];
    /// The history visibilities under which only a member reads the room.
    pub const CLOSED_HISTORY_VISIBILITIES: [&str; 3] = ["shared", "invited", "joined"];
}

/// A room's whole state, as `GET /rooms/{room}/state` answers it, read as
/// its audience: every account joined or invited, named by its member
/// event's state key and ordered by it, and whether the room is closed to
/// the rest. State is keyed by its type and its state key: the join rule and
/// the history visibility are the room's own under the empty key, and any
/// other key is not theirs. The room is closed only when both are among the
/// values known to keep the rest out. An answer holding no join of the
/// machine's own account, no join rule or history visibility, or two events
/// under one key, is not read as an audience; nothing in it depends on the
/// order of its events.
pub trait Surveyable {
    fn audience(&self, machine: &UserId) -> Result<Audience, Failure>;
}

impl Surveyable for Value {
    fn audience(&self, machine: &UserId) -> Result<Audience, Failure> {
        let unintelligible =
            |what: &str| Failure::Unintelligible(Diagnostic(format!("the room's state {what}")));
        let events = self
            .as_array()
            .ok_or_else(|| unintelligible("is not a list of events"))?;
        let mut members = std::collections::BTreeMap::new();
        let mut join_rule = None;
        let mut history_visibility = None;
        for event in events {
            let kind = event
                .get("type")
                .and_then(Value::as_str)
                .ok_or_else(|| unintelligible("holds an event with no type"))?;
            let state_key = event.get("state_key").and_then(Value::as_str);
            let content = |field: &str| {
                event
                    .pointer(&format!("/content/{field}"))
                    .and_then(Value::as_str)
            };
            match (kind, state_key) {
                (RoomState::MEMBER, Some(user_id)) => {
                    let membership = content("membership")
                        .ok_or_else(|| unintelligible("holds a member event with no membership"))?;
                    if members.insert(user_id, membership).is_some() {
                        return Err(unintelligible("holds two member events for one account"));
                    }
                }
                (RoomState::MEMBER, None) => {
                    return Err(unintelligible("holds a member event with no state key"));
                }
                (RoomState::JOIN_RULES, Some(RoomState::OF_THE_ROOM)) => {
                    let value = content("join_rule")
                        .ok_or_else(|| unintelligible("holds a join rule with no value"))?;
                    if join_rule.replace(value).is_some() {
                        return Err(unintelligible("holds two join rules"));
                    }
                }
                (RoomState::HISTORY_VISIBILITY, Some(RoomState::OF_THE_ROOM)) => {
                    let value = content("history_visibility").ok_or_else(|| {
                        unintelligible("holds a history visibility with no value")
                    })?;
                    if history_visibility.replace(value).is_some() {
                        return Err(unintelligible("holds two history visibilities"));
                    }
                }
                _ => {}
            }
        }
        if members.get(machine.0.as_str()) != Some(&RoomState::JOINED) {
            return Err(unintelligible("holds no join of the machine's own account"));
        }
        let join_rule = join_rule.ok_or_else(|| unintelligible("holds no join rule"))?;
        let history_visibility =
            history_visibility.ok_or_else(|| unintelligible("holds no history visibility"))?;
        let access = if RoomState::CLOSED_JOIN_RULES.contains(&join_rule)
            && RoomState::CLOSED_HISTORY_VISIBILITIES.contains(&history_visibility)
        {
            Access::Closed
        } else {
            Access::Open
        };
        Ok(Audience {
            user_id_vector: members
                .into_iter()
                .filter(|(_, membership)| {
                    *membership == RoomState::JOINED || *membership == RoomState::INVITED
                })
                .map(|(user_id, _)| UserId(user_id.to_owned()))
                .collect(),
            access,
        })
    }
}

/// One message a sync shows, in the room's order: words as written, or an
/// edit, whose place is the place of the message it edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Written(Words),
    Edit(Edit),
}

/// An edit as the sync shows it: the message it replaces, who edited, and
/// the new text whole. Matrix does not carry the thread in an edit, so
/// where the message was is read from the message itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub original: EventId,
    pub user_id: UserId,
    pub text: Text,
    pub picture: Option<IncomingPicture>,
}

/// What a sync answered for one room: its messages, whether they are all
/// that was said since the last, and how far the room is heard after it.
pub trait Syncing {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Message>, Timeline, Batch), Failure>;
}

impl Syncing for Value {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Message>, Timeline, Batch), Failure> {
        let batch = Batch(self.field("next_batch")?);
        let timeline = self
            .pointer("/rooms/join")
            .and_then(|joined| joined.get(&room.0))
            .and_then(|joined| joined.get("timeline"));
        let messages = timeline
            .and_then(|timeline| timeline.get("events"))
            .and_then(Value::as_array)
            .map(|events| events.iter().filter_map(Value::message).collect())
            .unwrap_or_default();
        let limited = timeline.and_then(|timeline| timeline.get("limited"));
        let timeline = if limited == Some(&Value::Bool(true)) {
            Timeline::OlderLeftOut
        } else {
            Timeline::Whole
        };
        Ok((messages, timeline, batch))
    }
}

/// One timeline event as a message: words, or an edit of words.
pub trait Listenable {
    fn message(&self) -> Option<Message>;
}

impl Listenable for Value {
    fn message(&self) -> Option<Message> {
        self.words()
            .map(Message::Written)
            .or_else(|| self.edit().map(Message::Edit))
    }
}

/// One timeline event as an edit: an `m.replace` of a message, its new
/// content's body the new text whole.
pub trait Editing {
    fn edit(&self) -> Option<Edit>;
}

impl Editing for Value {
    fn edit(&self) -> Option<Edit> {
        if self.get("type")?.as_str()? != "m.room.message" {
            return None;
        }
        let content = self.get("content")?;
        let relation = content.get("m.relates_to")?;
        if relation.get("rel_type")?.as_str()? != "m.replace" {
            return None;
        }
        let replacement = content.get("m.new_content")?;
        let body = replacement.get("body")?.as_str()?;
        Some(Edit {
            original: EventId(relation.get("event_id")?.as_str()?.to_owned()),
            user_id: UserId(self.get("sender")?.as_str()?.to_owned()),
            text: Text(body.to_owned()),
            picture: incoming_picture(self, replacement, body),
        })
    }
}

/// An edit placed where the message it edits was: the message is read from
/// the homeserver, and an edit of a message someone else wrote is no edit.
/// What cannot be read is reported, and the edit is not heard.
pub trait Resolving {
    fn resolved(&self, matrix: &InSession, room: &RoomId) -> Option<Words>;
}

impl Resolving for Edit {
    fn resolved(&self, matrix: &InSession, room: &RoomId) -> Option<Words> {
        let original = match matrix.call(
            Verb::Event,
            json!({ "room_id": room.0, "event_id": self.original.0 }),
        ) {
            Ok(original) => original,
            Err(failure) => {
                eprintln!(
                    "Communication Nexus could not read {}, which {} edited: {failure:?}",
                    self.original.0, self.user_id.0
                );
                return None;
            }
        };
        let Some(written) = original.words().filter(|written| {
            written.event_id == self.original
                && original
                    .get("room_id")
                    .is_none_or(|id| id.as_str() == Some(room.0.as_str()))
        }) else {
            eprintln!(
                "Communication Nexus heard an edit by {} of {}, which is not a message",
                self.user_id.0, self.original.0
            );
            return None;
        };
        if written.user_id != self.user_id {
            eprintln!(
                "Communication Nexus heard an edit by {} of {}, which {} wrote: it is no edit",
                self.user_id.0, self.original.0, written.user_id.0
            );
            return None;
        }
        Some(Words {
            text: self.text.clone(),
            writing: Writing::Edited,
            incoming_picture_option: self.picture.clone(),
            ..written
        })
    }
}

/// One timeline event as words, when it is a message in a thread, a reply,
/// or in neither; an edit, a reaction or any other relation is no words.
pub trait Hearable {
    fn words(&self) -> Option<Words>;
}

impl Hearable for Value {
    fn words(&self) -> Option<Words> {
        if self.get("type")?.as_str()? != "m.room.message" {
            return None;
        }
        let content = self.get("content")?;
        let body = content.get("body")?.as_str()?;
        let (place, text) = match content.get("m.relates_to") {
            None => (Place::Unthreaded, body.to_owned()),
            Some(relation) => match relation.get("rel_type").map(Value::as_str) {
                Some(Some("m.thread")) => (
                    Place::ThreadRoot(ThreadRoot(relation.get("event_id")?.as_str()?.to_owned())),
                    body.to_owned(),
                ),
                Some(_) => return None,
                None => match relation.pointer("/m.in_reply_to/event_id") {
                    Some(replied) => (
                        Place::ReplyTo(ReplyTo(replied.as_str()?.to_owned())),
                        body.without_fallback(),
                    ),
                    None => (Place::Unthreaded, body.to_owned()),
                },
            },
        };
        Some(Words {
            event_id: EventId(self.get("event_id")?.as_str()?.to_owned()),
            user_id: UserId(self.get("sender")?.as_str()?.to_owned()),
            place,
            text: Text(text),
            writing: Writing::Written,
            incoming_picture_option: incoming_picture(self, content, body),
        })
    }
}

/// Keep only the image's name and event, not its descriptor or keys.
fn incoming_picture(event: &Value, content: &Value, body: &str) -> Option<IncomingPicture> {
    if content.get("msgtype")?.as_str()? != "m.image" {
        return None;
    }
    let filename = content
        .get("filename")
        .and_then(Value::as_str)
        .unwrap_or(body);
    Some(IncomingPicture {
        event_id: EventId(event.get("event_id")?.as_str()?.to_owned()),
        picture_name: PictureName(filename.to_owned()),
    })
}

/// A reply's body without the fallback quoting what it replies to: the
/// leading lines that begin `> `, and the blank line after them.
pub trait Unquoting {
    fn without_fallback(&self) -> String;
}

impl Unquoting for str {
    fn without_fallback(&self) -> String {
        let mut lines = self.split('\n').peekable();
        let mut quoted = false;
        while let Some(line) = lines.peek() {
            if line.starts_with("> ") || *line == ">" {
                quoted = true;
                lines.next();
            } else {
                break;
            }
        }
        if quoted && lines.peek() == Some(&"") {
            lines.next();
        }
        lines.collect::<Vec<_>>().join("\n")
    }
}
