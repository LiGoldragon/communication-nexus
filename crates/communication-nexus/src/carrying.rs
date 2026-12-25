//! A Communicate carried: refused until the configuration is ready, refused
//! a faculty the choosing lets not through, then signed in when no session
//! is held, the room opened when the Matrix holds none, each chart drawn and
//! put on the homeserver, the text posted as a thread root, each picture
//! posted after it, and every post kept as a root of the thing's faculty.
//! Before each post, the text and every picture, the room is surveyed: the
//! machine posts into it only while no one but the living could read it.

use meta_signal_communication_nexus::Choosing;
use nexus::Unobserved;
use signal_communication_nexus::{
    Communication, EventId, Faculty, Failure, MatrixThread, Refusal, Subject, Text,
};

use crate::carried::Carried;
use crate::configuring::Readying as _;
use crate::configuring::Timing as _;
use crate::emission::{
    Caption, Chart, Draw_Data, Drawing_Data, Extend_Data, Extending_Data, OpenRoom_Data,
    Opening_Data, Picture, Post_Data, PostRelation, Posting_Data, RoomId, Session, Show_Data,
    Showing_Data, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data, Thread_Data,
    ThreadPurpose,
};
use crate::figuring::Figuring as _;
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, Root};
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::referencing::message_at;
use crate::store::Remembering as _;
use crate::surveying::Surveying as _;

/// Why a Communicate was not carried: the Nexus refused it, or an emission
/// it made went unobserved, which the Communicate answers as `Unobserved`
/// and never as a refusal.
#[derive(Debug, PartialEq, Eq)]
pub enum Uncarried {
    Refused(Refusal),
    Unobserved(Unobserved),
}

impl From<Refusal> for Uncarried {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<Unobserved> for Uncarried {
    fn from(unobserved: Unobserved) -> Self {
        Self::Unobserved(unobserved)
    }
}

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
    /// The session held, or one signed in now and held; or that the
    /// sign-in went unobserved.
    fn signed_in(&self, ready: &ReadyConfiguration) -> Result<Signing_Data, Unobserved>;

    /// Forgets `session` when `failure` refused its token and it is still
    /// the one held.
    fn forget_refused(&self, session: &Session, failure: &Failure);
}

impl<Translator> Signing for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
{
    fn signed_in(&self, ready: &ReadyConfiguration) -> Result<Signing_Data, Unobserved> {
        let mut held = self.session.locked();
        if let Some(session) = held.as_ref() {
            return Ok(Signing_Data::Session(session.clone()));
        }
        let signing = SignIn_Data {
            secret_reader: ready.secret_reader.clone(),
            credential: ready.credential.clone(),
            device: ready.device.clone(),
            matrix_client: ready.matrix_client.clone(),
            timeout: ready.timeout(),
        }
        .carried(&self.translator)?;
        if let Signing_Data::Session(session) = &signing {
            *held = Some(session.clone());
        }
        Ok(signing)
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

/// A new root, or a post in an exact thread in the kept room.
pub(crate) enum PostDestination<'a> {
    Standalone,
    InThread(&'a MatrixThread, ThreadPurpose),
}

impl<'a> PostDestination<'a> {
    fn thread(&self) -> Option<&'a MatrixThread> {
        match self {
            Self::Standalone => None,
            Self::InThread(thread, _) => Some(thread),
        }
    }

    fn relation(&self) -> PostRelation {
        match self {
            Self::Standalone => PostRelation::Standalone,
            Self::InThread(thread, purpose) => {
                PostRelation::Thread(Thread_Data::targeted(thread, purpose.clone()))
            }
        }
    }
}

/// A Communicate under the caller's serial lock.
pub(crate) trait Carrying {
    fn carry(
        &self,
        communication: &Communication,
        destination: PostDestination<'_>,
    ) -> Result<MatrixThread, Uncarried>;
}

/// What a carrying stands on once its faculty is let through: the
/// configuration ready, the session, and the room the living is reached in.
pub struct Begun {
    pub ready: ReadyConfiguration,
    pub session: Session,
    pub room_id: RoomId,
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Carried<Translator, Outcome = Opening_Data>,
{
    /// The room the Matrix keeps, or one opened now and kept, which wakes
    /// the hearing; or the failure the homeserver answered the opening with.
    fn room(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
        thread: Option<&MatrixThread>,
    ) -> Result<Result<RoomId, Failure>, Uncarried> {
        if let Some(chat) = self.store.chat().map_err(Refusal::Unrecorded)? {
            if thread.is_some_and(|thread| thread.thread_room.0 != chat.room_id.0) {
                return Err(Refusal::ThreadRoomChanged.into());
            }
            return Ok(Ok(chat.room_id));
        }
        if thread.is_some() {
            return Err(Refusal::ThreadRoomChanged.into());
        }
        match (OpenRoom_Data {
            session: session.clone(),
            living: ready.living.clone(),
            matrix_client: ready.matrix_client.clone(),
            timeout: ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Opening_Data::RoomId(room_id) => {
                self.store
                    .keep_chat(Chat {
                        room_id: room_id.clone(),
                        batch_option: None,
                    })
                    .map_err(Refusal::Unrecorded)?;
                self.changes.changed();
                Ok(Ok(room_id))
            }
            Opening_Data::Failure(failure) => Ok(Err(failure)),
        }
    }

    /// Refused until the configuration is ready, refused a faculty the
    /// choosing lets not through, then signed in when no session is held and
    /// the room opened when the Matrix holds none.
    pub fn begun(
        &self,
        faculty: &Faculty,
        thread: Option<&MatrixThread>,
    ) -> Result<Begun, Uncarried> {
        let ready = self
            .store
            .configuration()
            .map_err(Refusal::Unrecorded)?
            .ready()
            .ok_or(Refusal::Unconfigured)?;
        if !ready.choosing.lets_through(faculty) {
            return Err(Refusal::Unchosen(faculty.clone()).into());
        }
        let session = match self.signed_in(&ready)? {
            Signing_Data::Session(session) => session,
            Signing_Data::Failure(failure) => return Err(Refusal::Unsigned(failure).into()),
        };
        let room_id = match self.room(&ready, &session, thread)? {
            Ok(room_id) => room_id,
            Err(failure) => {
                self.forget_refused(&session, &failure);
                return Err(Refusal::Unopened(failure).into());
            }
        };
        Ok(Begun {
            ready,
            session,
            room_id,
        })
    }
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Draw_Data: Carried<Translator, Outcome = Drawing_Data>,
{
    /// A chart drawn and put on the homeserver. A chart that fails refuses
    /// the whole, before anything is posted.
    pub fn drawn(&self, begun: &Begun, chart: Chart) -> Result<Picture, Uncarried> {
        match (Draw_Data {
            session: begun.session.clone(),
            renderer: begun.ready.renderer.clone(),
            chart,
            matrix_client: begun.ready.matrix_client.clone(),
            timeout: begun.ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Drawing_Data::Picture(picture) => Ok(picture),
            Drawing_Data::Failure(failure) => {
                self.forget_refused(&begun.session, &failure);
                Err(Refusal::Undrawn(failure).into())
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Post_Data: Carried<Translator, Outcome = Posting_Data>,
{
    /// The text posted once the room is surveyed: a thread's root, or a post
    /// inside the thread named. It is kept as a root of the faculty and
    /// subject, so that a reply to it goes back alike.
    pub(crate) fn rooted(
        &self,
        begun: &Begun,
        faculty: &Faculty,
        subject: &Subject,
        text: Text,
        destination: &PostDestination<'_>,
    ) -> Result<EventId, Uncarried> {
        self.surveyed(&begun.ready, &begun.session, &begun.room_id)?;
        match (Post_Data {
            session: begun.session.clone(),
            room_id: begun.room_id.clone(),
            living: begun.ready.living.clone(),
            subject: subject.clone(),
            text,
            post_relation: destination.relation(),
            matrix_client: begun.ready.matrix_client.clone(),
            timeout: begun.ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Posting_Data::EventId(event_id) => {
                self.store
                    .keep_root(Root {
                        event_id: event_id.clone(),
                        faculty: faculty.clone(),
                        subject: subject.clone(),
                    })
                    .map_err(Refusal::Unrecorded)?;
                // A thread he began may not have a stored route yet. Once
                // answered, its later messages go back to this faculty. A known
                // root keeps its original route.
                if let Some(thread) = destination.thread() {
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
                                faculty: faculty.clone(),
                                subject: subject.clone(),
                            })
                            .map_err(Refusal::Unrecorded)?;
                    }
                }
                Ok(event_id)
            }
            Posting_Data::Failure(failure) => {
                self.forget_refused(&begun.session, &failure);
                Err(Refusal::Unposted(failure).into())
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Show_Data: Carried<Translator, Outcome = Showing_Data>,
{
    /// Each picture posted after the text, captioned with the subject, and
    /// kept as a root of the same faculty and subject, so that a reply to it
    /// goes back alike. The text is posted already, so a picture that fails
    /// is reported and the rest go on; a room overheard, or not surveyed,
    /// takes none of the rest.
    pub(crate) fn show(
        &self,
        begun: &Begun,
        faculty: &Faculty,
        subject: &Subject,
        thread: Option<&MatrixThread>,
        pictures: Vec<Picture>,
    ) {
        for picture in pictures {
            if let Err(refusal) = self.surveyed(&begun.ready, &begun.session, &begun.room_id) {
                eprintln!("Communication Nexus posts no more pictures: {refusal:?}");
                return;
            }
            match (Show_Data {
                session: begun.session.clone(),
                room_id: begun.room_id.clone(),
                picture,
                caption: Caption(subject.0.clone()),
                matrix_thread_option: thread.cloned(),
                matrix_client: begun.ready.matrix_client.clone(),
                timeout: begun.ready.timeout(),
            })
            .carried(&self.translator)
            {
                Ok(Showing_Data::EventId(event_id)) => {
                    if let Err(diagnostic) = self.store.keep_root(Root {
                        event_id,
                        faculty: faculty.clone(),
                        subject: subject.clone(),
                    }) {
                        eprintln!(
                            "Communication Nexus could not keep a picture's root: {diagnostic:?}"
                        );
                    }
                }
                Ok(Showing_Data::Failure(failure)) => {
                    self.forget_refused(&begun.session, &failure);
                    eprintln!("Communication Nexus could not post a picture: {failure:?}");
                }
                Err(unobserved) => {
                    eprintln!("Communication Nexus could not post a picture: {unobserved:?}");
                }
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    Extend_Data: Carried<Translator, Outcome = Extending_Data>,
{
    /// Text belonging inside a known thread, without mentioning the living again.
    pub(crate) fn extend_text(
        &self,
        begun: &Begun,
        thread: &MatrixThread,
        text: Text,
    ) -> Result<Extending_Data, Unobserved> {
        Extend_Data {
            session: begun.session.clone(),
            room_id: begun.room_id.clone(),
            text,
            matrix_thread: thread.clone(),
            matrix_client: begun.ready.matrix_client.clone(),
            timeout: begun.ready.timeout(),
        }
        .carried(&self.translator)
    }
}

impl<Translator> Carrying for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Carried<Translator, Outcome = Opening_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Draw_Data: Carried<Translator, Outcome = Drawing_Data>,
    Post_Data: Carried<Translator, Outcome = Posting_Data>,
    Show_Data: Carried<Translator, Outcome = Showing_Data>,
{
    fn carry(
        &self,
        communication: &Communication,
        destination: PostDestination<'_>,
    ) -> Result<MatrixThread, Uncarried> {
        let thread = destination.thread();
        let begun = self.begun(&communication.faculty, thread)?;
        let figures = communication.text.figures();
        let pictures = figures
            .charts
            .into_iter()
            .map(|chart| self.drawn(&begun, chart))
            .collect::<Result<Vec<Picture>, Uncarried>>()?;
        let event_id = self.rooted(
            &begun,
            &communication.faculty,
            &communication.subject,
            figures.text,
            &destination,
        )?;
        self.show(
            &begun,
            &communication.faculty,
            &communication.subject,
            thread,
            pictures,
        );
        Ok(message_at(
            &begun.room_id,
            thread.map(|thread| &thread.thread_root),
            &event_id,
        ))
    }
}
