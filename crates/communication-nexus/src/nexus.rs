//! The running Nexus: its Matrix, its translator, the session it holds in
//! memory alone, and the word the hearing waits on. A Communicate and a
//! value set are carried one at a time, under the serial lock. The hearing
//! takes it only to judge and deliver what a listen heard, never while it
//! listens, so a listen never holds a Communicate back and no value set
//! falls between what is heard and where it is delivered.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use meta_signal_communication_nexus::{
    Configuration, ConfigurationRefusal, IntakeStatus, MediaSetting, MediaStorage, Set,
};
use signal_communication_nexus::{
    Communication, Diagnostic, EventId, Faculty, FileCommunication, InboxMessage,
    InboxReplyReceipt, InboxRequest, MatrixThread, MessageReference, Output, ReferencedReply,
    Refusal, SendReceipt, Subject, Text, ThreadCommunication, ThreadPost, ThreadStart,
    VerifiedReply,
};

use crate::carried::Carried;
use crate::carrying::{Carrying, PostDestination, Signing, Uncarried};
use crate::configuring::{Readying as _, Timing as _};
use crate::emission::{
    Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Extend_Data, Extending_Data,
    Hearing_Data, IngressRouting, Listen_Data, Load_Data, Loading_Data, OpenRoom_Data,
    Opening_Data, Post_Data, PostReading_Data, PostRelation, Posting_Data, ReadPost_Data, RoomId,
    Session, Show_Data, Showing_Data, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data,
    Thread_Data, ThreadPurpose, Upload_Data, Uploading_Data,
};
use crate::figuring::Figuring as _;
use crate::generated::matrix::{RecordedReply, Root};
use crate::intake::ReadingIntake as _;
use crate::referencing::message_at;
use crate::store::{Remembering as _, Store};
use crate::surveying::Surveying as _;
use crate::unfolding::Unfolding as _;

/// The Nexus whole. Its locks are taken in one order: the serial lock, then
/// the session, then the store's own; the changes' lock is taken alone.
pub struct Nexus<Translator> {
    pub store: Store,
    pub translator: Translator,
    pub(crate) ingress_routing: IngressRouting,
    pub serial: Mutex<()>,
    pub session: Mutex<Option<Session>>,
    pub changes: Changes,
}

/// What the hearing waits on: a count of the changes to the configuration
/// and to the kept room, and the condition it is woken by.
#[derive(Default)]
pub struct Changes {
    pub generation: Mutex<u64>,
    pub condition: Condvar,
}

impl<Translator> Nexus<Translator> {
    /// The Nexus over its opened Matrix and its translator, holding no
    /// session yet.
    pub fn new(store: Store, translator: Translator, ingress_routing: IngressRouting) -> Self {
        Self {
            store,
            translator,
            ingress_routing,
            serial: Mutex::new(()),
            session: Mutex::new(None),
            changes: Changes::default(),
        }
    }
    /// Records a receipt only after the homeserver has returned the posted
    /// event, on either the short-reference or exact-ID input lane.
    fn keep_reply(
        &self,
        posted: MatrixThread,
        target: &MessageReference,
        purpose: ThreadPurpose,
    ) -> Result<MessageReference, signal_communication_nexus::Diagnostic> {
        let receipt = self.store.issue_reference(posted)?;
        self.store
            .keep_posted_reply(receipt.clone(), target, purpose)?;
        Ok(receipt)
    }
}

/// A mutex held through a panic elsewhere: its value is still the
/// Nexus's, so the guard is taken back from the poisoning.
pub trait Locking<Value> {
    fn locked(&self) -> MutexGuard<'_, Value>;
}

impl<Value> Locking<Value> for Mutex<Value> {
    fn locked(&self) -> MutexGuard<'_, Value> {
        self.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The hearing is woken when something it waits on has happened, and is
/// otherwise still.
pub trait Waking {
    /// How many changes have happened.
    fn generation(&self) -> u64;

    /// One change happened: every waiter wakes.
    fn changed(&self);

    /// Waits until a change after `seen`.
    fn await_change(&self, seen: u64);

    /// Waits until a change after `seen`, or until `within` has passed.
    fn await_change_within(&self, seen: u64, within: Duration);
}

impl Waking for Changes {
    fn generation(&self) -> u64 {
        *self.generation.locked()
    }

    fn changed(&self) {
        *self.generation.locked() += 1;
        self.condition.notify_all();
    }

    fn await_change(&self, seen: u64) {
        let generation = self.generation.locked();
        drop(
            self.condition
                .wait_while(generation, |generation| *generation == seen)
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
    }

    fn await_change_within(&self, seen: u64, within: Duration) {
        let generation = self.generation.locked();
        drop(
            self.condition
                .wait_timeout_while(generation, within, |generation| *generation == seen)
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
    }
}

/// What a Communicate that was not carried answers: the refusal the Nexus
/// made, or that an emission went unobserved.
impl From<Uncarried> for Output {
    fn from(uncarried: Uncarried) -> Self {
        match uncarried {
            Uncarried::Refused(refusal) => Output::CommunicateRefused(refusal),
            Uncarried::Unobserved(unobserved) => Output::Unobserved(unobserved),
        }
    }
}

impl<Translator> signal_communication_nexus::Answering for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Carried<Translator, Outcome = Opening_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Draw_Data: Carried<Translator, Outcome = Drawing_Data>,
    Post_Data: Carried<Translator, Outcome = Posting_Data>,
    Show_Data: Carried<Translator, Outcome = Showing_Data>,
    Listen_Data: Carried<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    Load_Data: Carried<Translator, Outcome = Loading_Data>,
    Upload_Data: Carried<Translator, Outcome = Uploading_Data>,
    Extend_Data: Carried<Translator, Outcome = Extending_Data>,
    ReadPost_Data: Carried<Translator, Outcome = PostReading_Data>,
{
    fn communicate(&self, communication: &Communication) -> Result<EventId, Output> {
        let _serial = self.serial.locked();
        let posted = self.carry(communication, PostDestination::Standalone)?;
        Ok(EventId(posted.reply_to.0))
    }

    fn communicate_in_thread(&self, reply: &ThreadCommunication) -> Result<EventId, Output> {
        let _serial = self.serial.locked();
        let purpose = ThreadPurpose::Continuation;
        let posted = self.carry(
            &reply.communication,
            PostDestination::InThread(&reply.matrix_thread, purpose.clone()),
        )?;
        let event = EventId(posted.reply_to.0.clone());
        if let Err(diagnostic) = self
            .store
            .issue_reference(reply.matrix_thread.clone())
            .and_then(|target| self.keep_reply(posted, &target, purpose))
        {
            eprintln!(
                "Communication Nexus could not keep a receipt for an exact reply: {}",
                diagnostic.0
            );
        }
        Ok(event)
    }

    fn communicate_file(&self, file: &FileCommunication) -> Result<EventId, Output> {
        let _serial = self.serial.locked();
        let posted = self.unfold(file)?;
        Ok(EventId(posted.reply_to.0))
    }

    fn communicate_referenced(
        &self,
        communication: &Communication,
    ) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        let posted = self.carry(communication, PostDestination::Standalone)?;
        self.store.issue_reference(posted).map_err(unrecorded)
    }

    fn reply(&self, reply: &ReferencedReply) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        self.post_referenced_reply(reply, ThreadPurpose::Continuation)
    }

    fn reply_to_inbox(&self, reply: &ReferencedReply) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        let faculty = self
            .store
            .inbox_faculty(&reply.message_reference)
            .map_err(unrecorded)?;
        if faculty.as_ref() != Some(&reply.communication.faculty) {
            return Err(unknown_message(&reply.message_reference));
        }
        self.post_referenced_reply(reply, ThreadPurpose::DirectReply)
    }

    fn communicate_file_referenced(
        &self,
        file: &FileCommunication,
    ) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        let posted = self.unfold(file)?;
        self.store.issue_reference(posted).map_err(unrecorded)
    }
    fn inbox(&self, request: &InboxRequest) -> Result<Vec<InboxMessage>, Output> {
        let _serial = self.serial.locked();
        let limit = usize::try_from(request.message_limit.0)
            .map_err(|_| refused(Refusal::InvalidMessageLimit))?;
        let Some(chat) = self.store.chat().map_err(unrecorded)? else {
            return Ok(Vec::new());
        };
        self.store
            .latest_messages(&chat.room_id, &request.faculty, limit)
            .map_err(unrecorded)
    }

    fn verify_reply(&self, receipt: &MessageReference) -> Result<VerifiedReply, Output> {
        let _serial = self.serial.locked();
        self.verify_recorded_reply(self.reply_for_receipt(receipt)?)
    }

    fn verify_inbox_reply(&self, receipt: &InboxReplyReceipt) -> Result<VerifiedReply, Output> {
        let _serial = self.serial.locked();
        let reply = self.reply_for_receipt(&receipt.message_reference)?;
        let target = MessageReference(reply.in_reply_to_reference.0.clone());
        let faculty = self.store.inbox_faculty(&target).map_err(unrecorded)?;
        if faculty.as_ref() != Some(&receipt.faculty) {
            return Err(refused(Refusal::UnknownReplyReceipt));
        }
        self.verify_recorded_reply(reply)
    }

    fn verify_send(&self, receipt: &SendReceipt) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        let unknown = || refused(Refusal::UnknownSendReceipt);
        let posted = self
            .store
            .referenced_thread(&receipt.message_reference)
            .map_err(unrecorded)?
            .filter(|post| post.thread_root.0 == post.reply_to.0)
            .ok_or_else(unknown)?;
        let event = EventId(posted.reply_to.0.clone());
        self.store
            .root(&event)
            .map_err(unrecorded)?
            .filter(|root| root.faculty == receipt.faculty)
            .ok_or_else(unknown)?;
        let room = self.current_room(&posted)?;
        match self.read_post(room, event, PostRelation::Standalone)? {
            PostReading_Data::ReadBack => Ok(receipt.message_reference.clone()),
            PostReading_Data::Different => Err(refused(Refusal::SendMismatch)),
            PostReading_Data::Failure(_) => Err(refused(Refusal::SendNotRead)),
        }
    }

    fn start_thread(&self, start: &ThreadStart) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        if start.subject.0.trim().is_empty() {
            return Err(refused(Refusal::EmptyThreadDescription));
        }
        let begun = self.begun(&start.faculty, None)?;
        let root = self.rooted(
            &begun,
            &start.faculty,
            &start.subject,
            Text(String::new()),
            &PostDestination::Standalone,
        )?;
        self.store
            .issue_reference(message_at(&begun.room_id, None, &root))
            .map_err(unrecorded)
    }

    fn post_in_thread(&self, post: &ThreadPost) -> Result<MessageReference, Output> {
        let _serial = self.serial.locked();
        let (thread, subject) = self.own_thread(&post.faculty, &post.message_reference)?;
        let begun = self.begun(&post.faculty, Some(&thread))?;
        let figures = post.text.figures();
        let pictures = figures
            .charts
            .into_iter()
            .map(|chart| self.drawn(&begun, chart))
            .collect::<Result<Vec<_>, _>>()?;
        self.surveyed(&begun.ready, &begun.session, &begun.room_id)?;
        let event = match self
            .extend_text(&begun, &thread, figures.text)
            .map_err(Output::Unobserved)?
        {
            Extending_Data::EventId(event) => event,
            Extending_Data::Failure(failure) => {
                self.forget_refused(&begun.session, &failure);
                return Err(refused(Refusal::Unposted(failure)));
            }
        };
        self.store
            .keep_root(Root {
                event_id: event.clone(),
                faculty: post.faculty.clone(),
                subject: subject.clone(),
            })
            .map_err(unrecorded)?;
        let receipt = self
            .keep_reply(
                message_at(&begun.room_id, Some(&thread.thread_root), &event),
                &post.message_reference,
                ThreadPurpose::Continuation,
            )
            .map_err(unrecorded)?;
        self.show(&begun, &post.faculty, &subject, Some(&thread), pictures);
        Ok(receipt)
    }

    fn verify_thread_post(&self, receipt: &SendReceipt) -> Result<VerifiedReply, Output> {
        let _serial = self.serial.locked();
        let reply = self.reply_for_receipt(&receipt.message_reference)?;
        let posted = self
            .store
            .referenced_thread(&reply.message_reference)
            .map_err(unrecorded)?
            .ok_or_else(|| refused(Refusal::UnknownReplyReceipt))?;
        self.store
            .root(&EventId(posted.reply_to.0))
            .map_err(unrecorded)?
            .filter(|post| post.faculty == receipt.faculty)
            .ok_or_else(|| refused(Refusal::UnknownReplyReceipt))?;
        let target = MessageReference(reply.in_reply_to_reference.0.clone());
        self.own_thread(&receipt.faculty, &target)?;
        self.verify_recorded_reply(reply)
    }
}

impl<Translator> Nexus<Translator> {
    /// A named, standalone root this faculty sent. A route alone is not
    /// ownership: replying to a thread started by the living keeps a route too.
    fn own_thread(
        &self,
        faculty: &Faculty,
        reference: &MessageReference,
    ) -> Result<(MatrixThread, Subject), Output>
    where
        Self: Signing,
        ReadPost_Data: Carried<Translator, Outcome = PostReading_Data>,
    {
        let unknown = || refused(Refusal::UnknownThread);
        let thread = self
            .store
            .referenced_thread(reference)
            .map_err(unrecorded)?
            .filter(|thread| thread.thread_root.0 == thread.reply_to.0)
            .ok_or_else(unknown)?;
        let event = EventId(thread.thread_root.0.clone());
        let root = self
            .store
            .root(&event)
            .map_err(unrecorded)?
            .filter(|root| &root.faculty == faculty && !root.subject.0.trim().is_empty())
            .ok_or_else(unknown)?;
        let room = self.current_room(&thread)?;
        match self.read_post(room, event, PostRelation::Standalone)? {
            PostReading_Data::ReadBack => Ok((thread, root.subject)),
            PostReading_Data::Different => Err(unknown()),
            PostReading_Data::Failure(_) => Err(refused(Refusal::SendNotRead)),
        }
    }

    fn post_referenced_reply(
        &self,
        reply: &ReferencedReply,
        purpose: ThreadPurpose,
    ) -> Result<MessageReference, Output>
    where
        Self: Carrying,
    {
        let target = self
            .store
            .referenced_thread(&reply.message_reference)
            .map_err(unrecorded)?
            .ok_or_else(|| unknown_message(&reply.message_reference))?;
        let posted = self.carry(
            &reply.communication,
            PostDestination::InThread(&target, purpose.clone()),
        )?;
        self.keep_reply(posted, &reply.message_reference, purpose)
            .map_err(unrecorded)
    }

    fn reply_for_receipt(&self, receipt: &MessageReference) -> Result<RecordedReply, Output> {
        self.store
            .recorded_reply(receipt)
            .map_err(unrecorded)?
            .ok_or_else(|| refused(Refusal::UnknownReplyReceipt))
    }

    fn verify_recorded_reply(&self, reply: RecordedReply) -> Result<VerifiedReply, Output>
    where
        Self: Signing,
        ReadPost_Data: Carried<Translator, Outcome = PostReading_Data>,
    {
        let root = self
            .store
            .referenced_thread(&reply.message_reference)
            .map_err(unrecorded)?
            .ok_or_else(|| refused(Refusal::UnknownReplyReceipt))?;
        let target = self
            .store
            .referenced_thread(&MessageReference(reply.in_reply_to_reference.0.clone()))
            .map_err(unrecorded)?
            .ok_or_else(|| refused(Refusal::UnknownReplyReceipt))?;
        let room = self.current_room(&root)?;
        if room.0 != target.thread_room.0 || root.thread_root != target.thread_root {
            return Err(refused(Refusal::ReplyMismatch));
        }
        let relation =
            PostRelation::Thread(Thread_Data::targeted(&target, reply.thread_purpose.clone()));
        match self.read_post(room, EventId(root.reply_to.0), relation)? {
            PostReading_Data::ReadBack => {}
            PostReading_Data::Different => return Err(refused(Refusal::ReplyMismatch)),
            PostReading_Data::Failure(_) => return Err(refused(Refusal::ReplyNotRead)),
        }
        let proof = VerifiedReply {
            message_reference: reply.message_reference.clone(),
            in_reply_to_reference: reply.in_reply_to_reference.clone(),
        };
        self.store.keep_readback(reply).map_err(unrecorded)?;
        Ok(proof)
    }

    fn current_room(&self, target: &MatrixThread) -> Result<RoomId, Output> {
        self.store
            .chat()
            .map_err(unrecorded)?
            .filter(|chat| chat.room_id.0 == target.thread_room.0)
            .map(|chat| chat.room_id)
            .ok_or_else(|| refused(Refusal::ThreadRoomChanged))
    }

    fn read_post(
        &self,
        room_id: RoomId,
        event_id: EventId,
        post_relation: PostRelation,
    ) -> Result<PostReading_Data, Output>
    where
        Self: Signing,
        ReadPost_Data: Carried<Translator, Outcome = PostReading_Data>,
    {
        let ready = self
            .store
            .configuration()
            .map_err(unrecorded)?
            .ready()
            .ok_or_else(|| refused(Refusal::Unconfigured))?;
        let session = match self.signed_in(&ready).map_err(Output::Unobserved)? {
            Signing_Data::Session(session) => session,
            Signing_Data::Failure(failure) => return Err(refused(Refusal::Unsigned(failure))),
        };
        let reading = ReadPost_Data {
            matrix_client: ready.matrix_client.clone(),
            session: session.clone(),
            room_id,
            event_id,
            post_relation,
            timeout: ready.timeout(),
        }
        .carried(&self.translator)
        .map_err(Output::Unobserved)?;
        if let PostReading_Data::Failure(failure) = &reading {
            self.forget_refused(&session, failure);
        }
        Ok(reading)
    }
}

fn unknown_message(reference: &MessageReference) -> Output {
    refused(Refusal::UnknownMessageReference(reference.clone()))
}

fn refused(refusal: Refusal) -> Output {
    Output::CommunicateRefused(refusal)
}

fn unrecorded(diagnostic: signal_communication_nexus::Diagnostic) -> Output {
    refused(Refusal::Unrecorded(diagnostic))
}

impl<Translator> meta_signal_communication_nexus::Answering for Nexus<Translator> {
    /// Every setting but the text budget is the Nexus's; the text budget is
    /// the translator's, read from its bootstrap, and is refused here. A value kept
    /// wakes the hearing, which may be ready now.
    fn configure(&self, set: &Set) -> Result<Set, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output as MetaOutput;
        if let Set::TextBudget(_) = set {
            return Err(MetaOutput::ConfigureRefused(
                ConfigurationRefusal::TranslatorSetting,
            ));
        }
        let _serial = self.serial.locked();
        self.store.configure(set.clone()).map_err(|diagnostic| {
            MetaOutput::ConfigureRefused(ConfigurationRefusal::Unrecorded(diagnostic))
        })?;
        self.changes.changed();
        Ok(set.clone())
    }

    fn configure_media(
        &self,
        storage: &MediaStorage,
    ) -> Result<MediaStorage, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output::MediaRefused;
        use std::path::{Component, Path, PathBuf};

        let directory = &storage.media_directory.0;
        let path = Path::new(directory);
        if !path.is_absolute()
            || path.components().collect::<PathBuf>().as_os_str() != path.as_os_str()
            || path.components().any(|part| part == Component::ParentDir)
            || directory.chars().any(char::is_control)
            || storage.media_limit.0 <= 0
        {
            return Err(MediaRefused(Diagnostic(
                "picture storage needs a clean absolute directory and a positive byte limit".into(),
            )));
        }
        let _serial = self.serial.locked();
        self.store
            .keep_media(storage.clone())
            .map_err(MediaRefused)?;
        Ok(storage.clone())
    }

    fn read_media(&self) -> Result<MediaSetting, meta_signal_communication_nexus::Output> {
        self.store
            .media()
            .map(|media| media.map_or(MediaSetting::Unset, MediaSetting::MediaStorage))
            .map_err(meta_signal_communication_nexus::Output::MediaRefused)
    }

    fn hold_intake(&self) -> Result<IntakeStatus, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output::IntakeRefused;
        self.store.hold_intake().map_err(IntakeRefused)?;
        self.store.read_intake().map_err(IntakeRefused)
    }

    fn read_intake(&self) -> Result<IntakeStatus, meta_signal_communication_nexus::Output> {
        self.store
            .read_intake()
            .map_err(meta_signal_communication_nexus::Output::IntakeRefused)
    }

    fn quarantine_prior_intake(
        &self,
    ) -> Result<IntakeStatus, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output::IntakeRefused;
        self.store
            .quarantine_prior_intake()
            .map_err(IntakeRefused)?;
        let status = self.store.read_intake().map_err(IntakeRefused);
        self.changes.changed();
        status
    }

    fn resume_intake(&self) -> Result<IntakeStatus, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output::IntakeRefused;
        self.store.resume_intake().map_err(IntakeRefused)?;
        self.changes.changed();
        self.store.read_intake().map_err(IntakeRefused)
    }

    fn settle_public_unknown(
        &self,
        id: &meta_signal_communication_nexus::IntakeCallId,
    ) -> Result<
        meta_signal_communication_nexus::IntakeCallId,
        meta_signal_communication_nexus::Output,
    > {
        use meta_signal_communication_nexus::{Output, PublicUnknownRefused_Data};
        self.store.settle_public_unknown(id).map_err(|reason| {
            Output::PublicUnknownRefused(PublicUnknownRefused_Data {
                intake_call_id: *id,
                public_unknown_refusal: reason,
            })
        })?;
        Ok(*id)
    }

    fn show(&self) -> Result<Configuration, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output as MetaOutput;
        self.store.configuration().map_err(|diagnostic| {
            MetaOutput::ConfigureRefused(ConfigurationRefusal::Unrecorded(diagnostic))
        })
    }
}
