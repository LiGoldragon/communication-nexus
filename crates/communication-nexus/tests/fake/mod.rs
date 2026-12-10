//! A translator that answers each emission as a test scripts it, and keeps
//! every emission it was sent; and a Nexus over a Matrix of its own in a
//! scratch directory.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use communication_nexus::emission::{
    AccessToken, Deliver_Data, Delivering_Data, Emission, Emittable, Hearing_Data, Homeserver,
    Listen_Data, OpenRoom_Data, Opening_Data, Post_Data, Posting_Data, RoomId, Session,
    SignIn_Data, Signing_Data, UserId,
};
use communication_nexus::{Nexus, Opening as _, Store};
use meta_signal_communication_nexus::{
    Answering as _, CallTimeout, Choosing, Credential, Device, FlowProgram, Listening, Living,
    Pause, SecretReader, Set, Unthreaded,
};
use signal_communication_nexus::{Address_Data, Aspect, EventId, Model, Target, Topic};

pub const LIVING: &str = "@li:example.org";
pub const MACHINE: &str = "@machine:example.org";
pub const ROOM: &str = "!chat:example.org";

#[derive(Default)]
pub struct Fake {
    pub signings: Mutex<VecDeque<Signing_Data>>,
    pub posts: Mutex<VecDeque<Posting_Data>>,
    pub listens: Mutex<VecDeque<Hearing_Data>>,
    pub deliveries: Mutex<VecDeque<Delivering_Data>>,
    pub emitted: Mutex<Vec<Emission>>,
    pub posted: AtomicU64,
}

pub fn session() -> Session {
    Session {
        homeserver: Homeserver("https://matrix.example.org".into()),
        user_id: UserId(MACHINE.into()),
        access_token: AccessToken("token".into()),
        device: Device("CommunicationNexus".into()),
    }
}

impl Fake {
    fn emitted(&self, emission: Emission) {
        self.emitted.lock().unwrap().push(emission);
    }

    pub fn sent(&self) -> Vec<Emission> {
        self.emitted.lock().unwrap().clone()
    }

    pub fn delivered(&self) -> Vec<Deliver_Data> {
        self.sent()
            .into_iter()
            .filter_map(|emission| match emission {
                Emission::Deliver(delivery) => Some(delivery),
                _ => None,
            })
            .collect()
    }
}

impl Emittable<Fake> for SignIn_Data {
    fn emit(&self, fake: &Fake) -> Signing_Data {
        fake.emitted(Emission::SignIn(self.clone()));
        fake.signings
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Signing_Data::SignedIn(session()))
    }
}

impl Emittable<Fake> for OpenRoom_Data {
    fn emit(&self, fake: &Fake) -> Opening_Data {
        fake.emitted(Emission::OpenRoom(self.clone()));
        Opening_Data::Opened(RoomId(ROOM.into()))
    }
}

impl Emittable<Fake> for Post_Data {
    fn emit(&self, fake: &Fake) -> Posting_Data {
        fake.emitted(Emission::Post(self.clone()));
        fake.posts.lock().unwrap().pop_front().unwrap_or_else(|| {
            Posting_Data::Posted(EventId(format!(
                "$post{}",
                fake.posted.fetch_add(1, Ordering::Relaxed)
            )))
        })
    }
}

impl Emittable<Fake> for Listen_Data {
    fn emit(&self, fake: &Fake) -> Hearing_Data {
        fake.emitted(Emission::Listen(self.clone()));
        fake.listens
            .lock()
            .unwrap()
            .pop_front()
            .expect("a listen the test scripted")
    }
}

impl Emittable<Fake> for Deliver_Data {
    fn emit(&self, fake: &Fake) -> Delivering_Data {
        fake.emitted(Emission::Deliver(self.clone()));
        fake.deliveries
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Delivering_Data::Delivered)
    }
}

/// A directory of the test's own, removed when it ends.
pub struct Scratch(pub PathBuf);

static SCRATCHES: AtomicU64 = AtomicU64::new(0);

impl Scratch {
    pub fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "communication-nexus-test-{}-{}",
            std::process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Nexus over a fresh Matrix, with the fake translator.
pub fn nexus(scratch: &Scratch) -> Nexus<Fake> {
    let store = Store::open(&scratch.0.join("communication.matrix")).expect("a fresh Matrix");
    Nexus::new(store, Fake::default())
}

pub fn address(topic: &str) -> Target {
    Target::Address(Address_Data {
        aspect: Aspect("Mind".into()),
        topic: Topic(topic.into()),
        model: Model("Opus".into()),
    })
}

/// Every value set but `Unthreaded`, which is ready.
pub fn configure(nexus: &Nexus<Fake>, choosing: Choosing) {
    for set in [
        Set::Credential(Credential("matrix.org/machine".into())),
        Set::SecretReader(SecretReader("/run/current-system/sw/bin/gopass".into())),
        Set::Living(Living(LIVING.into())),
        Set::Device(Device("CommunicationNexus".into())),
        Set::FlowProgram(FlowProgram("/home/li/.local/bin/flow".into())),
        Set::Listening(Listening(30)),
        Set::CallTimeout(CallTimeout(30)),
        Set::Pause(Pause(10)),
        Set::Choosing(choosing),
    ] {
        nexus.configure(&set).expect("a value kept");
    }
}

pub fn unthreaded(nexus: &Nexus<Fake>, target: Option<Target>) {
    nexus
        .configure(&Set::Unthreaded(Unthreaded(target)))
        .expect("a value kept");
}
