//! A translator that answers each emission as a test scripts it, and keeps
//! every emission it was sent; and a Nexus over a Matrix of its own in a
//! scratch directory.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use communication_nexus::emission::{
    Access, AccessToken, Audience, Content, ContentUri, Deliver_Data, Delivering_Data,
    DeliveryContext, Draw_Data, Drawing_Data, Emission, FetchPicture_Data, FlowSocket,
    FlowSocketVariable, Hearing_Data, Height, Homeserver, IngressRouting, Listen_Data, Load_Data,
    Loading_Data, OpenRoom_Data, Opening_Data, Picture, Post_Data, PostReading_Data, Posting_Data,
    ReadPost_Data, RoomId, Session, SignIn_Data, Signing_Data, Size, Survey_Data, Surveying_Data,
    Upload_Data, Uploading_Data, Width,
};
use communication_nexus::{Carried, Nexus, Opening as _, Store};
use meta_signal_communication_nexus::{
    Answering as _, CallTimeout, Choosing, Credential, Device, Entry, FlowProgram, Listening,
    Living, MatrixClient, Pause, Program, Renderer, SecretReader, Set, Unthreaded,
};
use nexus::Unobserved;
use signal_communication_nexus::UserId;
use signal_communication_nexus::{Domain, EventId, Faculty, Role, SavedFile, Text};

pub const LIVING: &str = "@li:example.org";
pub const MACHINE: &str = "@machine:example.org";
pub const ROOM: &str = "!chat:example.org";

#[derive(Default)]
pub struct Fake {
    pub signings: Mutex<VecDeque<Signing_Data>>,
    pub surveys: Mutex<VecDeque<Surveying_Data>>,
    pub draws: Mutex<VecDeque<Drawing_Data>>,
    pub postings: Mutex<VecDeque<Result<Posting_Data, Unobserved>>>,
    pub listens: Mutex<VecDeque<Hearing_Data>>,
    pub listen_gate: Mutex<Option<ListenGate>>,
    pub readbacks: Mutex<VecDeque<PostReading_Data>>,
    pub pictures: Mutex<VecDeque<Result<SavedFile, Unobserved>>>,
    pub deliveries: Mutex<VecDeque<Result<Delivering_Data, Unobserved>>>,
    pub loads: Mutex<VecDeque<Loading_Data>>,
    pub uploads: Mutex<VecDeque<Uploading_Data>>,
    pub emitted: Mutex<Vec<Emission>>,
    pub posted: AtomicU64,
    pub drawn: AtomicU64,
    pub uploaded: AtomicU64,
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

    /// The name of every emission, in order; of a post, what it holds.
    pub fn kinds(&self) -> Vec<&'static str> {
        self.sent()
            .iter()
            .map(|emission| match emission {
                Emission::SignIn(_) => "SignIn",
                Emission::OpenRoom(_) => "OpenRoom",
                Emission::Survey(_) => "Survey",
                Emission::Draw(_) => "Draw",
                Emission::Post(post) => match post.content {
                    Content::Written(_) => "Written",
                    Content::Shown(_) => "Shown",
                },
                Emission::Listen(_) => "Listen",
                Emission::Deliver(_) => "Deliver",
                Emission::Load(_) => "Load",
                Emission::Upload(_) => "Upload",
                Emission::ReadPost(_) => "ReadPost",
                Emission::FetchPicture(_) => "FetchPicture",
            })
            .collect()
    }

    pub fn posts(&self) -> Vec<Post_Data> {
        self.sent()
            .into_iter()
            .filter_map(|emission| match emission {
                Emission::Post(post) => Some(post),
                _ => None,
            })
            .collect()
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

impl Carried<Fake> for SignIn_Data {
    fn carried(&self, fake: &Fake) -> Result<Signing_Data, Unobserved> {
        fake.emitted(Emission::SignIn(self.clone()));
        Ok(fake
            .signings
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Signing_Data::Session(session())))
    }
}

impl Carried<Fake> for OpenRoom_Data {
    fn carried(&self, fake: &Fake) -> Result<Opening_Data, Unobserved> {
        fake.emitted(Emission::OpenRoom(self.clone()));
        Ok(Opening_Data::RoomId(RoomId(ROOM.into())))
    }
}

/// The room as the Nexus opens it: the machine and the living alone, closed
/// to the rest.
pub fn private() -> Audience {
    Audience {
        user_id_vector: vec![UserId(MACHINE.into()), UserId(LIVING.into())],
        access: Access::Closed,
    }
}

impl Carried<Fake> for Survey_Data {
    fn carried(&self, fake: &Fake) -> Result<Surveying_Data, Unobserved> {
        fake.emitted(Emission::Survey(self.clone()));
        Ok(fake
            .surveys
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Surveying_Data::Audience(private())))
    }
}

impl Carried<Fake> for Draw_Data {
    fn carried(&self, fake: &Fake) -> Result<Drawing_Data, Unobserved> {
        fake.emitted(Emission::Draw(self.clone()));
        Ok(fake.draws.lock().unwrap().pop_front().unwrap_or_else(|| {
            Drawing_Data::Picture(Picture {
                content_uri: ContentUri(format!(
                    "mxc://example.org/picture{}",
                    fake.drawn.fetch_add(1, Ordering::Relaxed)
                )),
                width: Width(640),
                height: Height(480),
                size: Size(12_345),
            })
        }))
    }
}

/// A file reads as the test scripts it; unscripted, it is empty.
impl Carried<Fake> for Load_Data {
    fn carried(&self, fake: &Fake) -> Result<Loading_Data, Unobserved> {
        fake.emitted(Emission::Load(self.clone()));
        Ok(fake
            .loads
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Loading_Data::Text(Text(String::new()))))
    }
}

impl Carried<Fake> for Upload_Data {
    fn carried(&self, fake: &Fake) -> Result<Uploading_Data, Unobserved> {
        fake.emitted(Emission::Upload(self.clone()));
        Ok(fake.uploads.lock().unwrap().pop_front().unwrap_or_else(|| {
            Uploading_Data::Picture(Picture {
                content_uri: ContentUri(format!(
                    "mxc://example.org/upload{}",
                    fake.uploaded.fetch_add(1, Ordering::Relaxed)
                )),
                width: Width(320),
                height: Height(240),
                size: Size(2_048),
            })
        }))
    }
}

impl Carried<Fake> for Post_Data {
    fn carried(&self, fake: &Fake) -> Result<Posting_Data, Unobserved> {
        fake.emitted(Emission::Post(self.clone()));
        fake.postings
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| {
                Ok(Posting_Data::EventId(EventId(format!(
                    "$post{}",
                    fake.posted.fetch_add(1, Ordering::Relaxed)
                ))))
            })
    }
}

/// A listen held open: it tells the test it has begun, and answers once the
/// test lets it.
pub struct ListenGate {
    pub begun: Sender<()>,
    pub answer: Receiver<()>,
}

impl Carried<Fake> for Listen_Data {
    fn carried(&self, fake: &Fake) -> Result<Hearing_Data, Unobserved> {
        fake.emitted(Emission::Listen(self.clone()));
        let gate = fake.listen_gate.lock().unwrap().take();
        if let Some(gate) = gate {
            gate.begun.send(()).unwrap();
            gate.answer.recv().unwrap();
        }
        Ok(fake
            .listens
            .lock()
            .unwrap()
            .pop_front()
            .expect("a listen the test scripted"))
    }
}

impl Carried<Fake> for Deliver_Data {
    fn carried(&self, fake: &Fake) -> Result<Delivering_Data, Unobserved> {
        fake.emitted(Emission::Deliver(self.clone()));
        fake.deliveries
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(Delivering_Data::Delivered))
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
    let store = Store::open(
        &scratch.0.join("communication.matrix"),
        std::sync::mpsc::channel().0,
    )
    .expect("a fresh Matrix");
    Nexus::new(store, Fake::default(), ingress_routing())
}

pub fn ingress_routing() -> IngressRouting {
    IngressRouting {
        program: Program("/fixture/env".into()),
        flow_socket_variable: FlowSocketVariable("FLOW_SOCKET".into()),
        flow_socket: FlowSocket("/fixture/incumbent/flow.sock".into()),
        delivery_context: DeliveryContext::ShortReference,
    }
}

pub fn faculty(domain: &str) -> Faculty {
    Faculty {
        role: Role("Code".into()),
        domain: Domain(domain.into()),
    }
}

pub fn renderer() -> Renderer {
    Renderer {
        program: Program("/run/current-system/sw/bin/communication-render".into()),
        argument_vector: vec![],
    }
}

pub fn matrix_client() -> MatrixClient {
    MatrixClient(Program(
        "/run/current-system/sw/bin/communication-matrix".into(),
    ))
}

/// Every value set but `Unthreaded`, which is ready.
pub fn configure(nexus: &Nexus<Fake>, choosing: Choosing) {
    for set in [
        Set::Credential(Credential::Password(Entry("matrix.org/machine".into()))),
        Set::SecretReader(SecretReader("/run/current-system/sw/bin/gopass".into())),
        Set::Living(Living(LIVING.into())),
        Set::Device(Device("CommunicationNexus".into())),
        Set::FlowProgram(FlowProgram("/home/li/.local/bin/flow".into())),
        Set::Listening(Listening(30)),
        Set::CallTimeout(CallTimeout(30)),
        Set::Pause(Pause(10)),
        Set::Choosing(choosing),
        Set::Renderer(renderer()),
        Set::MatrixClient(matrix_client()),
    ] {
        nexus.configure(&set).expect("a value kept");
    }
}

pub fn unthreaded(nexus: &Nexus<Fake>, faculty: Option<Faculty>) {
    nexus
        .configure(&Set::Unthreaded(Unthreaded(faculty)))
        .expect("a value kept");
}

impl Carried<Fake> for ReadPost_Data {
    fn carried(&self, fake: &Fake) -> Result<PostReading_Data, Unobserved> {
        fake.emitted(Emission::ReadPost(self.clone()));
        Ok(fake
            .readbacks
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(PostReading_Data::Different))
    }
}

impl Carried<Fake> for FetchPicture_Data {
    fn carried(&self, fake: &Fake) -> Result<SavedFile, Unobserved> {
        fake.emitted(Emission::FetchPicture(self.clone()));
        fake.pictures
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected picture fetch")
    }
}
