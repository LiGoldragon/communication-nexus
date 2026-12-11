//! Each emission of the Communication Nexus, carried into the world by its
//! translator process: the account read with the secret reader and signed
//! in, with its password or with an access token of it, the private chat
//! opened, a chart drawn by the renderer and put on the homeserver, a thing
//! communicated posted as a thread root, a picture posted, the room
//! listened to, and his words delivered through the Flow program. The
//! password and the access token are never written: not in a failure, not
//! in a log.

use std::process::Command;

use communication_nexus::emission::{
    AccessToken, ContentUri, Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Emittable,
    Hearing_Data, Hearing_Data_Heard_Data, Height, Homeserver, Listen_Data, OpenRoom_Data,
    Opening_Data, Picture, Post_Data, Posting_Data, RoomId, Session, Show_Data, Showing_Data,
    SignIn_Data, Signing_Data, Size, Survey_Data, Surveying_Data, Width,
};
use meta_signal_communication_nexus::{Credential, Device, Entry};
use serde_json::json;
use signal_communication_nexus::{Diagnostic, EventId, Failure, UserId};

use crate::matrix::{
    Calling as _, Client, Escaping as _, Fielded as _, Filtering as _, Surveyable as _,
    Syncing as _, Transaction,
};
use crate::picturing::Png;
use crate::rendering::LastWord as _;
use crate::running::{Run, Running as _, Seconds as _, StandardInput};
use crate::texting::{FlowRequest as _, PostBody as _};
use crate::translating::CommunicationTranslator;

/// One field of the credential entry: the password or the access token on
/// its first line, the Matrix user id in `login`, the homeserver's URL in
/// `homeserver`.
#[derive(Clone, Copy)]
pub enum Field {
    Password,
    AccessToken,
    Login,
    Homeserver,
}

impl Field {
    fn name(self) -> &'static str {
        match self {
            Field::Password => "password",
            Field::AccessToken => "access token",
            Field::Login => "login",
            Field::Homeserver => "homeserver",
        }
    }
}

/// The secret reader run on the credential entry.
pub struct SecretReading<'reading> {
    pub reader: &'reading str,
    pub entry: &'reading str,
    pub within: std::time::Duration,
}

pub trait Reading {
    /// One field, read with `<reader> show -o <entry>` for the first line and
    /// `<reader> show <entry> <field>` for the others. A failure names the
    /// field and the reader's exit alone; nothing it printed is kept.
    fn read(&self, field: Field) -> Result<String, Failure>;
}

impl Reading for SecretReading<'_> {
    fn read(&self, field: Field) -> Result<String, Failure> {
        let mut command = Command::new(self.reader);
        match field {
            Field::Password | Field::AccessToken => command.args(["show", "-o", self.entry]),
            Field::Login | Field::Homeserver => command.args(["show", self.entry, field.name()]),
        };
        let unread = |what: String| {
            Failure::Unread(Diagnostic(format!(
                "the secret reader {what} reading the {}",
                field.name()
            )))
        };
        let output = match command.run_within(StandardInput::Nothing, self.within) {
            Run::Finished(output) => output,
            Run::Overdue => return Err(unread("did not finish in time".into())),
            Run::Unstarted(error) => return Err(unread(format!("could not be started ({error})"))),
        };
        if !output.status.success() {
            return Err(unread(format!("ended with {}", output.status)));
        }
        let text = String::from_utf8(output.stdout)
            .map_err(|_| unread("answered what is not UTF-8".into()))?;
        let value = match field {
            Field::Password | Field::AccessToken => {
                text.lines().next().unwrap_or_default().to_owned()
            }
            Field::Login | Field::Homeserver => text.trim().to_owned(),
        };
        if value.is_empty() {
            return Err(unread("answered nothing".into()));
        }
        Ok(value)
    }
}

/// The account signed in by the secret its entry keeps.
trait SigningIn {
    /// The entry read within the call timeout.
    fn reading<'reading>(&'reading self, entry: &'reading Entry) -> SecretReading<'reading>;

    /// The Matrix login with the password, which gives the Nexus's own
    /// device a token.
    fn with_password(&self, reading: &SecretReading) -> Result<Session, Failure>;

    /// The access token as it is kept: the homeserver names the account
    /// and the device it belongs to.
    fn with_access_token(&self, reading: &SecretReading) -> Result<Session, Failure>;
}

impl SigningIn for SignIn_Data {
    fn reading<'reading>(&'reading self, entry: &'reading Entry) -> SecretReading<'reading> {
        SecretReading {
            reader: &self.secret_reader.0,
            entry: &entry.0,
            within: self.call_timeout.0.seconds(),
        }
    }

    fn with_password(&self, reading: &SecretReading) -> Result<Session, Failure> {
        let password = reading.read(Field::Password)?;
        let login = reading.read(Field::Login)?;
        let homeserver = reading.read(Field::Homeserver)?;
        let answer = Client::new(&homeserver, None, reading.within).post(
            "/_matrix/client/v3/login",
            &json!({
                "type": "m.login.password",
                "identifier": { "type": "m.id.user", "user": login },
                "password": password,
                "device_id": self.device.0,
                "initial_device_display_name": self.device.0,
            }),
        );
        drop(password);
        let answer = answer?;
        Ok(Session {
            homeserver: Homeserver(homeserver.trim_end_matches('/').to_owned()),
            user_id: UserId(answer.field("user_id").unwrap_or(login)),
            access_token: AccessToken(answer.field("access_token")?),
            device: self.device.clone(),
        })
    }

    fn with_access_token(&self, reading: &SecretReading) -> Result<Session, Failure> {
        let token = reading.read(Field::AccessToken)?;
        let homeserver = reading.read(Field::Homeserver)?;
        let answer = Client::new(&homeserver, Some(&token), reading.within)
            .get("/_matrix/client/v3/account/whoami", &[])?;
        Ok(Session {
            homeserver: Homeserver(homeserver.trim_end_matches('/').to_owned()),
            user_id: UserId(answer.field("user_id")?),
            // The token's own device; a token the homeserver names no
            // device for keeps the configured name.
            device: answer
                .field("device_id")
                .map(Device)
                .unwrap_or_else(|_| self.device.clone()),
            access_token: AccessToken(token),
        })
    }
}

impl Emittable<CommunicationTranslator> for SignIn_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Signing_Data {
        let signed_in = match &self.credential {
            Credential::Password(entry) => self.with_password(&self.reading(entry)),
            Credential::AccessToken(entry) => self.with_access_token(&self.reading(entry)),
        };
        match signed_in {
            Ok(session) => Signing_Data::SignedIn(session),
            Err(failure) => Signing_Data::Unsigned(failure),
        }
    }
}

/// A client of the session's homeserver, with its token.
trait Sessioned {
    fn client(&self, within: std::time::Duration) -> Client;
}

impl Sessioned for Session {
    fn client(&self, within: std::time::Duration) -> Client {
        Client::new(&self.homeserver.0, Some(&self.access_token.0), within)
    }
}

impl Emittable<CommunicationTranslator> for OpenRoom_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Opening_Data {
        let opened = self
            .session
            .client(self.call_timeout.0.seconds())
            .post(
                "/_matrix/client/v3/createRoom",
                &json!({
                    "preset": "trusted_private_chat",
                    "is_direct": true,
                    "invite": [self.living.0],
                }),
            )
            .and_then(|answer| answer.field("room_id"));
        match opened {
            Ok(room_id) => Opening_Data::Opened(RoomId(room_id)),
            Err(failure) => Opening_Data::Unopened(failure),
        }
    }
}

/// Who can read the room, from its whole state: the Nexus judges it.
impl Emittable<CommunicationTranslator> for Survey_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Surveying_Data {
        let surveyed = self
            .session
            .client(self.call_timeout.0.seconds())
            .get(
                &format!(
                    "/_matrix/client/v3/rooms/{}/state",
                    self.room_id.0.escaped()
                ),
                &[],
            )
            .and_then(|state| state.audience(&self.session.user_id));
        match surveyed {
            Ok(audience) => Surveying_Data::Surveyed(audience),
            Err(failure) => Surveying_Data::Unsurveyed(failure),
        }
    }
}

impl Emittable<CommunicationTranslator> for Post_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Posting_Data {
        let posted = self
            .session
            .client(self.call_timeout.0.seconds())
            .put(
                &format!(
                    "/_matrix/client/v3/rooms/{}/send/m.room.message/{}",
                    self.room_id.0.escaped(),
                    Transaction::fresh().escaped()
                ),
                &json!({
                    "msgtype": "m.text",
                    "body": self.body(),
                    "format": "org.matrix.custom.html",
                    "formatted_body": self.formatted_body(),
                    "m.mentions": { "user_ids": [self.living.0] },
                }),
            )
            .and_then(|answer| answer.field("event_id"));
        match posted {
            Ok(event_id) => Posting_Data::Posted(EventId(event_id)),
            Err(failure) => Posting_Data::Unposted(failure),
        }
    }
}

/// A chart drawn by the renderer program, the chart on its standard input
/// and a PNG on its standard output, then put on the homeserver.
trait Rendering {
    fn drawn(&self) -> Result<Png, Failure>;
    fn uploaded(&self, png: Png) -> Result<Picture, Failure>;
}

impl Rendering for Draw_Data {
    fn drawn(&self) -> Result<Png, Failure> {
        let within = self.call_timeout.0.seconds();
        let unrendered = |what: String| Failure::Unrendered(Diagnostic(what));
        let output = match Command::new(&self.renderer.program.0)
            .args(
                self.renderer
                    .argument_vector
                    .iter()
                    .map(|argument| &argument.0),
            )
            .run_within(
                StandardInput::Bytes(self.chart.0.clone().into_bytes()),
                within,
            ) {
            Run::Finished(output) => output,
            Run::Overdue => {
                return Err(unrendered(format!(
                    "the renderer did not finish within {} seconds",
                    within.as_secs()
                )));
            }
            Run::Unstarted(error) => {
                return Err(unrendered(format!(
                    "the renderer could not be started: {error}"
                )));
            }
        };
        if !output.status.success() {
            return Err(unrendered(format!(
                "the renderer ended with {}: {}",
                output.status,
                output.stderr.last_word()
            )));
        }
        Png::try_from(output.stdout)
            .map_err(|refusal| unrendered(format!("the renderer's output is not a PNG: {refusal}")))
    }

    fn uploaded(&self, png: Png) -> Result<Picture, Failure> {
        let content_uri = self
            .session
            .client(self.call_timeout.0.seconds())
            .upload("/_matrix/media/v3/upload", Png::MIME_TYPE, png.bytes())?
            .field("content_uri")?;
        Ok(Picture {
            content_uri: ContentUri(content_uri),
            width: Width(i64::from(png.width())),
            height: Height(i64::from(png.height())),
            size: Size(i64::try_from(png.bytes().len()).unwrap_or(i64::MAX)),
        })
    }
}

impl Emittable<CommunicationTranslator> for Draw_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Drawing_Data {
        match self.drawn().and_then(|png| self.uploaded(png)) {
            Ok(picture) => Drawing_Data::Drawn(picture),
            Err(failure) => Drawing_Data::Undrawn(failure),
        }
    }
}

/// A picture posted as an image whose caption is the subject: Matrix reads
/// the body as a caption when the file name differs from it.
impl Emittable<CommunicationTranslator> for Show_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Showing_Data {
        let shown = self
            .session
            .client(self.call_timeout.0.seconds())
            .put(
                &format!(
                    "/_matrix/client/v3/rooms/{}/send/m.room.message/{}",
                    self.room_id.0.escaped(),
                    Transaction::fresh().escaped()
                ),
                &json!({
                    "msgtype": "m.image",
                    "body": self.subject.0,
                    "filename": format!("{}.{}", self.subject.0, Png::EXTENSION),
                    "url": self.picture.content_uri.0,
                    "info": {
                        "mimetype": Png::MIME_TYPE,
                        "w": self.picture.width.0,
                        "h": self.picture.height.0,
                        "size": self.picture.size.0,
                    },
                    "m.mentions": {},
                }),
            )
            .and_then(|answer| answer.field("event_id"));
        match shown {
            Ok(event_id) => Showing_Data::Shown(EventId(event_id)),
            Err(failure) => Showing_Data::Unshown(failure),
        }
    }
}

/// A listen waits on the homeserver for `Listening` seconds, and the call
/// may take `CallTimeout` beyond them.
impl Emittable<CommunicationTranslator> for Listen_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Hearing_Data {
        let listening = self.listening.0.seconds();
        let mut query = vec![
            ("timeout", listening.as_millis().to_string()),
            ("filter", self.room_id.filter().to_string()),
        ];
        if let Some(batch) = &self.batch_option {
            query.push(("since", batch.0.clone()));
        }
        let heard = self
            .session
            .client(listening + self.call_timeout.0.seconds())
            .get("/_matrix/client/v3/sync", &query)
            .and_then(|answer| answer.heard(&self.room_id));
        match heard {
            Ok((words_vector, batch)) => Hearing_Data::Heard(Hearing_Data_Heard_Data {
                words_vector,
                batch,
            }),
            Err(failure) => Hearing_Data::Unheard(failure),
        }
    }
}

/// His words reach the thread through the Flow program, run with the one
/// request; Flow's admission, `SendAccepted` or `Sent`, is the delivery.
impl Emittable<CommunicationTranslator> for Deliver_Data {
    fn emit(&self, _translator: &CommunicationTranslator) -> Delivering_Data {
        let within = self.call_timeout.0.seconds();
        let output = match Command::new(&self.flow_program.0)
            .arg(self.flow_request())
            .run_within(StandardInput::Nothing, within)
        {
            Run::Finished(output) => output,
            Run::Overdue => {
                return Delivering_Data::Undelivered(Diagnostic(format!(
                    "the Flow program did not finish within {} seconds",
                    within.as_secs()
                )));
            }
            Run::Unstarted(error) => {
                return Delivering_Data::Undelivered(Diagnostic(format!(
                    "the Flow program could not be started: {error}"
                )));
            }
        };
        let answer = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if output.status.success()
            && (answer.starts_with("SendAccepted") || answer.starts_with("Sent"))
        {
            return Delivering_Data::Delivered;
        }
        let complaint = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let told = [answer, complaint]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        Delivering_Data::Undelivered(Diagnostic(if told.is_empty() {
            format!("the Flow program ended with {}", output.status)
        } else {
            told
        }))
    }
}
