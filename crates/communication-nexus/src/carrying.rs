//! A Communicate carried: refused until the configuration is ready, refused
//! a faculty the choosing lets not through, then signed in when no session
//! is held, the room opened when the Matrix holds none, the thing posted as
//! a thread root, and its root kept.

use meta_signal_communication_nexus::Choosing;
use nexus_exchange::LaneFailure;
use signal_communication_nexus::{Communication, EventId, Faculty, Failure, Refusal};

use crate::configuring::Readying as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, Emittable, Hearing_Data, Listen_Data, OpenRoom_Data,
    Opening_Data, Post_Data, Posting_Data, RoomId, Session, SignIn_Data, Signing_Data,
};
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, Root};
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::store::Remembering as _;

/// Whether the configured choosing lets a faculty through.
pub trait Letting {
    fn lets_through(&self, faculty: &Faculty) -> bool;
}

impl Letting for Choosing {
    fn lets_through(&self, faculty: &Faculty) -> bool {
        match self {
            Choosing::Everyone => true,
            Choosing::Listed(faculties) => faculties.contains(faculty),
        }
    }
}

/// A failure that is the homeserver refusing the session's token: the
/// session is forgotten, and the next call signs in anew.
pub trait TokenRefusing {
    fn refuses_token(&self) -> bool;
}

impl TokenRefusing for Failure {
    fn refuses_token(&self) -> bool {
        match self {
            Failure::Refused(refused) => {
                refused.http_status.0 == 401
                    || matches!(
                        refused.error_code.0.as_str(),
                        "M_UNKNOWN_TOKEN" | "M_MISSING_TOKEN"
                    )
            }
            Failure::Unread(_) | Failure::Unreached(_) | Failure::Unintelligible(_) => false,
        }
    }
}

/// The session the Nexus holds in memory alone.
pub trait Signing {
    /// The session held, or one signed in now and held.
    fn signed_in(&self, ready: &ReadyConfiguration) -> Signing_Data;

    /// Forgets `session` when `failure` refused its token and it is still
    /// the one held.
    fn forget_refused(&self, session: &Session, failure: &Failure);
}

impl<Translator> Signing for Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
{
    fn signed_in(&self, ready: &ReadyConfiguration) -> Signing_Data {
        let mut held = self.session.locked();
        if let Some(session) = held.as_ref() {
            return Signing_Data::SignedIn(session.clone());
        }
        let signing = SignIn_Data {
            secret_reader: ready.secret_reader.clone(),
            credential: ready.credential.clone(),
            device: ready.device.clone(),
            call_timeout: ready.call_timeout,
        }
        .emit(&self.translator);
        if let Signing_Data::SignedIn(session) = &signing {
            *held = Some(session.clone());
        }
        signing
    }

    fn forget_refused(&self, session: &Session, failure: &Failure) {
        if !failure.refuses_token() {
            return;
        }
        let mut held = self.session.locked();
        if held.as_ref() == Some(session) {
            *held = None;
        }
    }
}

/// A Communicate, one at a time.
pub trait Carrying {
    fn carry(&self, communication: &Communication) -> Result<EventId, Refusal>;
}

/// How one step of a Communicate failed.
enum Step {
    Failed(Failure),
    LaneFailed(LaneFailure),
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Emittable<Translator, Outcome = Opening_Data>,
{
    /// The room the Matrix keeps, or one opened now and kept, which wakes
    /// the hearing.
    fn room(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
    ) -> Result<Result<RoomId, Step>, Refusal> {
        if let Some(chat) = self.store.chat().map_err(Refusal::Unrecorded)? {
            return Ok(Ok(chat.room_id));
        }
        match (OpenRoom_Data {
            session: session.clone(),
            living: ready.living.clone(),
            call_timeout: ready.call_timeout,
        })
        .emit(&self.translator)
        {
            Opening_Data::Opened(room_id) => {
                self.store
                    .keep_chat(Chat {
                        room_id: room_id.clone(),
                        batch_option: None,
                    })
                    .map_err(Refusal::Unrecorded)?;
                self.changes.changed();
                Ok(Ok(room_id))
            }
            Opening_Data::Unopened(failure) => Ok(Err(Step::Failed(failure))),
            Opening_Data::LaneFailed(lane_failure) => Ok(Err(Step::LaneFailed(lane_failure))),
        }
    }
}

impl<Translator> Carrying for Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Emittable<Translator, Outcome = Opening_Data>,
    Post_Data: Emittable<Translator, Outcome = Posting_Data>,
    Listen_Data: Emittable<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Emittable<Translator, Outcome = Delivering_Data>,
{
    fn carry(&self, communication: &Communication) -> Result<EventId, Refusal> {
        let _serial = self.serial.locked();
        let ready = self
            .store
            .configuration()
            .map_err(Refusal::Unrecorded)?
            .ready()
            .ok_or(Refusal::Unconfigured)?;
        if !ready.choosing.lets_through(&communication.faculty) {
            return Err(Refusal::Unchosen(communication.faculty.clone()));
        }
        let session = match self.signed_in(&ready) {
            Signing_Data::SignedIn(session) => session,
            Signing_Data::Unsigned(failure) => return Err(Refusal::Unsigned(failure)),
            Signing_Data::LaneFailed(lane_failure) => {
                return Err(Refusal::LaneFailed(lane_failure));
            }
        };
        let room_id = match self.room(&ready, &session)? {
            Ok(room_id) => room_id,
            Err(Step::Failed(failure)) => {
                self.forget_refused(&session, &failure);
                return Err(Refusal::Unopened(failure));
            }
            Err(Step::LaneFailed(lane_failure)) => return Err(Refusal::LaneFailed(lane_failure)),
        };
        match (Post_Data {
            session: session.clone(),
            room_id,
            living: ready.living.clone(),
            faculty: communication.faculty.clone(),
            subject: communication.subject.clone(),
            text: communication.text.clone(),
            call_timeout: ready.call_timeout,
        })
        .emit(&self.translator)
        {
            Posting_Data::Posted(event_id) => {
                self.store
                    .keep_root(Root {
                        event_id: event_id.clone(),
                        faculty: communication.faculty.clone(),
                        subject: communication.subject.clone(),
                    })
                    .map_err(Refusal::Unrecorded)?;
                Ok(event_id)
            }
            Posting_Data::Unposted(failure) => {
                self.forget_refused(&session, &failure);
                Err(Refusal::Unposted(failure))
            }
            Posting_Data::LaneFailed(lane_failure) => Err(Refusal::LaneFailed(lane_failure)),
        }
    }
}
