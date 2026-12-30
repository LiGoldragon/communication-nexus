//! Matrix as the translator reads it: the session written as the JSON
//! the Matrix client reads, the filter a listen is made with, a room's
//! state read as its audience, and a sync read as the words heard. The
//! client program makes every call; the access token goes to it on its
//! standard input alone and is never written into a failure.

use serde_json::{Value, json};
use signal_communication_nexus::{
    Attachment, AttachmentKind, Diagnostic, EventId, FileName, MatrixFailure, ReplyTo, SavedFile,
    Text, ThreadRoot, UserId,
};
use translator_contract::{ProcessCallable as _, Timeout};

use crate::generated::programs::{MatrixCall, Request, Verb};
use crate::{
    Access, Audience, Batch, EmptyCheckpoint, Hearing_Data_Heard_Data, Place, PostRelation,
    ReadPost_Data, RoomId, Session, ThreadPurpose, Timeline, Words, Writing,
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

/// One emission's calls in its session, each within its timeout.
pub struct InSession<'emission> {
    pub session: &'emission Session,
    pub timeout: Timeout,
}

impl InSession<'_> {
    /// The homeserver's answer to `verb`, the session written into
    /// `request`.
    pub fn call(&self, verb: Verb, mut request: Value) -> Result<Value, MatrixFailure> {
        request["session"] = self.session.json();
        MatrixCall {
            verb,
            request: Request(request.to_string()),
            timeout: self.timeout,
        }
        .run()
    }
}
/// One string field of the homeserver's answer, or the answer is
/// unintelligible.
pub trait Fielded {
    fn field(&self, name: &str) -> Result<String, MatrixFailure>;
}

impl Fielded for Value {
    fn field(&self, name: &str) -> Result<String, MatrixFailure> {
        self.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                MatrixFailure::Unintelligible(Diagnostic(format!("the answer holds no {name}")))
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
                PostRelation::Standalone => self.pointer("/content/m.relates_to").is_none(),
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
                "timeline": { "types": [RoomMessage::TYPE] },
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
    fn audience(&self, machine: &UserId) -> Result<Audience, MatrixFailure>;
}

impl Surveyable for Value {
    fn audience(&self, machine: &UserId) -> Result<Audience, MatrixFailure> {
        let unintelligible = |what: &str| {
            MatrixFailure::Unintelligible(Diagnostic(format!("the room's state {what}")))
        };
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

/// What a sync answered for one room: the words said in it, whether they are
/// all that was said since the last, and how far the room is heard after it.
pub trait Syncing {
    fn heard(
        &self,
        room: &RoomId,
        empty_checkpoint: EmptyCheckpoint,
    ) -> Result<Hearing_Data_Heard_Data, MatrixFailure>;
    fn timeline(&self, room: &RoomId) -> Option<&Value>;
}

impl Syncing for Value {
    fn heard(
        &self,
        room: &RoomId,
        empty_checkpoint: EmptyCheckpoint,
    ) -> Result<Hearing_Data_Heard_Data, MatrixFailure> {
        let batch = Batch(self.field("next_batch")?);
        let timeline = self.timeline(room);
        let words_vector = timeline
            .and_then(|timeline| timeline.get("events"))
            .and_then(Value::as_array)
            .map(|events| events.iter().filter_map(Value::words).collect())
            .unwrap_or_default();
        let limited = timeline.and_then(|timeline| timeline.get("limited"));
        Ok(Hearing_Data_Heard_Data {
            words_vector,
            timeline: if limited == Some(&Value::Bool(true)) {
                Timeline::OlderLeftOut
            } else {
                Timeline::Whole
            },
            batch,
            empty_checkpoint,
        })
    }

    fn timeline(&self, room: &RoomId) -> Option<&Value> {
        self.pointer("/rooms/join")
            .and_then(|joined| joined.get(&room.0))
            .and_then(|joined| joined.get("timeline"))
    }
}

/// One timeline event as words, when it is a message in a thread, a reply,
/// or in neither, or an edit of one; a reaction or any other relation is no
/// words. Matrix does not carry the thread in an edit, only the message it
/// replaces.
pub trait Hearable {
    fn words(&self) -> Option<Words>;
}

impl Hearable for Value {
    fn words(&self) -> Option<Words> {
        if self.get("type")?.as_str()? != RoomMessage::TYPE {
            return None;
        }
        let content = self.get("content")?;
        let related = |path: &str| {
            content
                .pointer(&format!("/m.relates_to/{path}"))
                .and_then(Value::as_str)
        };
        let (writing, content) = match related("rel_type") {
            Some("m.replace") => (
                Writing::Edited(EventId(related("event_id")?.to_owned())),
                content.get("m.new_content")?,
            ),
            Some("m.thread") => (
                Writing::Written(Place::ThreadRoot(ThreadRoot(
                    related("event_id")?.to_owned(),
                ))),
                content,
            ),
            Some(_) => return None,
            None => (
                Writing::Written(match related("m.in_reply_to/event_id") {
                    Some(replied) => Place::ReplyTo(ReplyTo(replied.to_owned())),
                    None => Place::Unthreaded,
                }),
                content,
            ),
        };
        let (text, attachment_option) = content.said()?;
        Some(Words {
            event_id: EventId(self.get("event_id")?.as_str()?.to_owned()),
            user_id: UserId(self.get("sender")?.as_str()?.to_owned()),
            writing,
            text,
            attachment_option,
        })
    }
}

/// A message's content as his own words, and what he sent beside them. The
/// body of a picture, a voice message, a video or a file is his caption only
/// where the file has a name of its own that differs from it; else it is
/// that name.
trait Said {
    fn said(&self) -> Option<(Text, Option<Attachment>)>;
}

impl Said for Value {
    fn said(&self) -> Option<(Text, Option<Attachment>)> {
        let body = self.get("body")?.as_str()?;
        let attachment_kind = match self.get("msgtype")?.as_str()? {
            "m.image" => AttachmentKind::Picture,
            "m.audio" => AttachmentKind::Audio,
            "m.video" => AttachmentKind::Video,
            "m.file" => AttachmentKind::File,
            _ => return Some((Text(body.to_owned()), None)),
        };
        let name = self.get("filename").and_then(Value::as_str).unwrap_or(body);
        let caption = if name == body { "" } else { body };
        Some((
            Text(caption.to_owned()),
            Some(Attachment {
                attachment_kind,
                file_name: FileName(name.to_owned()),
                saved_file: SavedFile::Unsaved,
            }),
        ))
    }
}
