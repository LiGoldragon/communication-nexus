//! Matrix's client-server API as the translator calls it: blocking HTTPS,
//! rustls with ring and the webpki roots, JSON both ways. A homeserver's
//! error is `Refused` with its status and its `errcode`; a homeserver that
//! cannot be reached is `Unreached`; an answer that cannot be read is
//! `Unintelligible`. The access token travels in the Authorization header
//! alone and is never written into a failure.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use communication_nexus::emission::{Access, Audience, Batch, Place, RoomId, Words, Writing};
use serde_json::{Value, json};
use signal_communication_nexus::{
    Diagnostic, ErrorCode, EventId, Failure, HttpStatus, Refused_Data, Text, UserId,
};
use ureq::tls::{TlsConfig, TlsProvider};

/// One homeserver, called within one deadline, with or without a session's
/// token. Its token is never formatted.
pub struct Client {
    agent: ureq::Agent,
    homeserver: String,
    authorization: Option<String>,
}

impl Client {
    /// A client of the homeserver at `homeserver`, its client API's base
    /// URL, each call bounded by `within` whole.
    pub fn new(homeserver: &str, token: Option<&str>, within: Duration) -> Self {
        // rustls marks its ring provider deprecated for lacking post-quantum
        // key exchange; ring is kept because its build needs only a C
        // compiler, under Cargo and under the base's Nix alike.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(within))
            .http_status_as_error(false)
            .tls_config(tls)
            .build()
            .new_agent();
        Self {
            agent,
            homeserver: homeserver.trim_end_matches('/').to_owned(),
            authorization: token.map(|token| format!("Bearer {token}")),
        }
    }
}

/// The ways a call is made: a JSON body posted or put, a query, or a
/// file's bytes posted as they are, of the media type named.
pub trait Calling {
    fn post(&self, path: &str, body: &Value) -> Result<Value, Failure>;
    fn put(&self, path: &str, body: &Value) -> Result<Value, Failure>;
    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Failure>;
    fn upload(&self, path: &str, media_type: &str, bytes: &[u8]) -> Result<Value, Failure>;
}

impl Calling for Client {
    fn post(&self, path: &str, body: &Value) -> Result<Value, Failure> {
        let request = self
            .agent
            .post(format!("{}{path}", self.homeserver))
            .content_type("application/json");
        let request = match &self.authorization {
            Some(authorization) => request.header("Authorization", authorization),
            None => request,
        };
        request.send(body.to_string()).json()
    }

    fn put(&self, path: &str, body: &Value) -> Result<Value, Failure> {
        let request = self
            .agent
            .put(format!("{}{path}", self.homeserver))
            .content_type("application/json");
        let request = match &self.authorization {
            Some(authorization) => request.header("Authorization", authorization),
            None => request,
        };
        request.send(body.to_string()).json()
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Failure> {
        let request = self.agent.get(format!("{}{path}", self.homeserver));
        let request = match &self.authorization {
            Some(authorization) => request.header("Authorization", authorization),
            None => request,
        };
        request
            .query_pairs(query.iter().map(|(key, value)| (*key, value.as_str())))
            .call()
            .json()
    }

    fn upload(&self, path: &str, media_type: &str, bytes: &[u8]) -> Result<Value, Failure> {
        let request = self
            .agent
            .post(format!("{}{path}", self.homeserver))
            .content_type(media_type);
        let request = match &self.authorization {
            Some(authorization) => request.header("Authorization", authorization),
            None => request,
        };
        request.send(bytes).json()
    }
}

/// A call's answer read as the homeserver's JSON, or the failure it was.
pub trait Answering {
    fn json(self) -> Result<Value, Failure>;
}

impl Answering for Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    fn json(self) -> Result<Value, Failure> {
        let mut response =
            self.map_err(|error| Failure::Unreached(Diagnostic(error.to_string())))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| Failure::Unreached(Diagnostic(error.to_string())))?;
        if !(200..300).contains(&status) {
            let error_code = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|body| body.get("errcode")?.as_str().map(str::to_owned))
                .unwrap_or_default();
            return Err(Failure::Refused(Refused_Data {
                http_status: HttpStatus(i64::from(status)),
                error_code: ErrorCode(error_code),
            }));
        }
        serde_json::from_str(&text)
            .map_err(|error| Failure::Unintelligible(Diagnostic(error.to_string())))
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

/// A path segment, every byte but the unreserved ones escaped: a room's id
/// carries `!` and `:`.
pub trait Escaping {
    fn escaped(&self) -> String;
}

impl Escaping for str {
    fn escaped(&self) -> String {
        self.bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(byte).to_string()
                }
                byte => format!("%{byte:02X}"),
            })
            .collect()
    }
}

/// A transaction id no other call of any run shares: the time, the process
/// and a count within it.
pub struct Transaction;

static TRANSACTIONS: AtomicU64 = AtomicU64::new(0);

impl Transaction {
    pub fn fresh() -> String {
        let nanoseconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        format!(
            "communication.{nanoseconds}.{}.{}",
            std::process::id(),
            TRANSACTIONS.fetch_add(1, Ordering::Relaxed)
        )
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
                "timeline": { "types": ["m.room.message"], "limit": 100 },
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
}

/// What a sync answered for one room: its messages, and how far the room is
/// heard after it.
pub trait Syncing {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Message>, Batch), Failure>;
}

impl Syncing for Value {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Message>, Batch), Failure> {
        let batch = Batch(self.field("next_batch")?);
        let messages = self
            .pointer("/rooms/join")
            .and_then(|joined| joined.get(&room.0))
            .and_then(|joined| joined.pointer("/timeline/events"))
            .and_then(Value::as_array)
            .map(|events| events.iter().filter_map(Value::message).collect())
            .unwrap_or_default();
        Ok((messages, batch))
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
        Some(Edit {
            original: EventId(relation.get("event_id")?.as_str()?.to_owned()),
            user_id: UserId(self.get("sender")?.as_str()?.to_owned()),
            text: Text(content.pointer("/m.new_content/body")?.as_str()?.to_owned()),
        })
    }
}

/// An edit placed where the message it edits was: the message is read from
/// the homeserver, and an edit of a message someone else wrote is no edit.
/// What cannot be read is reported, and the edit is not heard.
pub trait Resolving {
    fn resolved(&self, client: &impl Calling, room: &RoomId) -> Option<Words>;
}

impl Resolving for Edit {
    fn resolved(&self, client: &impl Calling, room: &RoomId) -> Option<Words> {
        let original = match client.get(
            &format!(
                "/_matrix/client/v3/rooms/{}/event/{}",
                room.0.escaped(),
                self.original.0.escaped()
            ),
            &[],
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
        let Some(written) = original.words() else {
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
                    Place::InThread(EventId(relation.get("event_id")?.as_str()?.to_owned())),
                    body.to_owned(),
                ),
                Some(_) => return None,
                None => match relation.pointer("/m.in_reply_to/event_id") {
                    Some(replied) => (
                        Place::Replying(EventId(replied.as_str()?.to_owned())),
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
        })
    }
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
