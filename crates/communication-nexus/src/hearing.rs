//! The hearing: on a thread of its own, it waits until the intake is open,
//! the configuration ready and a room kept, then listens, one listen after
//! another. Each message of the living's is placed by its thread's root and
//! kept in the inbox, then the thread the root names is told of it through
//! Flow. The translator keeps Flow's answer before answering the Nexus;
//! the Nexus journals each terminal event before delivering another. A
//! repeated sync or part can advance without delivering its words again.
//! A gap is kept as a frozen tail and a continuation, advanced one part
//! at a time before the next sync. An empty cursor is checkpointed too.
//!
//! The machine acts on the living alone: a message whose sender, as the
//! homeserver names it, is not the configured living reaches no thread, and
//! one from an account that is not the machine's own is told in the intake.
//! What a listen heard is judged against the intake, the configuration and
//! the room as they are when it answers, under a lock that a value set takes
//! too, so none falls between the judging and the delivery; a listen that
//! answers after one of them changed is dropped, delivered nowhere and kept
//! nowhere. A post under way holds it back in nothing.

use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use meta_signal_communication_nexus::{LastListen, Missed, Pause, Untaken, Untold_Data};
use signal_communication_nexus::{
    Attachment, AttachmentKind, Diagnostic, EventId, Faculty, MatrixFailure, SavedFile, Subject,
};

use crate::carried::Carried;
use crate::carrying::Signing as _;
use crate::configuring::Readying as _;
use crate::configuring::Timing as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, EventDelivery, FetchPicture_Data, From, GapReading_Data,
    GapReading_Data_Read_Data, Hearing_Data, Listen_Data, Place, ReadGap_Data, RoomId, Session,
    SignIn_Data, Signing_Data, Timeline, Words, Writing,
};
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::{CatchUp, Chat, GapStep, Root};
use crate::nexus::{Locking as _, Nexus, Reach, Waking as _};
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
    /// A sync succeeded but did no new work, or did not advance its token.
    Idle(Pause),
    /// The intake, the configuration or the room changed while the listen
    /// waited: nothing delivered, nothing kept, and the next is made anew.
    Stale,
    /// Nothing heard: tried again after the pause.
    Failed(LastListen, Pause),
}

/// Where a message of his goes: the thread its root names, with the
/// root's subject; the configured unthreaded faculty with no subject; or
/// nowhere.
pub trait Placing {
    fn placed(
        &self,
        place: &Place,
        ready: &ReadyConfiguration,
    ) -> Result<Option<(Faculty, Subject)>, Diagnostic>;
}

impl<Translator> Placing for Nexus<Translator> {
    fn placed(
        &self,
        place: &Place,
        ready: &ReadyConfiguration,
    ) -> Result<Option<(Faculty, Subject)>, Diagnostic> {
        let rooted = match place {
            Place::ThreadRoot(root) => self.store.root(&EventId(root.0.clone()))?,
            Place::ReplyTo(reply) => self.store.root(&EventId(reply.0.clone()))?,
            Place::Unthreaded => None,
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

enum Part {
    Sync(Hearing_Data),
    Gap(GapReading_Data_Read_Data),
    Tail,
}

fn failed_gap(why: &str, pause: Pause) -> Heard {
    Heard::Failed(
        LastListen::Unheard(MatrixFailure::Unintelligible(Diagnostic(why.into()))),
        pause,
    )
}

fn pause_duration(pause: Pause) -> Duration {
    // The configuration speaks in seconds. An unusable value must not turn
    // a failed or idle listen into an immediate retry.
    Duration::from_secs(
        u64::try_from(pause.0)
            .ok()
            .and_then(NonZeroU64::new)
            .unwrap_or(NonZeroU64::MIN)
            .get(),
    )
}

impl<Translator> Hearing for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Listen_Data: Carried<Translator, Outcome = Hearing_Data>,
    ReadGap_Data: Carried<Translator, Outcome = GapReading_Data>,
    Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    FetchPicture_Data: Carried<Translator, Outcome = SavedFile>,
{
    fn hear_once(&self) -> Result<Heard, Diagnostic> {
        let (ready, chat, pending, prior) = {
            let mut reached = self.reached.locked();
            if !self.intake.is_open() {
                return Ok(Heard::Waiting);
            }
            let (Some(ready), Some(chat)) =
                (self.store.configuration()?.ready(), self.store.chat()?)
            else {
                return Ok(Heard::Waiting);
            };
            let pending = self.store.catch_up()?;
            if let Some(gap) = &pending {
                if gap.room_id != chat.room_id {
                    // A version that did not know CatchUp may have replaced the room.
                    self.store.close_gap(None)?;
                    *reached = Reach::default();
                    return Ok(failed_gap(
                        "saved gap is for a different room; resuming the current room",
                        ready.pause,
                    ));
                }
                if gap.batch_option != chat.batch_option
                    && reached.recovering.as_ref() != Some(&chat)
                {
                    // A rollback may have heard later words and moved Chat
                    // without consuming the saved gap. Tokens are opaque;
                    // finish its original range separately, then use Chat.
                    *reached = Reach {
                        recovering: Some(chat),
                        ..Reach::default()
                    };
                    return Ok(failed_gap(
                        "saved gap no longer fits the room cursor; recovering its remaining history, then resuming the kept cursor",
                        ready.pause,
                    ));
                }
            }
            (ready, chat, pending, reached.clone())
        };
        let failed = |last| Ok(Heard::Failed(last, ready.pause));
        let session = match self.signed_in(&ready) {
            Ok(Signing_Data::Session(session)) => session,
            Ok(Signing_Data::Failure(failure)) => return failed(LastListen::Unsigned(failure)),
            Err(unobserved) => return failed(LastListen::Unobserved(unobserved)),
        };
        let since = prior
            .chat
            .as_ref()
            .filter(|kept| kept.room_id == chat.room_id)
            .unwrap_or(&chat)
            .batch_option
            .clone();
        let part = match pending.as_ref() {
            Some(gap) => match &gap.gap_range_option {
                None => Part::Tail,
                Some(range) => match (ReadGap_Data {
                    session: session.clone(),
                    room_id: chat.room_id.clone(),
                    gap_range: range.clone(),
                    timeout: ready.timeout(),
                })
                .carried(&self.translator)
                {
                    Ok(GapReading_Data::Read(part)) => Part::Gap(part),
                    Ok(GapReading_Data::Failure(failure)) => {
                        self.forget_refused(&session, &failure);
                        return failed(LastListen::Unheard(failure));
                    }
                    Err(unobserved) => return failed(LastListen::Unobserved(unobserved)),
                },
            },
            None => match (Listen_Data {
                session: session.clone(),
                room_id: chat.room_id.clone(),
                batch_option: since.clone(),
                listening: ready.listening,
                timeout: ready.timeout(),
            })
            .carried(&self.translator)
            {
                Ok(Hearing_Data::Failure(failure)) => {
                    self.forget_refused(&session, &failure);
                    return failed(LastListen::Unheard(failure));
                }
                Ok(heard) => Part::Sync(heard),
                Err(unobserved) => return failed(LastListen::Unobserved(unobserved)),
            },
        };
        let mut reached = self.reached.locked();
        let Some(_running) = self.intake.enter() else {
            return Ok(Heard::Stale);
        };
        let ready = match (self.store.configuration()?.ready(), self.store.chat()?) {
            (Some(now), Some(kept))
                if now.living == ready.living
                    && kept == chat
                    && *reached == prior
                    && self.store.catch_up()? == pending =>
            {
                now
            }
            _ => return Ok(Heard::Stale),
        };
        let blocked = |why: &str| {
            self.intake.missed(Missed::OlderLeftOut);
            Ok(failed_gap(why, ready.pause))
        };
        match (pending, part) {
            (None, Part::Sync(Hearing_Data::Heard(heard))) => {
                if heard.timeline == Timeline::OlderLeftOut && since.is_some() {
                    return blocked("the Matrix client did not close the timeline gap");
                }
                let new_work =
                    self.take_words(&heard.words_vector, &ready, &session, &chat.room_id)?;
                let now = Chat {
                    room_id: chat.room_id,
                    batch_option: Some(heard.batch),
                };
                let mut empty = if prior
                    .chat
                    .as_ref()
                    .is_some_and(|kept| kept.room_id == now.room_id)
                {
                    prior.empty
                } else {
                    0
                };
                if heard.words_vector.is_empty() && now.batch_option != since {
                    empty = empty.saturating_add(1);
                }
                if now.batch_option == chat.batch_option {
                    empty = 0;
                } else if !heard.words_vector.is_empty()
                    || empty >= u64::try_from(heard.empty_checkpoint.0).unwrap_or(1)
                {
                    self.store.keep_chat(now.clone())?;
                    empty = 0;
                }
                let advancing = now.batch_option != since;
                *reached = Reach {
                    chat: Some(now),
                    empty,
                    recovering: None,
                };
                if !advancing || !new_work {
                    return Ok(Heard::Idle(ready.pause));
                }
            }
            (None, Part::Sync(Hearing_Data::Gap(heard))) => {
                if Some(&heard.batch) == since.as_ref() {
                    return blocked("limited sync did not advance the room cursor");
                }
                let range = heard.gap_range;
                self.store.begin_catch_up(CatchUp {
                    room_id: chat.room_id,
                    batch_option: chat.batch_option,
                    batch: heard.batch,
                    gap_range_option: (range.from.0 != range.until.0).then_some(range),
                    words_vector: heard.words_vector,
                })?;
            }
            (Some(mut gap), Part::Gap(part)) => {
                let Some(range) = gap.gap_range_option.take() else {
                    return Ok(Heard::Stale);
                };
                let step = GapStep {
                    room_id: gap.room_id.clone(),
                    batch: gap.batch.clone(),
                    from: range.from,
                };
                if let Some(next) = part.batch_option.filter(|next| *next != range.until.0) {
                    if next.0.is_empty()
                        || next == step.from.0
                        || self.store.consumed(&GapStep {
                            from: From(next.clone()),
                            ..step.clone()
                        })?
                    {
                        return blocked("the Matrix client repeated a gap continuation");
                    }
                    gap.gap_range_option = Some(crate::emission::GapRange {
                        from: From(next),
                        until: range.until,
                    });
                }
                let tail: std::collections::HashSet<_> = gap
                    .words_vector
                    .iter()
                    .map(|words| &words.event_id)
                    .collect();
                self.take_words(
                    part.words_vector
                        .iter()
                        .filter(|words| !tail.contains(&words.event_id)),
                    &ready,
                    &session,
                    &chat.room_id,
                )?;
                self.store.advance_gap(step, gap)?;
            }
            (Some(gap), Part::Tail) => {
                self.take_words(&gap.words_vector, &ready, &session, &chat.room_id)?;
                let resume = if gap.batch_option == chat.batch_option {
                    let next = Chat {
                        room_id: chat.room_id,
                        batch_option: Some(gap.batch),
                    };
                    self.store.close_gap(Some(next.clone()))?;
                    next
                } else {
                    self.store.close_gap(None)?;
                    chat
                };
                *reached = Reach {
                    chat: Some(resume),
                    ..Reach::default()
                };
            }
            _ => return Ok(Heard::Stale),
        }
        Ok(Heard::Kept)
    }

    fn hear(&self) -> Diagnostic {
        loop {
            // The generation is read before the turn looks, so a change
            // while it looks wakes the wait that follows.
            let seen = self.changes.generation();
            let started = Instant::now();
            match self.hear_once() {
                Ok(Heard::Waiting) => self.changes.await_change(seen),
                Ok(Heard::Failed(last, pause)) => {
                    self.intake.listened(last);
                    self.changes
                        .await_change_within(seen, pause_duration(pause));
                }
                Ok(Heard::Kept) => self.intake.listened(LastListen::Heard),
                Ok(Heard::Idle(pause)) => {
                    self.intake.listened(LastListen::Heard);
                    let rest = pause_duration(pause).saturating_sub(started.elapsed());
                    self.changes.await_change_within(seen, rest);
                }
                Ok(Heard::Stale) => match self.store.configuration() {
                    Ok(configuration) => match configuration.pause_option {
                        Some(pause) => self
                            .changes
                            .await_change_within(seen, pause_duration(pause)),
                        None => self.changes.await_change(seen),
                    },
                    Err(diagnostic) => return diagnostic,
                },
                Err(diagnostic) => return diagnostic,
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    FetchPicture_Data: Carried<Translator, Outcome = SavedFile>,
{
    fn take_words<'a>(
        &self,
        words: impl IntoIterator<Item = &'a Words>,
        ready: &ReadyConfiguration,
        session: &Session,
        room: &RoomId,
    ) -> Result<bool, Diagnostic>
    where
        Deliver_Data: Carried<Translator, Outcome = Delivering_Data>,
    {
        let mut took = false;
        for words in words {
            if self.store.completed(&words.event_id)? {
                continue;
            }
            if words.user_id.0 != ready.living.0 {
                if words.user_id != session.user_id {
                    self.intake
                        .missed(Missed::OtherAccount(words.user_id.clone()));
                }
                continue;
            }
            let (message_reference, faculty, subject) = match &words.writing {
                Writing::Written(place) => {
                    let Some((faculty, subject)) = self.placed(place, ready)? else {
                        self.intake.missed(Missed::Unplaced(words.event_id.clone()));
                        continue;
                    };
                    // A message he replies to may itself stand in a thread,
                    // and Matrix roots no thread there: his own is the root.
                    let root = match place {
                        Place::ThreadRoot(root) => Some(root),
                        Place::ReplyTo(_) | Place::Unthreaded => None,
                    };
                    let posted = message_at(room, root, &words.event_id);
                    if self.store.root(&words.event_id)?.is_none() {
                        self.store.keep_root(Root {
                            event_id: words.event_id.clone(),
                            faculty: faculty.clone(),
                            subject: subject.clone(),
                        })?;
                    }
                    (self.store.issue_reference(posted)?, faculty, subject)
                }
                // His edit goes where the message it edits went, whatever the
                // settings are now.
                Writing::Edited(original) => match self.store.heard(original)? {
                    Some(kept) => (kept.message_reference, kept.faculty, kept.subject),
                    None => {
                        self.intake.missed(Missed::UnknownEdit(original.clone()));
                        continue;
                    }
                },
            };
            let attachment_option = self.attached(words, ready, session, room)?;
            self.store.keep_incoming(
                message_reference.clone(),
                faculty.clone(),
                subject.clone(),
                words.text.clone(),
                attachment_option.clone(),
            )?;
            let delivery = Deliver_Data {
                faculty,
                subject,
                text: words.text.clone(),
                attachment_option,
                message_reference,
                timeout: ready.timeout(),
                event_id: words.event_id.clone(),
            };
            let untaken = match delivery.carried(&self.translator) {
                Ok(Delivering_Data::Delivered) => None,
                Ok(Delivering_Data::Undelivered(untaken)) => Some(untaken),
                Err(unobserved) => Some(Untaken::Unobserved(unobserved)),
            };
            self.store.keep_delivery(
                words.event_id.clone(),
                if untaken.is_some() {
                    EventDelivery::Untold
                } else {
                    EventDelivery::Given
                },
            )?;
            took = true;
            if let Some(untaken) = untaken {
                self.intake.missed(Missed::Untold(Untold_Data {
                    message_reference: delivery.message_reference,
                    untaken,
                }));
            }
        }
        Ok(took)
    }

    /// What he sent beside his words; a picture is saved once a place for it
    /// is set. Only placed words from the living reach here.
    fn attached(
        &self,
        words: &Words,
        ready: &ReadyConfiguration,
        session: &Session,
        room: &RoomId,
    ) -> Result<Option<Attachment>, Diagnostic> {
        let Some(mut attachment) = words.attachment_option.clone() else {
            return Ok(None);
        };
        if attachment.attachment_kind == AttachmentKind::Picture
            && let Some(media_storage) = self.store.media()?
        {
            attachment.saved_file = FetchPicture_Data {
                session: session.clone(),
                room_id: room.clone(),
                event_id: words.event_id.clone(),
                media_storage,
                timeout: ready.timeout(),
            }
            .carried(&self.translator)
            .unwrap_or_else(SavedFile::Unobserved);
        }
        Ok(Some(attachment))
    }
}
