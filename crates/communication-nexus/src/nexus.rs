//! The running Nexus: its Matrix, its translator, the session it holds in
//! memory alone, and the word the hearing waits on. A Communicate and a
//! value set are carried one at a time, under the serial lock. The hearing
//! takes it only to judge and deliver what a listen heard, never while it
//! listens, so a listen never holds a Communicate back and no value set
//! falls between what is heard and where it is delivered.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use meta_signal_communication_nexus::{Configuration, ConfigurationRefusal, Set};
use signal_communication_nexus::{
    Communication, EventId, FileCommunication, Output, ThreadCommunication,
};

use crate::carried::Carried;
use crate::carrying::Uncarried;
use crate::emission::{
    Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Extend_Data, Extending_Data,
    Hearing_Data, Listen_Data, Load_Data, Loading_Data, OpenRoom_Data, Opening_Data, Post_Data,
    Posting_Data, Session, Show_Data, Showing_Data, SignIn_Data, Signing_Data, Survey_Data,
    Surveying_Data, Upload_Data, Uploading_Data,
};
use crate::store::{Remembering as _, Store};

/// The Nexus whole. Its locks are taken in one order: the serial lock, then
/// the session, then the store's own; the changes' lock is taken alone.
pub struct Nexus<Translator> {
    pub store: Store,
    pub translator: Translator,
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
    pub fn new(store: Store, translator: Translator) -> Self {
        Self {
            store,
            translator,
            serial: Mutex::new(()),
            session: Mutex::new(None),
            changes: Changes::default(),
        }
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
{
    fn communicate(&self, communication: &Communication) -> Result<EventId, Output> {
        use crate::carrying::Carrying as _;
        self.carry(communication, None).map_err(Output::from)
    }
    fn communicate_in_thread(&self, reply: &ThreadCommunication) -> Result<EventId, Output> {
        use crate::carrying::Carrying as _;
        self.carry(&reply.communication, Some(&reply.matrix_thread))
            .map_err(Output::from)
    }

    fn communicate_file(&self, file: &FileCommunication) -> Result<EventId, Output> {
        use crate::unfolding::Unfolding as _;
        self.unfold(file).map_err(Output::from)
    }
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

    fn show(&self) -> Result<Configuration, meta_signal_communication_nexus::Output> {
        use meta_signal_communication_nexus::Output as MetaOutput;
        self.store.configuration().map_err(|diagnostic| {
            MetaOutput::ConfigureRefused(ConfigurationRefusal::Unrecorded(diagnostic))
        })
    }
}
