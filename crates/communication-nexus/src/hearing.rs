//! The hearing: on a thread of its own, it waits until the configuration is
//! ready and a room is kept, then listens, one listen after another. The
//! first listen of a room only learns how far the room is. Each message of
//! the living's is placed by its thread's root, delivered to the thread the
//! root names, and how far the room is heard is kept after each listen.

use std::time::Duration;

use meta_signal_communication_nexus::Pause;
use nexus_exchange::LaneFailure;
use signal_communication_nexus::{Diagnostic, Faculty, Failure, Subject};

use crate::carrying::Signing as _;
use crate::configuring::Readying as _;
use crate::emission::{
    Deliver_Data, Delivering_Data, Emittable, Hearing_Data, Listen_Data, Place, SignIn_Data,
    Signing_Data, Words,
};
use crate::generated::library::ReadyConfiguration;
use crate::generated::matrix::Chat;
use crate::nexus::{Nexus, Waking as _};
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
    /// Nothing kept: tried again after the pause.
    Failed(HearingFailure, Pause),
}

/// Why a listen was not kept.
#[derive(Debug, PartialEq, Eq)]
pub enum HearingFailure {
    Unsigned(Failure),
    Unheard(Failure),
    LaneFailed(LaneFailure),
    Unrecorded(Diagnostic),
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
        let rooted = match &words.place {
            Place::InThread(root) | Place::Replying(root) => self.store.root(root)?,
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
    /// One turn: a listen, its words delivered and how far the room is
    /// heard kept, or why not.
    fn hear_once(&self) -> Heard;

    /// Every turn, for the daemon's life: still while there is nothing to
    /// listen to, and after a failure until the pause has passed or
    /// something changed.
    fn hear(&self) -> !;
}

impl<Translator> Hearing for Nexus<Translator>
where
    SignIn_Data: Emittable<Translator, Outcome = Signing_Data>,
    Listen_Data: Emittable<Translator, Outcome = Hearing_Data>,
    Deliver_Data: Emittable<Translator, Outcome = Delivering_Data>,
{
    fn hear_once(&self) -> Heard {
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
            Signing_Data::SignedIn(session) => session,
            Signing_Data::Unsigned(failure) => return failed(HearingFailure::Unsigned(failure)),
            Signing_Data::LaneFailed(lane_failure) => {
                return failed(HearingFailure::LaneFailed(lane_failure));
            }
        };
        let heard = match (Listen_Data {
            session: session.clone(),
            room_id: chat.room_id.clone(),
            batch_option: chat.batch_option.clone(),
            listening: ready.listening,
            call_timeout: ready.call_timeout,
        })
        .emit(&self.translator)
        {
            Hearing_Data::Heard(heard) => heard,
            Hearing_Data::Unheard(failure) => {
                self.forget_refused(&session, &failure);
                return failed(HearingFailure::Unheard(failure));
            }
            Hearing_Data::LaneFailed(lane_failure) => {
                return failed(HearingFailure::LaneFailed(lane_failure));
            }
        };
        let first = chat.batch_option.is_none();
        let mut delivered = 0;
        if !first {
            for words in heard
                .words_vector
                .iter()
                .filter(|words| words.user_id.0 == ready.living.0)
            {
                let (faculty, subject) = match self.placed(words, &ready) {
                    Ok(Some(placed)) => placed,
                    Ok(None) => {
                        eprintln!(
                            "Communication Nexus heard {} in no thread it keeps, and no unthreaded faculty is set",
                            words.event_id.0
                        );
                        continue;
                    }
                    Err(diagnostic) => return failed(HearingFailure::Unrecorded(diagnostic)),
                };
                match (Deliver_Data {
                    flow_program: ready.flow_program.clone(),
                    faculty,
                    subject,
                    text: words.text.clone(),
                    call_timeout: ready.call_timeout,
                })
                .emit(&self.translator)
                {
                    Delivering_Data::Delivered => delivered += 1,
                    Delivering_Data::Undelivered(diagnostic) => eprintln!(
                        "Communication Nexus could not deliver {}: {}",
                        words.event_id.0, diagnostic.0
                    ),
                    Delivering_Data::LaneFailed(lane_failure) => {
                        return failed(HearingFailure::LaneFailed(lane_failure));
                    }
                }
            }
        }
        if let Err(diagnostic) = self.store.keep_chat(Chat {
            room_id: chat.room_id,
            batch_option: Some(heard.batch),
        }) {
            return failed(HearingFailure::Unrecorded(diagnostic));
        }
        if first {
            Heard::Learned
        } else {
            Heard::Kept(delivered)
        }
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
                Heard::Learned | Heard::Kept(_) => {}
            }
        }
    }
}
