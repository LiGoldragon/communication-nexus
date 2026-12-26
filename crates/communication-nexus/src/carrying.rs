//! A thing communicated, carried: refused until the configuration is ready,
//! refused a faculty the choosing lets not through, then signed in when no
//! session is held, the room opened when the Matrix holds none, each chart
//! drawn and put on the homeserver. Then the room is surveyed once, and the
//! machine posts into it only while no one but the living could read it: the
//! text, then each picture, each kept as a root of the thing's faculty.

use meta_signal_communication_nexus::{Choosing, Living};
use nexus::Unobserved;
use signal_communication_nexus::{
    CallFailure, Communication, Diagnostic, DrawingFailure, EventId, Faculty, MatrixFailure,
    MatrixThread, MessageReference, PostFailure, Refusal, Subject, Text, Unfinished_Data,
    Unkept_Data,
};

use crate::carried::Carried;
use crate::configuring::Readying as _;
use crate::configuring::Timing as _;
use crate::emission::{
    Caption, Chart, Content, Draw_Data, Drawing_Data, OpenRoom_Data, Opening_Data, Picture,
    Post_Data, PostRelation, Posting_Data, RoomId, Session, Shown_Data, SignIn_Data, Signing_Data,
    Survey_Data, Surveying_Data, Thread_Data, ThreadPurpose, Written_Data,
};
use crate::figuring::Figuring as _;
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, InboxSequence, Root};
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::referencing::message_at;
use crate::store::Remembering as _;
use crate::surveying::Surveying as _;

/// Why a thing communicated was not carried: the Nexus refused it, or an
/// emission it made before anything was posted went unobserved, which is
/// answered as `Unobserved` and never as a refusal.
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

impl TokenRefusing for MatrixFailure {
    fn refuses_token(&self) -> bool {
        match self {
            MatrixFailure::Refused(refused) => {
                refused.http_status.0 == 401
                    || matches!(
                        refused.error_code.0.as_str(),
                        "M_UNKNOWN_TOKEN" | "M_MISSING_TOKEN"
                    )
            }
            MatrixFailure::CallFailure(_)
            | MatrixFailure::Unreached(_)
            | MatrixFailure::Unintelligible(_) => false,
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
    fn forget_refused(&self, session: &Session, failure: &MatrixFailure);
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
            credential: ready.credential.clone(),
            device: ready.device.clone(),
            timeout: ready.timeout(),
        }
        .carried(&self.translator)?;
        if let Signing_Data::Session(session) = &signing {
            *held = Some(session.clone());
        }
        Ok(signing)
    }

    fn forget_refused(&self, session: &Session, failure: &MatrixFailure) {
        if !failure.refuses_token() {
            return;
        }
        let mut held = self.session.locked();
        if held.as_ref() == Some(session) {
            *held = None;
        }
    }
}

/// Where the messages of a thing communicated go.
pub(crate) enum Destination<'a> {
    /// Each in the room, in no thread.
    Room,
    /// The first in the room, and the rest in the thread it begins.
    NewThread,
    /// All in the thread of the message named.
    Thread(&'a MatrixThread, ThreadPurpose),
}

impl<'a> Destination<'a> {
    fn thread(&self) -> Option<&'a MatrixThread> {
        match self {
            Self::Room | Self::NewThread => None,
            Self::Thread(thread, _) => Some(thread),
        }
    }
}

/// A thing communicated, its messages ready to go up.
pub(crate) struct Thing<'a> {
    pub faculty: &'a Faculty,
    pub subject: &'a Subject,
    pub contents: Vec<Content>,
    pub destination: Destination<'a>,
    /// Whom the first message calls.
    pub called: Option<Living>,
    /// The message of his that it answers.
    pub answered: Option<(&'a MessageReference, ThreadPurpose)>,
}

/// What is written, headed by a subject that is not blank; or nothing.
pub(crate) trait Heading {
    fn headed(self, subject: Option<&Subject>) -> Option<Content>;
}

impl Heading for Text {
    fn headed(self, subject: Option<&Subject>) -> Option<Content> {
        let subject_option = subject
            .filter(|subject| !subject.0.trim().is_empty())
            .cloned();
        (subject_option.is_some() || !self.0.trim().is_empty()).then_some(Content::Written(
            Written_Data {
                subject_option,
                text: self,
            },
        ))
    }
}

/// What the end of a post says of it: a client that never ran and the
/// homeserver's own refusal say that the message is not up. A gateway before
/// it answers from 500 on.
trait Posted {
    fn of_post(self) -> PostFailure;
}

impl Posted for MatrixFailure {
    fn of_post(self) -> PostFailure {
        match &self {
            MatrixFailure::CallFailure(CallFailure::Untuned | CallFailure::Unstarted(_)) => {
                PostFailure::Unposted(self)
            }
            MatrixFailure::Refused(refused) if refused.http_status.0 < 500 => {
                PostFailure::Unposted(self)
            }
            _ => PostFailure::PerhapsPosted(self),
        }
    }
}

/// A thing communicated under the caller's serial lock: the reference of its
/// first message, once every message of it is up.
pub(crate) trait Carrying {
    fn carry(
        &self,
        communication: &Communication,
        destination: Destination<'_>,
        calling: bool,
        answered: Option<(&MessageReference, ThreadPurpose)>,
    ) -> Result<MessageReference, Uncarried>;
}

/// What a carrying stands on once its faculty is let through: the
/// configuration ready, the session, and the room the living is reached in.
pub struct Begun {
    pub ready: ReadyConfiguration,
    pub session: Session,
    pub room_id: RoomId,
    /// The store's then: an edit of his heard later is not answered by it.
    pub(crate) inbox_sequence: InboxSequence,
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
    ) -> Result<Result<RoomId, MatrixFailure>, Uncarried> {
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
            inbox_sequence: self.store.sequence().map_err(Refusal::Unrecorded)?,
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
            chart,
            timeout: begun.ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Drawing_Data::Picture(picture) => Ok(picture),
            Drawing_Data::Failure(failure) => {
                if let DrawingFailure::MatrixFailure(failure) = &failure {
                    self.forget_refused(&begun.session, failure);
                }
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
    /// The room surveyed once, then each message posted in turn and kept. The
    /// first that does not go up ends it, and the answer says what is up.
    pub(crate) fn post(
        &self,
        begun: &Begun,
        thing: Thing<'_>,
    ) -> Result<MessageReference, Uncarried> {
        if thing.contents.is_empty() {
            return Err(Refusal::Empty.into());
        }
        self.surveyed(begun)?;
        let mut first: Option<MessageReference> = None;
        let mut living_option = thing.called.clone();
        let mut thread_root = thing
            .destination
            .thread()
            .map(|thread| thread.thread_root.clone());
        let mut post_relation = match &thing.destination {
            Destination::Room | Destination::NewThread => PostRelation::Standalone,
            Destination::Thread(thread, purpose) => {
                PostRelation::Thread(Thread_Data::targeted(thread, purpose.clone()))
            }
        };
        for content in &thing.contents {
            let posting = Post_Data {
                session: begun.session.clone(),
                room_id: begun.room_id.clone(),
                content: content.clone(),
                post_relation: post_relation.clone(),
                living_option: living_option.take(),
                timeout: begun.ready.timeout(),
            }
            .carried(&self.translator);
            let kept = match posting {
                Ok(Posting_Data::EventId(event_id)) => {
                    let posted = message_at(&begun.room_id, thread_root.as_ref(), &event_id);
                    self.keep(begun, &thing, &posted, first.is_none())
                        .map(|reference| (posted, reference))
                        .map_err(|diagnostic| {
                            PostFailure::Unkept(Unkept_Data {
                                event_id,
                                diagnostic,
                            })
                        })
                }
                Ok(Posting_Data::Failure(failure)) => {
                    self.forget_refused(&begun.session, &failure);
                    Err(failure.of_post())
                }
                Err(unobserved) => Err(PostFailure::Unobserved(unobserved)),
            };
            let (posted, reference) = kept.map_err(|post_failure| {
                Refusal::Unfinished(Unfinished_Data {
                    message_reference_option: first.clone(),
                    post_failure,
                })
            })?;
            first = first.or(reference);
            if !matches!(thing.destination, Destination::Room) {
                post_relation = PostRelation::Thread(Thread_Data::targeted(
                    &posted,
                    ThreadPurpose::Continuation,
                ));
                thread_root = Some(posted.thread_root);
            }
        }
        first.ok_or(Refusal::Empty.into())
    }

    /// A message that is up, kept as a root of the faculty and subject, so
    /// that a reply to it goes back alike; the first with its reference, and
    /// with the message of his that it answers.
    fn keep(
        &self,
        begun: &Begun,
        thing: &Thing<'_>,
        posted: &MatrixThread,
        first: bool,
    ) -> Result<Option<MessageReference>, Diagnostic> {
        self.store.keep_root(Root {
            event_id: EventId(posted.reply_to.0.clone()),
            faculty: thing.faculty.clone(),
            subject: thing.subject.clone(),
        })?;
        if !first {
            return Ok(None);
        }
        let reference = self.store.issue_reference(posted.clone())?;
        if let Some((target, purpose)) = &thing.answered {
            self.store.keep_posted_reply(
                reference.clone(),
                target,
                begun.inbox_sequence,
                purpose.clone(),
            )?;
        }
        Ok(Some(reference))
    }
}

impl<Translator> Carrying for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Carried<Translator, Outcome = Opening_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Draw_Data: Carried<Translator, Outcome = Drawing_Data>,
    Post_Data: Carried<Translator, Outcome = Posting_Data>,
{
    fn carry(
        &self,
        communication: &Communication,
        destination: Destination<'_>,
        calling: bool,
        answered: Option<(&MessageReference, ThreadPurpose)>,
    ) -> Result<MessageReference, Uncarried> {
        let Communication {
            faculty,
            subject,
            text,
        } = communication;
        let thread = destination.thread();
        let begun = self.begun(faculty, thread)?;
        let figures = text.figures();
        let mut contents = Vec::from_iter(figures.text.headed(thread.is_none().then_some(subject)));
        for chart in figures.charts {
            contents.push(Content::Shown(Shown_Data {
                picture: self.drawn(&begun, chart)?,
                caption: Caption(subject.0.clone()),
            }));
        }
        let called = calling.then(|| begun.ready.living.clone());
        self.post(
            &begun,
            Thing {
                faculty,
                subject,
                contents,
                destination,
                called,
                answered,
            },
        )
    }
}
