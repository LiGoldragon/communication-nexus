//! A Communicate carried: refused until the configuration is ready, refused
//! a faculty the choosing lets not through, then signed in when no session
//! is held, the room opened when the Matrix holds none, each chart drawn and
//! put on the homeserver, the text posted as a thread root, each picture
//! posted after it, and every post kept as a root of the thing's faculty.
//! Before each post, the text and every picture, the room is surveyed: the
//! machine posts into it only while no one but the living could read it.

use meta_signal_communication_nexus::Choosing;
use nexus_exchange::LaneFailure;
use signal_communication_nexus::{Communication, EventId, Faculty, Failure, MatrixThread, Refusal};

use crate::configuring::Readying as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Emittable, Hearing_Data, Listen_Data,
    OpenRoom_Data, Opening_Data, Picture, Post_Data, Posting_Data, RoomId, Session, Show_Data,
    Showing_Data, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data,
};
use crate::figuring::Figuring as _;
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, Root};
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::store::Remembering as _;
use crate::surveying::Surveying as _;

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
            Failure::Unread(_)
            | Failure::Unreached(_)
            | Failure::Unintelligible(_)
            | Failure::Unrendered(_) => false,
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
    fn carry(
        &self,
        communication: &Communication,
        thread: Option<&MatrixThread>,
    ) -> Result<EventId, Refusal>;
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
        thread: Option<&MatrixThread>,
    ) -> Result<Result<RoomId, Step>, Refusal> {
        if let Some(chat) = self.store.chat().map_err(Refusal::Unrecorded)? {
            if thread.is_some_and(|thread| thread.thread_room.0 != chat.room_id.0) {
                return Err(Refusal::ThreadRoomChanged);
            }
            return Ok(Ok(chat.room_id));
        }
        if thread.is_some() {
            return Err(Refusal::ThreadRoomChanged);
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

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
    Survey_Data: Emittable<Translator, Outcome = Surveying_Data>,
    Draw_Data: Emittable<Translator, Outcome = Drawing_Data>,
    Show_Data: Emittable<Translator, Outcome = Showing_Data>,
{
    /// Each chart drawn and put on the homeserver, in order; the first that
    /// fails refuses the whole, before anything is posted.
    fn pictures(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
        charts: Vec<crate::emission::Chart>,
    ) -> Result<Vec<Picture>, Refusal> {
        let mut pictures = Vec::with_capacity(charts.len());
        for chart in charts {
            match (Draw_Data {
                session: session.clone(),
                renderer: ready.renderer.clone(),
                chart,
                call_timeout: ready.call_timeout,
            })
            .emit(&self.translator)
            {
                Drawing_Data::Drawn(picture) => pictures.push(picture),
                Drawing_Data::Undrawn(failure) => {
                    self.forget_refused(session, &failure);
                    return Err(Refusal::Undrawn(failure));
                }
                Drawing_Data::LaneFailed(lane_failure) => {
                    return Err(Refusal::LaneFailed(lane_failure));
                }
            }
        }
        Ok(pictures)
    }

    /// Each picture posted after the text and kept as a root of the same
    /// faculty and subject, so that a reply to it goes back alike. The text
    /// is posted already, so a picture that fails is reported and the rest
    /// go on; a room overheard, or not surveyed, takes none of the rest.
    fn show(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
        room_id: &RoomId,
        communication: &Communication,
        thread: Option<&MatrixThread>,
        pictures: Vec<Picture>,
    ) {
        for picture in pictures {
            if let Err(refusal) = self.surveyed(ready, session, room_id) {
                eprintln!("Communication Nexus posts no more pictures: {refusal:?}");
                return;
            }
            match (Show_Data {
                session: session.clone(),
                room_id: room_id.clone(),
                picture,
                subject: communication.subject.clone(),
                matrix_thread_option: thread.cloned(),
                call_timeout: ready.call_timeout,
            })
            .emit(&self.translator)
            {
                Showing_Data::Shown(event_id) => {
                    if let Err(diagnostic) = self.store.keep_root(Root {
                        event_id,
                        faculty: communication.faculty.clone(),
                        subject: communication.subject.clone(),
                    }) {
                        eprintln!(
                            "Communication Nexus could not keep a picture's root: {diagnostic:?}"
                        );
                    }
                }
                Showing_Data::Unshown(failure) => {
                    self.forget_refused(session, &failure);
                    eprintln!("Communication Nexus could not post a picture: {failure:?}");
                }
                Showing_Data::LaneFailed(lane_failure) => {
                    eprintln!("Communication Nexus could not post a picture: {lane_failure:?}");
                }
            }
        }
    }
}

impl<Translator> Carrying for Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Emittable<Translator, Outcome = Opening_Data>,
    Survey_Data: Emittable<Translator, Outcome = Surveying_Data>,
    Draw_Data: Emittable<Translator, Outcome = Drawing_Data>,
    Post_Data: Emittable<Translator, Outcome = Posting_Data>,
    Show_Data: Emittable<Translator, Outcome = Showing_Data>,
    Listen_Data: Emittable<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Emittable<Translator, Outcome = Delivering_Data>,
{
    fn carry(
        &self,
        communication: &Communication,
        thread: Option<&MatrixThread>,
    ) -> Result<EventId, Refusal> {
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
        let room_id = match self.room(&ready, &session, thread)? {
            Ok(room_id) => room_id,
            Err(Step::Failed(failure)) => {
                self.forget_refused(&session, &failure);
                return Err(Refusal::Unopened(failure));
            }
            Err(Step::LaneFailed(lane_failure)) => return Err(Refusal::LaneFailed(lane_failure)),
        };
        let figures = communication.text.figures();
        let pictures = self.pictures(&ready, &session, figures.charts)?;
        self.surveyed(&ready, &session, &room_id)?;
        match (Post_Data {
            session: session.clone(),
            room_id: room_id.clone(),
            living: ready.living.clone(),
            faculty: communication.faculty.clone(),
            subject: communication.subject.clone(),
            text: figures.text,
            matrix_thread_option: thread.cloned(),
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
                // A thread he began may not have a stored route yet. Once
                // answered, its later messages go back to this faculty. A known
                // root keeps its original route.
                if let Some(thread) = thread {
                    let root = EventId(thread.thread_root.0.clone());
                    if self
                        .store
                        .root(&root)
                        .map_err(Refusal::Unrecorded)?
                        .is_none()
                    {
                        self.store
                            .keep_root(Root {
                                event_id: root,
                                faculty: communication.faculty.clone(),
                                subject: communication.subject.clone(),
                            })
                            .map_err(Refusal::Unrecorded)?;
                    }
                }
                self.show(&ready, &session, &room_id, communication, thread, pictures);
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
