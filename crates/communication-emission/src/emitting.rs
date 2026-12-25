//! Each emission of the Communication Nexus, carried into the world by its
//! translator: the account read with the secret reader and signed in, with
//! its password or with an access token of it, the private chat opened, a
//! chart drawn by the renderer and put on the homeserver, a thing
//! communicated posted as a thread root, a picture posted, a file read, a
//! picture it names put on the homeserver and its parts posted in its
//! thread, the room listened to, and his words delivered through the Flow
//! program. Each program is one `ProcessCall` within the emission's bounds;
//! each Matrix call is one run of the Matrix client. The password and the
//! access token are never written: not in an argument, not in a failure,
//! not in a log.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use meta_signal_communication_nexus::{Credential, Device, Entry};
use nexus::Unobserved;
use serde_json::{Value, json};
use signal_communication_nexus::{Diagnostic, EventId, Failure, FilePath, Text, UserId};
use std::io::Read;
use std::path::PathBuf;
use translator_contract::{Emittable, StandardInput, Timeout};

use crate::calling::{
    Calling as _, EndingReading as _, LastWord as _, MatrixCalling as _, Request, Returning as _,
    Verb, Waiting as _,
};
use crate::matrix::{
    Fielded as _, Filtering as _, InSession, Message, PostEventReading as _, Resolving as _,
    RoomMessage, Surveyable as _, Syncing as _,
};
use crate::picturing::Png;
use crate::texting::{FlowRequest as _, MessageContent as _};
use crate::{
    AccessToken, ContentUri, Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Emission,
    Extend_Data, Extending_Data, FetchPicture_Data, Hearing_Data, Hearing_Data_Heard_Data, Height,
    Homeserver, Listen_Data, Load_Data, Loading_Data, OpenRoom_Data, Opening_Data, Outcome,
    Picture, PictureFetching_Data, Post_Data, PostReading_Data, Posting_Data, ReadPost_Data,
    RoomId, Session, Show_Data, Showing_Data, SignIn_Data, Signing_Data, Size, Survey_Data,
    Surveying_Data, Upload_Data, Uploading_Data, Width, Writing,
};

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

/// The secret reader run on the credential entry, within the call's bounds.
pub struct SecretReading<'reading> {
    pub reader: &'reading str,
    pub entry: &'reading str,
    pub timeout: &'reading Timeout,
}

pub trait Reading {
    /// One field, read with `<reader> show -o <entry>` for the first line and
    /// `<reader> show <entry> <field>` for the others. A failure names the
    /// field and the reader's exit alone; nothing it printed is kept.
    fn read(&self, field: Field) -> Result<String, Failure>;
}

impl Reading for SecretReading<'_> {
    fn read(&self, field: Field) -> Result<String, Failure> {
        let arguments = match field {
            Field::Password | Field::AccessToken => {
                vec!["show".into(), "-o".into(), self.entry.into()]
            }
            Field::Login | Field::Homeserver => {
                vec!["show".into(), self.entry.into(), field.name().into()]
            }
        };
        let unread = |what: String| {
            Failure::Unread(Diagnostic(format!(
                "the secret reader {what} reading the {}",
                field.name()
            )))
        };
        let returned = self
            .reader
            .call(arguments, StandardInput::Null, self.timeout)
            .returned()
            .map_err(|diagnostic| unread(diagnostic.0))?;
        if !returned.ending.succeeded() {
            return Err(unread(format!(
                "ended with {}",
                returned.ending.description()
            )));
        }
        let text = returned.standard_output.0;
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
    /// The entry read within the call's bounds.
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
            timeout: &self.timeout,
        }
    }

    fn with_password(&self, reading: &SecretReading) -> Result<Session, Failure> {
        let password = reading.read(Field::Password)?;
        let login = reading.read(Field::Login)?;
        let homeserver = reading.read(Field::Homeserver)?;
        let homeserver = homeserver.trim_end_matches('/').to_owned();
        let answer = self.matrix_client.matrix(
            Verb::Login,
            Request(json!({
                "homeserver": homeserver,
                "user": login,
                "password": password,
                "device_id": self.device.0,
                "initial_device_display_name": self.device.0,
            })),
            &self.timeout,
        );
        drop(password);
        let answer = answer?;
        Ok(Session {
            homeserver: Homeserver(homeserver),
            user_id: UserId(answer.field("user_id").unwrap_or(login)),
            access_token: AccessToken(answer.field("access_token")?),
            device: answer
                .field("device_id")
                .map(Device)
                .unwrap_or_else(|_| self.device.clone()),
        })
    }

    fn with_access_token(&self, reading: &SecretReading) -> Result<Session, Failure> {
        let token = reading.read(Field::AccessToken)?;
        let homeserver = reading.read(Field::Homeserver)?;
        let homeserver = homeserver.trim_end_matches('/').to_owned();
        let answer = self.matrix_client.matrix(
            Verb::Whoami,
            Request(json!({
                "session": { "homeserver": homeserver, "access_token": token },
            })),
            &self.timeout,
        )?;
        Ok(Session {
            homeserver: Homeserver(homeserver),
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

impl Emittable for SignIn_Data {
    type Outcome = Signing_Data;

    fn emit(&self) -> Result<Signing_Data, Unobserved> {
        let signed_in = match &self.credential {
            Credential::Password(entry) => self.with_password(&self.reading(entry)),
            Credential::AccessToken(entry) => self.with_access_token(&self.reading(entry)),
        };
        Ok(match signed_in {
            Ok(session) => Signing_Data::Session(session),
            Err(failure) => Signing_Data::Failure(failure),
        })
    }
}

/// An emission's calls in its session, each within its bounds.
trait Sessioned {
    fn in_session(&self) -> InSession<'_>;
}

macro_rules! sessioned {
    ($($emission:ty),*) => {$(
        impl Sessioned for $emission {
            fn in_session(&self) -> InSession<'_> {
                InSession {
                    client: &self.matrix_client,
                    session: &self.session,
                    timeout: self.timeout,
                }
            }
        }
    )*};
}

sessioned!(
    OpenRoom_Data,
    Survey_Data,
    Draw_Data,
    Post_Data,
    Show_Data,
    Listen_Data,
    Upload_Data,
    Extend_Data,
    ReadPost_Data,
    FetchPicture_Data
);

impl Emittable for OpenRoom_Data {
    type Outcome = Opening_Data;

    fn emit(&self) -> Result<Opening_Data, Unobserved> {
        let opened = self
            .in_session()
            .call(
                Verb::CreateRoom,
                json!({
                    "request": {
                        "preset": "trusted_private_chat",
                        "is_direct": true,
                        "invite": [self.living.0],
                    }
                }),
            )
            .and_then(|answer| answer.field("room_id"));
        Ok(match opened {
            Ok(room_id) => Opening_Data::RoomId(RoomId(room_id)),
            Err(failure) => Opening_Data::Failure(failure),
        })
    }
}

/// Who can read the room, from its whole state: the Nexus judges it.
impl Emittable for Survey_Data {
    type Outcome = Surveying_Data;

    fn emit(&self) -> Result<Surveying_Data, Unobserved> {
        let surveyed = self
            .in_session()
            .call(Verb::State, json!({ "room_id": self.room_id.0 }))
            .and_then(|state| state.audience(&self.session.user_id));
        Ok(match surveyed {
            Ok(audience) => Surveying_Data::Audience(audience),
            Err(failure) => Surveying_Data::Failure(failure),
        })
    }
}

/// What a session does with the homeserver for every post and picture: a
/// room message sent, and a PNG put on the homeserver.
trait Sending {
    /// The event a room message was sent as.
    fn sent(&self, room_id: &RoomId, content: Value) -> Result<EventId, Failure>;

    /// The picture a PNG is on the homeserver.
    fn uploaded(&self, png: Png) -> Result<Picture, Failure>;
}

impl Sending for InSession<'_> {
    fn sent(&self, room_id: &RoomId, content: Value) -> Result<EventId, Failure> {
        self.call(
            Verb::Send,
            json!({
                "room_id": room_id.0,
                "event_type": RoomMessage::TYPE,
                "content": content,
            }),
        )
        .and_then(|answer| answer.field("event_id"))
        .map(EventId)
    }

    fn uploaded(&self, png: Png) -> Result<Picture, Failure> {
        let content_uri = self
            .call(
                Verb::Upload,
                json!({
                    "media_type": Png::MIME_TYPE,
                    "bytes": STANDARD.encode(png.bytes()),
                }),
            )?
            .field("content_uri")?;
        Ok(Picture {
            content_uri: ContentUri(content_uri),
            width: Width(i64::from(png.width())),
            height: Height(i64::from(png.height())),
            size: Size(i64::try_from(png.bytes().len()).unwrap_or(i64::MAX)),
        })
    }
}

impl Emittable for Post_Data {
    type Outcome = Posting_Data;

    fn emit(&self) -> Result<Posting_Data, Unobserved> {
        Ok(
            match self.in_session().sent(&self.room_id, self.content()) {
                Ok(event_id) => Posting_Data::EventId(event_id),
                Err(failure) => Posting_Data::Failure(failure),
            },
        )
    }
}

/// A part of a file posted inside its thread, after the one before it.
impl Emittable for Extend_Data {
    type Outcome = Extending_Data;

    fn emit(&self) -> Result<Extending_Data, Unobserved> {
        Ok(
            match self.in_session().sent(&self.room_id, self.content()) {
                Ok(event_id) => Extending_Data::EventId(event_id),
                Err(failure) => Extending_Data::Failure(failure),
            },
        )
    }
}

/// A file's text, read as the translator's own user, which is the Nexus's.
impl Emittable for Load_Data {
    type Outcome = Loading_Data;

    fn emit(&self) -> Result<Loading_Data, Unobserved> {
        Ok(match std::fs::read_to_string(&self.file_path.0) {
            Ok(text) => Loading_Data::Text(Text(text)),
            Err(error) => Loading_Data::Unloaded(Diagnostic(format!(
                "{} could not be read as text: {error}",
                self.file_path.0
            ))),
        })
    }
}

/// A picture a file names, read and put on the homeserver: a PNG alone.
impl Emittable for Upload_Data {
    type Outcome = Uploading_Data;

    fn emit(&self) -> Result<Uploading_Data, Unobserved> {
        let unloaded = |what: String| {
            Uploading_Data::Unloaded(Diagnostic(format!("{} {what}", self.file_path.0)))
        };
        let bytes = match std::fs::read(&self.file_path.0) {
            Ok(bytes) => bytes,
            Err(error) => return Ok(unloaded(format!("could not be read: {error}"))),
        };
        let png = match Png::try_from(bytes) {
            Ok(png) => png,
            Err(refusal) => return Ok(unloaded(format!("is not a PNG: {refusal}"))),
        };
        Ok(match self.in_session().uploaded(png) {
            Ok(picture) => Uploading_Data::Picture(picture),
            Err(failure) => Uploading_Data::Failure(failure),
        })
    }
}

/// A chart drawn by the renderer program, the chart on its standard input
/// and the picture in a file made by the translator for this call.
trait Rendering {
    fn drawn(&self) -> Result<Png, Failure>;
}

impl Rendering for Draw_Data {
    fn drawn(&self) -> Result<Png, Failure> {
        let unrendered = |what: String| Failure::Unrendered(Diagnostic(what));
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| unrendered("the user runtime directory is not set".into()))?;
        let directory = tempfile::tempdir_in(runtime).map_err(|error| {
            unrendered(format!("the picture directory could not be made: {error}"))
        })?;
        let mut picture = tempfile::NamedTempFile::new_in(directory.path())
            .map_err(|error| unrendered(format!("the picture file could not be made: {error}")))?;
        let output = picture
            .path()
            .to_str()
            .ok_or_else(|| unrendered("the picture path is not text".into()))?;
        let arguments = self
            .renderer
            .argument_vector
            .iter()
            .map(|argument| argument.0.clone())
            .chain(std::iter::once(output.to_owned()))
            .collect();
        let returned = self
            .renderer
            .program
            .0
            .call(
                arguments,
                StandardInput::Text(self.chart.0.clone()),
                &self.timeout,
            )
            .returned()
            .map_err(|diagnostic| unrendered(format!("the renderer {}", diagnostic.0)))?;
        if !returned.ending.succeeded() {
            return Err(unrendered(format!(
                "the renderer ended with {}: {}",
                returned.ending.description(),
                returned.standard_error.0.last_word()
            )));
        }
        let mut bytes = Vec::new();
        picture
            .read_to_end(&mut bytes)
            .map_err(|error| unrendered(format!("the picture file could not be read: {error}")))?;
        Png::try_from(bytes)
            .map_err(|refusal| unrendered(format!("the renderer's file is not a PNG: {refusal}")))
    }
}

impl Emittable for Draw_Data {
    type Outcome = Drawing_Data;

    fn emit(&self) -> Result<Drawing_Data, Unobserved> {
        Ok(
            match self.drawn().and_then(|png| self.in_session().uploaded(png)) {
                Ok(picture) => Drawing_Data::Picture(picture),
                Err(failure) => Drawing_Data::Failure(failure),
            },
        )
    }
}

/// A picture posted as an image with its caption: Matrix reads the body as
/// a caption when the file name differs from it.
impl Emittable for Show_Data {
    type Outcome = Showing_Data;

    fn emit(&self) -> Result<Showing_Data, Unobserved> {
        Ok(
            match self.in_session().sent(&self.room_id, self.content()) {
                Ok(event_id) => Showing_Data::EventId(event_id),
                Err(failure) => Showing_Data::Failure(failure),
            },
        )
    }
}

/// A listen waits on the homeserver for `Listening` seconds, and the call
/// may take its bounds beyond them. Each edit it hears is resolved by a
/// call of its own, within the bounds alone.
impl Emittable for Listen_Data {
    type Outcome = Hearing_Data;

    fn emit(&self) -> Result<Hearing_Data, Unobserved> {
        let listening = self
            .listening
            .0
            .saturating_mul(Listen_Data::MILLISECONDS_IN_A_SECOND);
        let mut request = json!({
            "filter": self.room_id.filter(),
            "timeout_ms": listening,
        });
        if let Some(batch) = &self.batch_option {
            request["since"] = Value::String(batch.0.clone());
        }
        let matrix = self.in_session();
        let listened = InSession {
            timeout: self.timeout.beyond(listening),
            ..self.in_session()
        };
        let heard = match listened.call(Verb::Sync, request) {
            Ok(answer) => {
                // A limited incremental result can omit events. Neither this
                // timeline nor its next batch is a continuation of the kept cut.
                let limited = answer
                    .pointer("/rooms/join")
                    .and_then(|rooms| rooms.get(&self.room_id.0))
                    .and_then(|room| room.pointer("/timeline/limited"))
                    .and_then(Value::as_bool);
                if self.batch_option.is_some() && limited == Some(true) {
                    return Ok(Hearing_Data::TimelineLimited);
                }
                answer.heard(&self.room_id)
            }
            Err(failure) => Err(failure),
        };
        Ok(match heard {
            Ok((messages, batch)) => Hearing_Data::Heard(Hearing_Data_Heard_Data {
                words_vector: messages
                    .into_iter()
                    .filter_map(|message| match message {
                        Message::Written(words) => Some(words),
                        Message::Edit(edit) => edit.resolved(&matrix, &self.room_id),
                    })
                    .collect(),
                batch,
            }),
            Err(failure) => Hearing_Data::Failure(failure),
        })
    }
}

impl Listen_Data {
    /// A listen is set in seconds; the homeserver waits in milliseconds.
    const MILLISECONDS_IN_A_SECOND: i64 = 1000;
}

/// His words reach the thread through the Flow program, run with the one
/// request; Flow's admission, `SendAccepted` or `Sent`, is the delivery.
impl Emittable for Deliver_Data {
    type Outcome = Delivering_Data;

    fn emit(&self) -> Result<Delivering_Data, Unobserved> {
        let flow = &self.located_flow;
        let returned = match flow
            .program
            .0
            .call(
                vec![
                    format!("{}={}", flow.flow_socket_variable.0, flow.flow_socket.0),
                    flow.flow_program.0.clone(),
                    self.flow_request(),
                ],
                StandardInput::Null,
                &self.timeout,
            )
            .returned()
        {
            Ok(returned) => returned,
            Err(diagnostic) => {
                return Ok(Delivering_Data::Undelivered(Diagnostic(format!(
                    "the Flow program {}",
                    diagnostic.0
                ))));
            }
        };
        let answer = returned.standard_output.0.trim().to_owned();
        if returned.ending.succeeded()
            && (answer.starts_with("SendAccepted") || answer.starts_with("Sent"))
        {
            return Ok(Delivering_Data::Delivered);
        }
        let complaint = returned.standard_error.0.trim().to_owned();
        let told = [answer, complaint]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(Delivering_Data::Undelivered(Diagnostic(
            if told.is_empty() {
                format!(
                    "the Flow program ended with {}",
                    returned.ending.description()
                )
            } else {
                told
            },
        )))
    }
}

/// Read a posted event from Matrix, separate from the send response.
impl Emittable for ReadPost_Data {
    type Outcome = PostReading_Data;

    fn emit(&self) -> Result<PostReading_Data, Unobserved> {
        Ok(
            match self.in_session().call(
                Verb::Event,
                json!({
                    "room_id": self.room_id.0,
                    "event_id": self.event_id.0,
                }),
            ) {
                Ok(event) if event.matches_post(self) => PostReading_Data::ReadBack,
                Ok(_) => PostReading_Data::Different,
                Err(failure) => PostReading_Data::Failure(failure),
            },
        )
    }
}

/// Ask the Matrix client to save the picture, with bytes and any
/// attachment keys confined to that process. Only a path or a plain reason returns.
impl Emittable for FetchPicture_Data {
    type Outcome = PictureFetching_Data;

    fn emit(&self) -> Result<PictureFetching_Data, Unobserved> {
        let answer = self.in_session().call(
            Verb::FetchPicture,
            json!({
                "room_id": self.room_id.0,
                "source_event_id": self.incoming_picture.event_id.0,
                "original_event_id": self.event_id.0,
                "sender": self.living.0,
                "edited": self.writing == Writing::Edited,
                "directory": self.media_storage.media_directory.0,
                "max_bytes": self.media_storage.media_limit.0,
            }),
        );
        if let Ok(answer) = answer {
            if let Some(path) = answer.get("path").and_then(Value::as_str) {
                return Ok(PictureFetching_Data::FilePath(FilePath(path.to_owned())));
            }
            if let Some(reason) = answer.get("reason").and_then(Value::as_str) {
                return Ok(PictureFetching_Data::Unavailable(Diagnostic(
                    reason.to_owned(),
                )));
            }
        }
        Ok(PictureFetching_Data::Unavailable(Diagnostic(
            "the attachment could not be read".into(),
        )))
    }
}

/// Each emission is one typed value; this is the one place that turns it
/// into its call, and the call's outcome into the value sent back.
impl Emittable for Emission {
    type Outcome = Outcome;

    fn emit(&self) -> Result<Outcome, Unobserved> {
        match self {
            Emission::SignIn(signing) => signing.emit().map(Outcome::Signing),
            Emission::OpenRoom(opening) => opening.emit().map(Outcome::Opening),
            Emission::Survey(surveying) => surveying.emit().map(Outcome::Surveying),
            Emission::Draw(drawing) => drawing.emit().map(Outcome::Drawing),
            Emission::Post(posting) => posting.emit().map(Outcome::Posting),
            Emission::Show(showing) => showing.emit().map(Outcome::Showing),
            Emission::Listen(listening) => listening.emit().map(Outcome::Hearing),
            Emission::Deliver(delivering) => delivering.emit().map(Outcome::Delivering),
            Emission::Load(loading) => loading.emit().map(Outcome::Loading),
            Emission::Upload(uploading) => uploading.emit().map(Outcome::Uploading),
            Emission::Extend(extending) => extending.emit().map(Outcome::Extending),
            Emission::ReadPost(reading) => reading.emit().map(Outcome::PostReading),
            Emission::FetchPicture(fetching) => fetching.emit().map(Outcome::PictureFetching),
        }
    }
}
