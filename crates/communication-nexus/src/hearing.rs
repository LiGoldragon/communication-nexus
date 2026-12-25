//! The hearing: on a thread of its own, it waits until the configuration is
//! ready and a room is kept, then listens, one listen after another. The
//! first listen of a room only learns how far the room is. Each message of
//! the living's is placed by its thread's root, delivered to the thread the
//! root names. A listen is kept before its Flow deliveries so an ambiguous
//! emission or a restart cannot replay it.
//!
//! The machine acts on the living alone: a message whose sender, as the
//! homeserver names it, is not the configured living reaches no thread, and
//! one from an account that is not the machine's own is reported. What a
//! listen heard is judged against the configuration and the room as they
//! are when it answers, under the serial lock, so no value set falls between
//! the judging and the delivery; a listen that answers after the living or
//! the room changed is dropped, delivered nowhere and kept nowhere.

use std::time::Duration;

use meta_signal_communication_nexus::{
    IntakeCallKind, IntakeMode, Listening, Pause, QuarantinedMessages,
};
use nexus::Unobserved;
use signal_communication_nexus::{
    Diagnostic, EventId, Faculty, Failure, Subject, Text, ThreadRoot,
};

use crate::carried::Carried;
use crate::carrying::Signing as _;
use crate::configuring::Readying as _;
use crate::configuring::Timing as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, FetchPicture_Data, Hearing_Data, Listen_Data, LocatingFlow as _,
    PictureFetching_Data, Place, RoomId, Session, SignIn_Data, Signing_Data, Words, Writing,
};
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, Root};
use crate::intake::AdmittingIntake as _;
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::referencing::message_at;
use crate::store::Remembering as _;

/// What one turn of the hearing came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// The configuration is not ready, or no room is kept: nothing to listen
    /// to until one of them changes.
    Waiting,
    /// The room's first listen: how far it is, kept; nothing delivered.
    Learned,
    /// A listen's words placed and delivered, and how far the room is
    /// heard, kept; how many were delivered.
    Kept(usize),
    /// The batch will not be replayed, but at least one notice could not be
    /// positively accounted for.
    KeptUnsettled(usize),
    /// The configuration or the room changed while the listen waited:
    /// nothing delivered, nothing kept, and the next listen is made anew.
    Stale,
    /// Nothing kept: tried again after the pause.
    Failed(HearingFailure, Pause),
}

/// Why a listen was not kept.
#[derive(Debug, PartialEq, Eq)]
pub enum HearingFailure {
    Unsigned(Failure),
    Unheard(Failure),
    Unobserved(Unobserved),
    Unrecorded(Diagnostic),
}

/// Where one message of his goes: the thread its root names, with the
/// root's subject; the configured unthreaded faculty with no subject; or
/// nowhere.
trait RelatedEvent {
    fn related_event(&self) -> Option<&str>;
}

impl RelatedEvent for Place {
    fn related_event(&self) -> Option<&str> {
        match self {
            Self::ThreadRoot(root) => Some(&root.0),
            Self::ReplyTo(reply) => Some(&reply.0),
            Self::Unthreaded => None,
        }
    }
}

pub trait Placing {
    fn placed(
        &self,
        words: &Words,
        ready: &ReadyConfiguration,
    ) -> Result<Option<(Faculty, Subject)>, Diagnostic>;
}

impl<Translator> Placing for Nexus<Translator> {
    fn placed(
        &self,
        words: &Words,
        ready: &ReadyConfiguration,
    ) -> Result<Option<(Faculty, Subject)>, Diagnostic> {
        // His edit goes where the message it edits went, whatever the
        // settings are now; a message that reached no thread gives its edit
        // nowhere to go.
        if words.writing == Writing::Edited {
            return Ok(self
                .store
                .root(&words.event_id)?
                .map(|root| (root.faculty, root.subject)));
        }
        let rooted = match words.place.related_event() {
            Some(id) => self.store.root(&EventId(id.to_owned()))?,
            None => None,
        };
        Ok(match rooted {
            Some(root) => Some((root.faculty, root.subject)),
            None => ready
                .unthreaded
                .0
                .clone()
                .map(|faculty| (faculty, Subject(String::new()))),
        })
    }
}

pub trait Hearing {
    /// One turn: a listen, its words delivered and how far the room is
    /// heard kept, or why not.
    fn hear_once(&self) -> Heard;

    /// Every turn, for the daemon's life: still while there is nothing to
    /// listen to, and after a failure until the pause has passed or
    /// something changed.
    fn hear(&self) -> !;
}

trait HearsAdmittedBatch {
    fn hear_admitted(&self, mode: &IntakeMode) -> Heard;
}

impl<Translator> HearsAdmittedBatch for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Listen_Data: Carried<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    FetchPicture_Data: Carried<Translator, Outcome = PictureFetching_Data>,
{
    fn hear_admitted(&self, mode: &IntakeMode) -> Heard {
        let (ready, chat) = match (
            self.store
                .configuration()
                .map(|configuration| configuration.ready()),
            self.store.chat(),
        ) {
            (Ok(Some(ready)), Ok(Some(chat))) => (ready, chat),
            (Ok(Some(ready)), Err(diagnostic)) => {
                return Heard::Failed(HearingFailure::Unrecorded(diagnostic), ready.pause);
            }
            // A Matrix that cannot be read before the configuration is
            // known has no pause to wait: it waits for the next change.
            (Err(diagnostic), _) => {
                eprintln!(
                    "Communication Nexus cannot read its configuration: {}",
                    diagnostic.0
                );
                return Heard::Waiting;
            }
            (Ok(None), _) | (Ok(Some(_)), Ok(None)) => return Heard::Waiting,
        };
        let failed = |failure| Heard::Failed(failure, ready.pause);
        let session = match self.signed_in(&ready) {
            Ok(Signing_Data::Session(session)) => session,
            Ok(Signing_Data::Failure(failure)) => {
                return failed(HearingFailure::Unsigned(failure));
            }
            Err(unobserved) => return failed(HearingFailure::Unobserved(unobserved)),
        };
        let heard = match (Listen_Data {
            session: session.clone(),
            room_id: chat.room_id.clone(),
            batch_option: chat.batch_option.clone(),
            listening: match mode {
                IntakeMode::Quarantining => Listening(0),
                _ => ready.listening,
            },
            matrix_client: ready.matrix_client.clone(),
            timeout: ready.timeout(),
        })
        .carried(&self.translator)
        {
            Ok(Hearing_Data::Heard(heard)) => Some(heard),
            Ok(Hearing_Data::TimelineLimited) => None,
            Ok(Hearing_Data::Failure(failure)) => {
                self.forget_refused(&session, &failure);
                return failed(HearingFailure::Unheard(failure));
            }
            Err(unobserved) => return failed(HearingFailure::Unobserved(unobserved)),
        };
        let _serial = self.serial.locked();
        let ready = match (
            self.store
                .configuration()
                .map(|configuration| configuration.ready()),
            self.store.chat(),
        ) {
            (Ok(Some(now)), Ok(Some(kept))) if now.living == ready.living && kept == chat => now,
            (Err(diagnostic), _) | (_, Err(diagnostic)) => {
                return failed(HearingFailure::Unrecorded(diagnostic));
            }
            (Ok(_), Ok(_)) => return Heard::Stale,
        };
        let Some(heard) = heard else {
            return match self.store.limit_intake() {
                Ok(()) => Heard::Waiting,
                Err(diagnostic) => failed(HearingFailure::Unrecorded(diagnostic)),
            };
        };
        if *mode == IntakeMode::Quarantining {
            let result = (|| {
                let references = heard
                    .words_vector
                    .iter()
                    .filter(|words| words.user_id.0 == ready.living.0)
                    .map(|words| {
                        let root = words
                            .place
                            .related_event()
                            .map(|id| ThreadRoot(id.to_owned()));
                        self.store.issue_reference(message_at(
                            &chat.room_id,
                            root.as_ref(),
                            &words.event_id,
                        ))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                self.store.keep_quarantined(
                    Chat {
                        room_id: chat.room_id,
                        batch_option: Some(heard.batch),
                    },
                    QuarantinedMessages(references),
                )
            })();
            return match result {
                Ok(()) => Heard::Learned,
                Err(diagnostic) => failed(HearingFailure::Unrecorded(diagnostic)),
            };
        }
        let first = chat.batch_option.is_none();
        let mut pending_deliveries = Vec::new();
        if !first {
            for words in &heard.words_vector {
                if words.user_id.0 != ready.living.0 {
                    if words.user_id != session.user_id {
                        eprintln!(
                            "Communication Nexus heard from another account: it reaches no thread"
                        );
                    }
                    continue;
                }
                let (faculty, subject) = match self.placed(words, &ready) {
                    Ok(Some(placed)) => placed,
                    Ok(None) => {
                        match words.writing {
                            Writing::Written => eprintln!(
                                "Communication Nexus heard outside a kept thread, and no unthreaded faculty is set"
                            ),
                            Writing::Edited => eprintln!(
                                "Communication Nexus heard an edit of a message that reached no thread"
                            ),
                        }
                        continue;
                    }
                    Err(diagnostic) => return failed(HearingFailure::Unrecorded(diagnostic)),
                };
                let root = words
                    .place
                    .related_event()
                    .map(|id| ThreadRoot(id.to_owned()));
                let thread = message_at(&chat.room_id, root.as_ref(), &words.event_id);
                let message_reference = match self.store.issue_reference(thread) {
                    Ok(reference) => reference,
                    Err(diagnostic) => return failed(HearingFailure::Unrecorded(diagnostic)),
                };
                let text = self.incoming_text(words, &ready, &session, &chat.room_id);
                if let Err(diagnostic) = self.store.keep_incoming(
                    message_reference.clone(),
                    faculty.clone(),
                    subject.clone(),
                    text.clone(),
                ) {
                    return failed(HearingFailure::Unrecorded(diagnostic));
                }
                // The addressed inbox is independent of the Flow notice.
                // Keep the route even if that notice does not get through.
                match self.store.root(&words.event_id) {
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        if let Err(diagnostic) = self.store.keep_root(Root {
                            event_id: words.event_id.clone(),
                            faculty: faculty.clone(),
                            subject: subject.clone(),
                        }) {
                            return failed(HearingFailure::Unrecorded(diagnostic));
                        }
                    }
                    Err(diagnostic) => return failed(HearingFailure::Unrecorded(diagnostic)),
                }
                pending_deliveries.push(Deliver_Data {
                    located_flow: self.ingress_routing.locate_flow(&ready.flow_program),
                    delivery_context: self.ingress_routing.delivery_context.clone(),
                    faculty,
                    subject,
                    text,
                    message_reference,
                    timeout: ready.timeout(),
                });
            }
        }
        // Never submit while this batch can still be heard again on restart.
        // The inbox is already kept; a crash after this point may leave its
        // Flow notice unsent rather than sending any notice a second time.
        if let Err(diagnostic) = self.store.keep_chat(Chat {
            room_id: chat.room_id,
            batch_option: Some(heard.batch),
        }) {
            return failed(HearingFailure::Unrecorded(diagnostic));
        }
        if let Err(diagnostic) = self.store.checkpoint_intake() {
            eprintln!(
                "Communication Nexus could not attest the new checkpoint: {}",
                diagnostic.0
            );
            return Heard::KeptUnsettled(0);
        }
        if first {
            return Heard::Learned;
        }
        let mut delivered = 0;
        let mut unsettled = false;
        for delivery in pending_deliveries {
            let reference = &delivery.message_reference.0;
            match delivery.carried(&self.translator) {
                Ok(Delivering_Data::Delivered) => delivered += 1,
                Ok(Delivering_Data::Undelivered(diagnostic)) => {
                    unsettled = true;
                    eprintln!(
                        "Communication Nexus could not deliver {reference}: {}",
                        diagnostic.0
                    );
                }
                Err(unobserved) => {
                    unsettled = true;
                    eprintln!(
                        "Communication Nexus did not observe delivery of {reference}: {unobserved:?}"
                    );
                }
            }
        }
        if unsettled {
            Heard::KeptUnsettled(delivered)
        } else {
            Heard::Kept(delivered)
        }
    }
}

impl<Translator> Nexus<Translator>
where
    FetchPicture_Data: Carried<Translator, Outcome = PictureFetching_Data>,
{
    /// Only placed words from the living reach here, within the admitted batch.
    /// Both notices use this same text, with or without a saved file.
    fn incoming_text(
        &self,
        words: &Words,
        ready: &ReadyConfiguration,
        session: &Session,
        room: &RoomId,
    ) -> Text {
        let Some(picture) = &words.incoming_picture_option else {
            return words.text.clone();
        };
        let result = match self.store.media() {
            Ok(Some(media_storage)) => FetchPicture_Data {
                matrix_client: ready.matrix_client.clone(),
                session: session.clone(),
                room_id: room.clone(),
                living: ready.living.clone(),
                event_id: words.event_id.clone(),
                incoming_picture: picture.clone(),
                writing: words.writing.clone(),
                media_storage,
                timeout: ready.timeout(),
            }
            .carried(&self.translator)
            .unwrap_or_else(|_| {
                PictureFetching_Data::Unavailable(Diagnostic(
                    "the attachment fetch did not answer".into(),
                ))
            }),
            Ok(None) => PictureFetching_Data::Unavailable(Diagnostic(
                "picture storage is not configured".into(),
            )),
            Err(_) => PictureFetching_Data::Unavailable(Diagnostic(
                "picture storage could not be read".into(),
            )),
        };
        let mut text = words.text.0.clone();
        if picture.picture_name.0 != text {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&picture.picture_name.0);
        }
        match result {
            PictureFetching_Data::FilePath(path) => {
                text.push_str(&format!("\nPicture: {}", path.0))
            }
            PictureFetching_Data::Unavailable(reason) => {
                text.push_str(&format!("\nPicture unavailable: {}", reason.0))
            }
        }
        Text(text)
    }
}

impl<Translator> Hearing for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Listen_Data: Carried<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    FetchPicture_Data: Carried<Translator, Outcome = PictureFetching_Data>,
{
    fn hear_once(&self) -> Heard {
        let permit = match self.store.admit_intake(IntakeCallKind::MatrixBatch) {
            Ok(Some(permit)) => permit,
            Ok(None) => return Heard::Waiting,
            Err(diagnostic) => {
                eprintln!(
                    "Communication Nexus could not admit the hearing: {}",
                    diagnostic.0
                );
                return Heard::Waiting;
            }
        };
        let heard = self.hear_admitted(permit.mode());
        if !matches!(heard, Heard::KeptUnsettled(_))
            && let Err(diagnostic) = permit.settled()
        {
            eprintln!(
                "Communication Nexus could not keep the hearing's settlement: {}",
                diagnostic.0
            );
        }
        heard
    }

    fn hear(&self) -> ! {
        loop {
            // The generation is read before the turn looks, so a change
            // while it looks wakes the wait that follows.
            let seen = self.changes.generation();
            match self.hear_once() {
                Heard::Waiting => self.changes.await_change(seen),
                Heard::Failed(failure, pause) => {
                    eprintln!("Communication Nexus listen failed: {failure:?}");
                    self.changes.await_change_within(
                        seen,
                        Duration::from_secs(u64::try_from(pause.0).unwrap_or(0)),
                    );
                }
                Heard::Learned | Heard::Kept(_) | Heard::KeptUnsettled(_) | Heard::Stale => {}
            }
        }
    }
}
