//! This Nexus's bodies for the shared serving: the bounds its public socket
//! is served within, its meta answer and its public answer. Its name is the
//! core's, which its translator names it by too; its Matrix is
//! `communication.matrix` in its place's state directory. Neither socket
//! carries a subscription.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use communication_nexus::{
    AdmittingIntake as _, CommunicationNexus, Hearing as _, IngressRouting, Nexus, Opening as _,
    ReadingIntake as _, Store,
};
use meta_signal_communication_nexus as meta;
use nexus_exchange::{MemoryPlacing as _, Named as _, ValidAdmission};
use nexus_serving::{
    ConnectionServing, EmissionLane, Listeners, Listening, MetaAnswering, MetaConnection,
    MetaServing, PeerAdmitting, PublicConnection, PublicServing, Rejection, Reply,
    SubscriptionClosing, TransportBounded, Unobserved,
};
use shared_translator::placement::Place;
use shared_translator::{Caller, PeerIdentity};
use signal::{Frame, FrameCapacity};
use signal_communication_nexus::{Answerable as _, Input, Output, Refusal};

use crate::emitting::PairedTranslator;

/// The bounds the public socket is served within: the admission the pair
/// launcher handed the Nexus.
pub struct Bounds {
    pub admission: ValidAdmission,
}

impl TransportBounded for Bounds {
    fn transport_timeout(&self) -> Duration {
        self.admission.deadline
    }

    fn frame_capacity(&self) -> FrameCapacity {
        FrameCapacity::from(self.admission.frame_capacity)
    }
}

/// Everything one served Nexus holds: the Nexus itself, its emissions carried
/// to its paired translator, its listeners and its bounds.
pub struct Serving {
    pub nexus: Nexus<PairedTranslator>,
    pub listeners: Listeners<CommunicationNexus>,
    pub bounds: Arc<Bounds>,
}

/// The served Nexus, shared by the accepting threads, the hearing and every
/// connection's task.
#[derive(Clone)]
pub struct Daemon {
    pub serving: Arc<Serving>,
}

/// How the daemon starts: bound, then served.
pub trait DaemonStarting: Sized {
    /// Binds the meta socket in `place` and opens the Matrix in its state
    /// directory. Every emission goes to the translator's public socket in
    /// the same place.
    fn bind(
        place: &Place,
        admission: ValidAdmission,
        translator: PeerIdentity,
        ingress_routing: IngressRouting,
        initial_intake: Option<meta::IntakeMode>,
    ) -> Result<Self, Box<dyn std::error::Error>>;

    /// Opens the public socket at once, so a Communicate before the
    /// configuration is ready is answered `Unconfigured`; starts the
    /// hearing; and serves until a listener fails, answering with that
    /// failure: the meta accepting and the public accepting each on a
    /// thread of its own, both sockets' connections on `runtime`.
    fn serve(self, runtime: tokio::runtime::Handle) -> Result<(), Box<dyn std::error::Error>>;
}

/// The listener that could no longer accept, which ends the daemon.
#[derive(Debug)]
pub enum ListenerFailure {
    /// The meta socket's listener.
    Meta(std::io::Error),
    /// The public socket's listener.
    Public(std::io::Error),
}

impl std::fmt::Display for ListenerFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let title = CommunicationNexus::title().0;
        match self {
            Self::Meta(error) => write!(formatter, "{title} meta listener failed: {error}"),
            Self::Public(error) => write!(formatter, "{title} public listener failed: {error}"),
        }
    }
}

impl std::error::Error for ListenerFailure {}

impl DaemonStarting for Daemon {
    fn bind(
        place: &Place,
        admission: ValidAdmission,
        translator: PeerIdentity,
        ingress_routing: IngressRouting,
        initial_intake: Option<meta::IntakeMode>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let listeners = Listeners::<CommunicationNexus>::bind(place, admission, translator)?;
        let lane = EmissionLane::from(listeners.paths().translator.clone());
        // The shared layer names `<name>.memory`; this Nexus's store is a
        // Matrix, which matrix-engine keeps as `<name>.matrix`.
        let store = Store::open(
            &place
                .memory_path(CommunicationNexus::name())
                .with_extension("matrix"),
        )
        .map_err(|diagnostic| diagnostic.0)?;
        store
            .prepare_intake(initial_intake)
            .map_err(|diagnostic| diagnostic.0)?;
        Ok(Self {
            serving: Arc::new(Serving {
                nexus: Nexus::new(store, PairedTranslator { lane, admission }, ingress_routing),
                listeners,
                bounds: Arc::new(Bounds { admission }),
            }),
        })
    }

    fn serve(self, runtime: tokio::runtime::Handle) -> Result<(), Box<dyn std::error::Error>> {
        use tokio::signal::unix::{SignalKind, signal};

        // The pair's ordered shutdown keeps the translator alive until
        // this daemon has finished its already admitted work.
        let (mut terminate, mut interrupt) = {
            let _entered = runtime.enter();
            (
                signal(SignalKind::terminate())?,
                signal(SignalKind::interrupt())?,
            )
        };
        let listener = self.serving.listeners.stage_public()?;
        self.serving.listeners.publish_public(listener);
        let hearing = Arc::clone(&self.serving);
        std::thread::spawn(move || hearing.nexus.hear());
        let (failed, failure) = mpsc::channel();
        let shutting_down = Arc::clone(&self.serving);
        let stopped = failed.clone();
        runtime.spawn(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
            let _ = tokio::task::spawn_blocking(move || {
                shutting_down.nexus.store.drain_for_shutdown();
                let _ = stopped.send(Ok(()));
            })
            .await;
        });
        // The meta socket admits the paired translator alone; each of its
        // connections is served on the runtime, side by side.
        let meta = Arc::new(self.clone());
        let meta_runtime = runtime.clone();
        let meta_failed = failed.clone();
        std::thread::spawn(move || {
            let error = loop {
                match meta.serving.listeners.accept_meta() {
                    Ok(stream) => {
                        meta_runtime.spawn(MetaConnection::<Daemon>::serve(
                            stream,
                            Arc::clone(&meta),
                            meta.serving.bounds.admission,
                        ));
                    }
                    Err(error) => break error,
                }
            };
            let _ = meta_failed.send(Err(ListenerFailure::Meta(error)));
        });
        // The public socket keeps nobody out: every caller, the translator or a
        // direct one, has the one authority this Nexus's PeerAdmitting names.
        let public = self;
        std::thread::spawn(move || {
            let error = loop {
                match public.serving.listeners.accept_public(&public) {
                    Ok(accepted) => {
                        runtime.spawn(PublicConnection::<Daemon>::serve(
                            accepted.stream,
                            (),
                            public.clone(),
                            Arc::clone(&public.serving.bounds),
                        ));
                    }
                    Err(error) => break error,
                }
            };
            let _ = failed.send(Err(ListenerFailure::Public(error)));
        });
        failure.recv()?.map_err(Into::into)
    }
}

/// The meta socket: Configure sets one value and Show reads the
/// configuration out, each answered once. The text budget is the
/// translator's, read from its bootstrap, so one sent here is refused.
impl MetaAnswering for Daemon {
    type Component = CommunicationNexus;
    type Query = meta::Input;
    type Response = meta::Output;
    type State = Infallible;
    type Change = Infallible;

    fn answer(&self, input: meta::Input) -> Reply<meta::Output, Infallible, Infallible> {
        Reply::Once(meta::Answerable::answer(&input, &self.serving.nexus))
    }

    fn subscribed(frame: Frame<Infallible, Infallible>) -> meta::Output {
        match frame {
            Frame::Opened(never) | Frame::Lagged(never) => match never {},
            Frame::Changed(never) => match never {},
        }
    }
}

/// The public socket keeps nobody out: the translator and a caller that
/// reaches the socket directly each have the one authority there is, so each
/// is answered alike.
impl PeerAdmitting for Daemon {
    type Authority = ();

    fn translator() {}

    fn peer(&self, _caller: &Caller) {}
}

impl PublicServing for Daemon {
    type Component = CommunicationNexus;
    type Query = Input;
    type Response = Output;
    type Output = Output;
    type State = Infallible;
    type Change = Infallible;
    type Configuration = Bounds;
    type Authority = ();
    type Grant = ();
    type Input = Input;

    fn configuration(&self) -> Option<Arc<Bounds>> {
        Some(Arc::clone(&self.serving.bounds))
    }

    fn admitted(&self, _authority: &(), _caller: &Caller, query: Input) -> Option<((), Input)> {
        Some(((), query))
    }

    fn answer(
        &self,
        _grant: (),
        input: Input,
        _configuration: Arc<Bounds>,
    ) -> Reply<Output, Infallible, Infallible> {
        // Inbox reads the persisted view without contacting Matrix or
        // changing the store. It is not an intake call, even while held.
        if let Input::Inbox(_) = &input {
            return Reply::Once(input.answer(&self.serving.nexus));
        }
        let permit = match self
            .serving
            .nexus
            .store
            .admit_intake(meta::IntakeCallKind::PublicRequest)
        {
            Ok(Some(permit)) => permit,
            Ok(None) => {
                return Reply::Once(Output::Unobserved(Unobserved::Rejection(
                    Rejection::Unadmitted,
                )));
            }
            Err(diagnostic) => {
                return Reply::Once(Output::CommunicateRefused(Refusal::Unrecorded(diagnostic)));
            }
        };
        let read_only = matches!(
            input,
            Input::VerifyReply(_)
                | Input::VerifyInboxReply(_)
                | Input::VerifySend(_)
                | Input::VerifyThreadPost(_)
        );
        let output = input.answer(&self.serving.nexus);
        if (read_only || output.accounts_for_posting())
            && let Err(diagnostic) = permit.settled()
        {
            eprintln!(
                "Communication could not keep a public settlement: {}",
                diagnostic.0
            );
        }
        Reply::Once(output)
    }

    fn carried(&self, _grant: &(), _closing: &Arc<SubscriptionClosing>) -> bool {
        true
    }

    fn answered(output: Output) -> Output {
        output
    }

    fn subscribed(frame: Frame<Infallible, Infallible>) -> Output {
        match frame {
            Frame::Opened(never) | Frame::Lagged(never) => match never {},
            Frame::Changed(never) => match never {},
        }
    }
}

/// Output observed before any posting, or after the complete call succeeded.
/// A transport miss or a refusal returned after a partial thread says nothing
/// about the effects of the missing part.
trait AccountsForPosting {
    fn accounts_for_posting(&self) -> bool;
}

impl AccountsForPosting for Output {
    fn accounts_for_posting(&self) -> bool {
        matches!(
            self,
            Self::Communicated(_)
                | Self::CommunicatedInThread(_)
                | Self::CommunicatedFile(_)
                | Self::CommunicatedReferenced(_)
                | Self::Replied(_)
                | Self::InboxReplyPosted(_)
                | Self::CommunicatedFileReferenced(_)
                | Self::ThreadStarted(_)
                | Self::ThreadPosted(_)
                | Self::CommunicateRefused(
                    Refusal::Unconfigured
                        | Refusal::Unchosen(_)
                        | Refusal::UnknownMessageReference(_)
                        | Refusal::EmptyThreadDescription
                        | Refusal::UnknownThread
                        | Refusal::SendNotRead
                )
        )
    }
}
