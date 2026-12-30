//! Each emission of the Communication Nexus, carried into the world by its
//! translator: the account read with the secret reader and signed in, with
//! its password or with an access token of it, the private chat opened, a
//! chart drawn by the renderer and put on the homeserver, a message posted,
//! a file read, a picture it names put on the homeserver, the room listened
//! to, and his words delivered through Flow. The password and the access
//! token are never written: not in an argument, not in a failure, not in a
//! log.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use meta_signal_communication_nexus::{Credential, Device, Entry};
use nexus::Unobserved;
use serde_json::{Value, json};
use signal_communication_nexus::{
    Diagnostic, DrawingFailure, EventId, FilePath, MatrixFailure, SavedFile, SecretField,
    SecretReading_Data, SigningFailure, Text, UserId,
};
use translator_contract::Emittable;
use translator_contract::{ProcessCallable as _, Timeout};

use crate::generated::programs::{
    IntakeSettings, MatrixCall, Mermaid, RenderCall, Request, SecretCall, Verb,
};
use crate::matrix::{
    Fielded as _, Filtering as _, Hearable as _, InSession, PostEventReading as _, RoomMessage,
    Surveyable as _, Syncing as _,
};
use crate::picturing::Png;
use crate::texting::MessageContent as _;
use crate::{
    AccessToken, Batch, ContentUri, Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data,
    Emission, FetchPicture_Data, From, GapRange, GapReading_Data, GapReading_Data_Read_Data,
    Hearing_Data, Hearing_Data_Gap_Data, Height, Homeserver, Listen_Data, Load_Data, Loading_Data,
    OpenRoom_Data, Opening_Data, Outcome, Picture, Post_Data, PostReading_Data, Posting_Data,
    ReadGap_Data, ReadPost_Data, RoomId, Session, SignIn_Data, Signing_Data, Size, Survey_Data,
    Surveying_Data, Timeline, Until, Upload_Data, Uploading_Data, Width,
};

/// The account signed in by the secret its entry keeps.
trait SigningIn {
    /// One field of the entry, read within the call's timeout.
    fn secret(&self, entry: &Entry, secret_field: SecretField) -> Result<String, SigningFailure>;

    /// The Matrix login with the password, which gives the Nexus's own
    /// device a token.
    fn with_password(&self, entry: &Entry) -> Result<Session, SigningFailure>;

    /// The access token as it is kept: the homeserver names the account
    /// and the device it belongs to.
    fn with_access_token(&self, entry: &Entry) -> Result<Session, SigningFailure>;

    /// One Matrix call made in no session.
    fn asked(&self, verb: Verb, request: Value) -> Result<Value, MatrixFailure>;
}

impl SigningIn for SignIn_Data {
    fn secret(&self, entry: &Entry, secret_field: SecretField) -> Result<String, SigningFailure> {
        SecretCall {
            entry: entry.clone(),
            secret_field: secret_field.clone(),
            timeout: self.timeout,
        }
        .run()
        .map_err(|secret_failure| {
            SigningFailure::SecretReading(SecretReading_Data {
                secret_field,
                secret_failure,
            })
        })
    }

    fn with_password(&self, entry: &Entry) -> Result<Session, SigningFailure> {
        let password = self.secret(entry, SecretField::Secret)?;
        let login = self.secret(entry, SecretField::Login)?;
        let homeserver = self.secret(entry, SecretField::Homeserver)?;
        self.asked(
            Verb::Login,
            json!({
                "homeserver": homeserver,
                "user": login,
                "password": password,
                "device_id": self.device.0,
                "initial_device_display_name": self.device.0,
            }),
        )
        .and_then(|answer| {
            Ok(Session {
                homeserver: Homeserver(homeserver),
                user_id: UserId(answer.field("user_id")?),
                access_token: AccessToken(answer.field("access_token")?),
                device: Device(answer.field("device_id")?),
            })
        })
        .map_err(SigningFailure::MatrixFailure)
    }

    fn with_access_token(&self, entry: &Entry) -> Result<Session, SigningFailure> {
        let token = self.secret(entry, SecretField::Secret)?;
        let homeserver = self.secret(entry, SecretField::Homeserver)?;
        self.asked(
            Verb::Whoami,
            json!({
                "session": { "homeserver": homeserver, "access_token": token },
            }),
        )
        .and_then(|answer| {
            Ok(Session {
                homeserver: Homeserver(homeserver),
                user_id: UserId(answer.field("user_id")?),
                device: Device(answer.field("device_id")?),
                access_token: AccessToken(token),
            })
        })
        .map_err(SigningFailure::MatrixFailure)
    }

    fn asked(&self, verb: Verb, request: Value) -> Result<Value, MatrixFailure> {
        MatrixCall {
            verb,
            request: Request(request.to_string()),
            timeout: self.timeout,
        }
        .run()
    }
}

impl Emittable for SignIn_Data {
    type Outcome = Signing_Data;

    fn emit(&self) -> Result<Signing_Data, Unobserved> {
        let signed_in = match &self.credential {
            Credential::Password(entry) => self.with_password(entry),
            Credential::AccessToken(entry) => self.with_access_token(entry),
        };
        Ok(match signed_in {
            Ok(session) => Signing_Data::Session(session),
            Err(failure) => Signing_Data::Failure(failure),
        })
    }
}

/// An emission's calls in its session, each within its timeout.
trait Sessioned {
    fn in_session(&self) -> InSession<'_>;
}

macro_rules! sessioned {
    ($($emission:ty),*) => {$(
        impl Sessioned for $emission {
            fn in_session(&self) -> InSession<'_> {
                InSession {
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
    Listen_Data,
    Upload_Data,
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
    fn sent(&self, room_id: &RoomId, content: Value) -> Result<EventId, MatrixFailure>;

    /// The picture a PNG is on the homeserver.
    fn uploaded(&self, png: Png) -> Result<Picture, MatrixFailure>;
}

impl Sending for InSession<'_> {
    fn sent(&self, room_id: &RoomId, content: Value) -> Result<EventId, MatrixFailure> {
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

    fn uploaded(&self, png: Png) -> Result<Picture, MatrixFailure> {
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

/// A chart drawn, then put on the homeserver.
impl Emittable for Draw_Data {
    type Outcome = Drawing_Data;

    fn emit(&self) -> Result<Drawing_Data, Unobserved> {
        let rendered = RenderCall {
            mermaid: Mermaid(self.chart.0.clone()),
            timeout: self.timeout,
        }
        .run();
        let drawn = rendered.and_then(|png| {
            self.in_session()
                .uploaded(png)
                .map_err(DrawingFailure::MatrixFailure)
        });
        Ok(match drawn {
            Ok(picture) => Drawing_Data::Picture(picture),
            Err(failure) => Drawing_Data::Failure(failure),
        })
    }
}

/// A listen waits on the homeserver for `Listening` seconds, and the call
/// may run past them.
impl Emittable for Listen_Data {
    type Outcome = Hearing_Data;

    fn emit(&self) -> Result<Hearing_Data, Unobserved> {
        Ok(self.listened().unwrap_or_else(Hearing_Data::Failure))
    }
}

impl Listen_Data {
    /// A listen is set in seconds; the homeserver waits in milliseconds.
    const MILLISECONDS_IN_A_SECOND: i64 = 1000;

    fn listened(&self) -> Result<Hearing_Data, MatrixFailure> {
        let settings = IntakeSettings::held()?;
        let listening = self
            .listening
            .0
            .saturating_mul(Self::MILLISECONDS_IN_A_SECOND);
        let mut request = json!({
            "filter": self.room_id.filter(),
            "timeout_ms": listening,
        });
        settings.limit(&mut request);
        if let Some(batch) = &self.batch_option {
            request["since"] = Value::String(batch.0.clone());
        }
        let response = InSession {
            timeout: Timeout(self.timeout.0.saturating_add(listening)),
            ..self.in_session()
        }
        .call(Verb::Sync, request)?;
        let heard = response.heard(&self.room_id, settings.checkpoint())?;
        if heard.timeline == Timeline::OlderLeftOut
            && let Some(from) = &self.batch_option
        {
            let timeline = response
                .timeline(&self.room_id)
                .ok_or_else(|| unheard("limited sync has no timeline"))?;
            if !timeline.get("events").is_some_and(Value::is_array) {
                return Err(unheard("limited timeline lacks an events array"));
            }
            let until = timeline.field("prev_batch")?;
            if from.0.is_empty() || until.is_empty() {
                return Err(unheard("limited timeline lacks a gap boundary"));
            }
            return Ok(Hearing_Data::Gap(Hearing_Data_Gap_Data {
                words_vector: heard.words_vector,
                gap_range: GapRange {
                    from: From(from.clone()),
                    until: Until(Batch(until)),
                },
                batch: heard.batch,
            }));
        }
        Ok(Hearing_Data::Heard(heard))
    }
}

fn unheard(words: &str) -> MatrixFailure {
    MatrixFailure::Unintelligible(Diagnostic(words.into()))
}

impl Emittable for ReadGap_Data {
    type Outcome = GapReading_Data;

    fn emit(&self) -> Result<Self::Outcome, Unobserved> {
        Ok(self
            .read()
            .map_or_else(GapReading_Data::Failure, GapReading_Data::Read))
    }
}

impl ReadGap_Data {
    fn read(&self) -> Result<GapReading_Data_Read_Data, MatrixFailure> {
        let mut request = json!({
            "room_id": self.room_id.0,
            "filter": self.room_id.filter()["room"]["timeline"],
            "from": self.gap_range.from.0.0,
            "until": self.gap_range.until.0.0,
        });
        IntakeSettings::held()?.limit(&mut request);
        let answer = InSession {
            session: &self.session,
            timeout: self.timeout,
        }
        .call(Verb::GapPart, request)?;
        let words_vector = answer
            .get("events")
            .and_then(Value::as_array)
            .ok_or_else(|| unheard("gap part lacks an events array"))?
            .iter()
            .filter_map(Value::words)
            .collect();
        let batch_option = if answer.get("next").is_some() {
            Some(Batch(answer.field("next")?))
        } else {
            None
        };
        Ok(GapReading_Data_Read_Data {
            words_vector,
            batch_option,
        })
    }
}

/// His words reach the thread through Flow, called with the one request.
impl Emittable for Deliver_Data {
    type Outcome = Delivering_Data;

    fn emit(&self) -> Result<Delivering_Data, Unobserved> {
        self.delivered()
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
    type Outcome = SavedFile;

    fn emit(&self) -> Result<SavedFile, Unobserved> {
        let answer = self.in_session().call(
            Verb::FetchPicture,
            json!({
                "room_id": self.room_id.0,
                "event_id": self.event_id.0,
                "directory": self.media_storage.media_directory.0,
                "max_bytes": self.media_storage.media_limit.0,
            }),
        );
        let saved = answer.and_then(|answer| match answer.field("reason") {
            Ok(reason) => Ok(SavedFile::Unsavable(Diagnostic(reason))),
            Err(_) => answer
                .field("path")
                .map(|path| SavedFile::FilePath(FilePath(path))),
        });
        Ok(saved.unwrap_or_else(SavedFile::Unfetched))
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
            Emission::Listen(listening) => listening.emit().map(Outcome::Hearing),
            Emission::Deliver(delivering) => delivering.emit().map(Outcome::Delivering),
            Emission::Load(loading) => loading.emit().map(Outcome::Loading),
            Emission::Upload(uploading) => uploading.emit().map(Outcome::Uploading),
            Emission::ReadPost(reading) => reading.emit().map(Outcome::PostReading),
            Emission::ReadGap(read) => read.emit().map(Outcome::GapReading),
            Emission::FetchPicture(fetching) => fetching.emit().map(Outcome::PictureFetching),
        }
    }
}
