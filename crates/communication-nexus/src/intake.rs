//! What is let in, what runs, and what the hearing came to. It is kept in
//! memory alone, so every start is open and nothing of it outlives a stop.

use std::sync::{Condvar, Mutex};

use meta_signal_communication_nexus::{
    IntakeMode, IntakeStatus, LastListen, Missed, RunningRequests,
};

use crate::nexus::Locking as _;

/// The intake as the meta socket reads it, and the word a stop waits on.
pub struct Intake {
    status: Mutex<IntakeStatus>,
    settled: Condvar,
}

impl Default for Intake {
    fn default() -> Self {
        Self {
            status: Mutex::new(IntakeStatus {
                intake_mode: IntakeMode::Open,
                running_requests: RunningRequests(0),
                last_listen: LastListen::Unmade,
                missed_vector: Vec::new(),
            }),
            settled: Condvar::new(),
        }
    }
}

/// One request, or one heard batch, let in and not yet ended.
pub struct Running<'intake> {
    intake: &'intake Intake,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.intake.status.locked().running_requests.0 -= 1;
        self.intake.settled.notify_all();
    }
}

impl Intake {
    pub fn status(&self) -> IntakeStatus {
        self.status.locked().clone()
    }

    pub fn is_open(&self) -> bool {
        self.status.locked().intake_mode == IntakeMode::Open
    }

    pub fn set(&self, mode: IntakeMode) -> IntakeStatus {
        let mut status = self.status.locked();
        status.intake_mode = mode;
        status.clone()
    }

    /// Lets one in, or none while held.
    pub fn enter(&self) -> Option<Running<'_>> {
        let mut status = self.status.locked();
        if status.intake_mode == IntakeMode::Held {
            return None;
        }
        status.running_requests.0 += 1;
        Some(Running { intake: self })
    }

    /// Lets nothing more in, and waits until what runs has ended.
    pub fn stop(&self) {
        let mut status = self.status.locked();
        status.intake_mode = IntakeMode::Held;
        drop(
            self.settled
                .wait_while(status, |status| status.running_requests.0 != 0)
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
    }

    /// What a listen came to; a failure is also told in the log.
    pub(crate) fn listened(&self, last: LastListen) {
        if last != LastListen::Heard {
            eprintln!("Communication Nexus listen failed: {last:?}");
        }
        self.status.locked().last_listen = last;
    }

    /// What he wrote and did not reach a thread; it is also told in the log.
    pub(crate) fn missed(&self, missed: Missed) {
        eprintln!("Communication Nexus missed {missed:?}");
        self.status.locked().missed_vector.push(missed);
    }
}
