use communication_emission::IngressRouting;
use communication_nexus_daemon::{
    Daemon, DaemonStarting, IngressReading, InitialIntakeReading, StandardInputReading,
};
use nexus_exchange::ValidAdmission;
use nexus_serving::NexusBootstrap;
use shared_translator::placement::{Preparable, validate_place_name};

/// The shared Nexus bootstrap is checked before anything is made: its
/// admission, then its place's name; only then is the place prepared and the
/// sockets bound. Its instance identifier names a run, which this Nexus
/// labels nothing with.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bootstrap = NexusBootstrap::read_standard_input()?;
    let admission = ValidAdmission::try_from(&bootstrap.admission)
        .map_err(|message| format!("invalid Nexus bootstrap admission: {message}"))?;
    validate_place_name(&bootstrap.place.place_name.0)?;
    let ingress_routing = IngressRouting::read_ingress_routes()?;
    let initial_intake = meta_signal_communication_nexus::IntakeMode::read_initial_intake()?;
    bootstrap
        .place
        .prepare_for_start()
        .map_err(|error| format!("place preparation failed: {error}"))?;
    let daemon = Daemon::bind(
        &bootstrap.place,
        admission,
        bootstrap.peer_identity,
        ingress_routing,
        initial_intake,
    )?;
    // Both sockets' connections run on this runtime; the accepting and the
    // hearing stay on threads of their own.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    daemon.serve(runtime.handle().clone())
}
