//! The hearing: on a thread of its own, it waits until the intake is open,
//! the configuration ready and a room kept, then listens, one listen after
//! another. Each message of the living's is placed by its thread's root and
//! kept in the inbox, then the thread the root names is told of it through
//! Flow, once. What a listen heard is kept before Flow is told, so no notice
//! is sent twice; one that Flow does not take is told in the intake.
//!
//! The machine acts on the living alone: a message whose sender, as the
//! homeserver names it, is not the configured living reaches no thread, and
//! one from an account that is not the machine's own is told in the intake.
//! What a listen heard is judged against the intake, the configuration and
//! the room as they are when it answers, under the serial lock, so no value
//! set falls between the judging and the delivery; a listen that answers
//! after one of them changed is dropped, delivered nowhere and kept nowhere.

use std::time::Duration;

use meta_signal_communication_nexus::{LastListen, Missed, Pause, Untold_Data};
use signal_communication_nexus::{Diagnostic, EventId, Faculty, Subject, Text, ThreadRoot};

use crate::carried::Carried;
use crate::carrying::Signing as _;
use crate::configuring::Readying as _;
use crate::configuring::Timing as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, FetchPicture_Data, Hearing_Data, Listen_Data, LocatingFlow as _,
    PictureFetching_Data, Place, RoomId, Session, SignIn_Data, Signing_Data, Timeline, Words,
    Writing,
};
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{Chat, Root};
use crate::nexus::{Locking as _, Nexus, Waking as _};
use crate::referencing::message_at;
use crate::store::Remembering as _;

/// What one turn of the hearing came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// The intake is held, the configuration is not ready, or no room is
    /// kept: nothing to listen to until one of them changes.
    Waiting,
    /// What the listen heard is kept, and each thread was told once.
    Kept,
    /// The intake, the configuration or the room changed while the listen
    /// waited: nothing delivered, nothing kept, and the next is made anew.
    Stale,
    /// Nothing heard: tried again after the pause.
    Failed(LastListen, Pause),
}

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

/// Where one message of his goes: the thread its root names, with the
/// root's subject; the configured unthreaded faculty with no subject; or
/// nowhere.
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
    /// One turn: a listen, what it heard kept and delivered, or why not. The
    /// error is the store's.
    fn hear_once(&self) -> Result<Heard, Diagnostic>;

    /// Every turn, until the store fails: still while there is nothing to
    /// listen to, and after a failure until the pause has passed or
    /// something changed.
    fn hear(&self) -> Diagnostic;
}

impl<Translator> Hearing for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Listen_Data: Carried<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    FetchPicture_Data: Carried<Translator, Outcome = PictureFetching_Data>,
{
    fn hear_once(&self) -> Result<Heard, Diagnostic> {
        if !self.intake.is_open() {
            return Ok(Heard::Waiting);
        }
        let (Some(ready), Some(chat)) = (self.store.configuration()?.ready(), self.store.chat()?)
        else {
            return Ok(Heard::Waiting);
        };
        let failed = |last| Ok(Heard::Failed(last, ready.pause));
        let session = match self.signed_in(&ready) {
            Ok(Signing_Data::Session(session)) => session,
            Ok(Signing_Data::Failure(failure)) => return failed(LastListen::Unsigned(failure)),
            Err(unobserved) => return failed(LastListen::Unobserved(unobserved)),
        };
        let reached = self.reached.locked().clone();
        let heard = match (Listen_Data {
            session: session.clone(),
            room_id: chat.room_id.clone(),
            batch_option: reached
                .filter(|reached| reached.room_id == chat.room_id)
                .unwrap_or(chat.clone())
                .batch_option,
            listening: ready.listening,
            matrix_client: ready.matrix_client.clone(),
            timeout: ready.timeout(),
        })
        .carried(&self.translator)
        {
            Ok(Hearing_Data::Heard(heard)) => heard,
            Ok(Hearing_Data::Failure(failure)) => {
                self.forget_refused(&session, &failure);
                return failed(LastListen::Unheard(failure));
            }
            Err(unobserved) => return failed(LastListen::Unobserved(unobserved)),
        };
        let _serial = self.serial.locked();
        let Some(_running) = self.intake.enter() else {
            return Ok(Heard::Stale);
        };
        let ready = match (self.store.configuration()?.ready(), self.store.chat()?) {
            (Some(now), Some(kept)) if now.living == ready.living && kept == chat => now,
            _ => return Ok(Heard::Stale),
        };
        if heard.timeline == Timeline::OlderLeftOut {
            self.intake.missed(Missed::OlderLeftOut);
        }
        let mut deliveries = Vec::new();
        for words in &heard.words_vector {
            if words.user_id.0 != ready.living.0 {
                if words.user_id != session.user_id {
                    self.intake
                        .missed(Missed::OtherAccount(words.user_id.clone()));
                }
                continue;
            }
            let Some((faculty, subject)) = self.placed(words, &ready)? else {
                self.intake.missed(match words.writing {
                    Writing::Written => Missed::Unplaced(words.event_id.clone()),
                    Writing::Edited => Missed::UnknownEdit(words.event_id.clone()),
                });
                continue;
            };
            let root = words
                .place
                .related_event()
                .map(|id| ThreadRoot(id.to_owned()));
            let message_reference = self.store.issue_reference(message_at(
                &chat.room_id,
                root.as_ref(),
                &words.event_id,
            ))?;
            let text = self.incoming_text(words, &ready, &session, &chat.room_id);
            self.store.keep_incoming(
                message_reference.clone(),
                faculty.clone(),
                subject.clone(),
                text.clone(),
            )?;
            if self.store.root(&words.event_id)?.is_none() {
                self.store.keep_root(Root {
                    event_id: words.event_id.clone(),
                    faculty: faculty.clone(),
                    subject: subject.clone(),
                })?;
            }
            deliveries.push(Deliver_Data {
                located_flow: self.ingress_routing.locate_flow(&ready.flow_program),
                delivery_context: self.ingress_routing.delivery_context.clone(),
                faculty,
                subject,
                text,
                message_reference,
                timeout: ready.timeout(),
            });
        }
        let reached = Chat {
            room_id: chat.room_id,
            batch_option: Some(heard.batch),
        };
        if !heard.words_vector.is_empty() {
            self.store.keep_chat(reached.clone())?;
        }
        *self.reached.locked() = Some(reached);
        for delivery in deliveries {
            let diagnostic = match delivery.carried(&self.translator) {
                Ok(Delivering_Data::Delivered) => continue,
                Ok(Delivering_Data::Undelivered(diagnostic)) => diagnostic,
                Err(unobserved) => Diagnostic(format!("{unobserved:?}")),
            };
            self.intake.missed(Missed::Untold(Untold_Data {
                message_reference: delivery.message_reference,
                diagnostic,
            }));
        }
        Ok(Heard::Kept)
    }

    fn hear(&self) -> Diagnostic {
        loop {
            // The generation is read before the turn looks, so a change
            // while it looks wakes the wait that follows.
            let seen = self.changes.generation();
            match self.hear_once() {
                Ok(Heard::Waiting) => self.changes.await_change(seen),
                Ok(Heard::Failed(last, pause)) => {
                    self.intake.listened(last);
                    self.changes.await_change_within(
                        seen,
                        Duration::from_secs(u64::try_from(pause.0).unwrap_or(0)),
                    );
                }
                Ok(Heard::Kept) => self.intake.listened(LastListen::Heard),
                Ok(Heard::Stale) => {}
                Err(diagnostic) => return diagnostic,
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    FetchPicture_Data: Carried<Translator, Outcome = PictureFetching_Data>,
{
    /// Only placed words from the living reach here.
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
