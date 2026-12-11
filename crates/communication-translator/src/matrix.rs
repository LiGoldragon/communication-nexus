//! Matrix's client-server API as the translator calls it: blocking HTTPS,
//! rustls with ring and the webpki roots, JSON both ways. A homeserver's
//! error is `Refused` with its status and its `errcode`; a homeserver that
//! cannot be reached is `Unreached`; an answer that cannot be read is
//! `Unintelligible`. The access token travels in the Authorization header
//! alone and is never written into a failure.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use communication_nexus::emission::{Batch, Place, RoomId, UserId, Words};
use serde_json::{Value, json};
use signal_communication_nexus::{
    Diagnostic, ErrorCode, EventId, Failure, HttpStatus, Refused_Data, Text,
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

/// What a sync answered for one room: its messages as words, and how far
/// the room is heard after it.
pub trait Syncing {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Words>, Batch), Failure>;
}

impl Syncing for Value {
    fn heard(&self, room: &RoomId) -> Result<(Vec<Words>, Batch), Failure> {
        let batch = Batch(self.field("next_batch")?);
        let words = self
            .pointer("/rooms/join")
            .and_then(|joined| joined.get(&room.0))
            .and_then(|joined| joined.pointer("/timeline/events"))
            .and_then(Value::as_array)
            .map(|events| events.iter().filter_map(Value::words).collect())
            .unwrap_or_default();
        Ok((words, batch))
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
