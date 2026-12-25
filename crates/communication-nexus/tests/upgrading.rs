//! A Matrix written as 0.3 kept it, with the configuration before the
//! renderer, and one written as 0.4 kept it, before the Matrix client and
//! the output limit, opened by this Nexus: every value kept and each one it
//! did not have unset, so the Nexus is not ready until they are set.

mod fake;

use communication_nexus::emission::{Batch, RoomId};
use communication_nexus::{
    Chat, ConfigurationBeforeMatrixClient, ConfigurationBeforeRenderer,
    ConfigurationWithOutputLimit, Familial as _, Nexus, Opening as _, PreviousOutputLimit,
    Readying as _, Remembering as _, Root, Store, StoredConfigurationBeforeMatrixClient,
    StoredConfigurationBeforeRenderer, StoredConfigurationWithOutputLimit,
};
use fake::{Fake, LIVING, Scratch, faculty, ingress_routing, matrix_client, renderer};
use matrix_engine::{Engine, EngineOpen, SchemaVersion};
use meta_signal_communication_nexus::{
    Answering as _, CallTimeout, Choosing, Credential, Device, Entry, FlowProgram, Listening,
    Living, Pause, SecretReader, Set, Unthreaded,
};
use signal_communication_nexus::{EventId, Subject};

fn before() -> ConfigurationBeforeRenderer {
    ConfigurationBeforeRenderer {
        text_budget_option: None,
        credential_option: Some(Credential::Password(Entry("matrix.org/machine".into()))),
        secret_reader_option: Some(SecretReader("/run/current-system/sw/bin/gopass".into())),
        living_option: Some(Living(LIVING.into())),
        device_option: Some(Device("CommunicationNexus".into())),
        flow_program_option: Some(FlowProgram("/home/li/.local/bin/flow".into())),
        listening_option: Some(Listening(30)),
        call_timeout_option: Some(CallTimeout(30)),
        pause_option: Some(Pause(10)),
        choosing_option: Some(Choosing::Listed(vec![faculty("Communication")])),
        unthreaded_option: Some(Unthreaded(Some(faculty("Belief")))),
    }
}

fn root() -> Root {
    Root {
        event_id: EventId("$old".into()),
        faculty: faculty("Communication"),
        subject: Subject("The reset rule".into()),
    }
}

fn chat() -> Chat {
    Chat {
        room_id: RoomId("!chat:example.org".into()),
        batch_option: Some(Batch("b7".into())),
    }
}

/// A Matrix as 0.3 left it: its three families, the configuration under
/// the before-renderer descriptor, then closed.
fn written_by_0_3(path: &std::path::Path) {
    let mut engine = Engine::open(
        EngineOpen::new(path, SchemaVersion::new(1))
            .with_family(&Root::descriptor())
            .with_family(&Chat::descriptor())
            .with_family(&StoredConfigurationBeforeRenderer::descriptor()),
    )
    .expect("a Matrix opens");
    let roots = engine
        .register_table(Root::descriptor())
        .expect("roots register");
    let chats = engine
        .register_table(Chat::descriptor())
        .expect("chat registers");
    let configurations = engine
        .register_table(StoredConfigurationBeforeRenderer::descriptor())
        .expect("the configuration registers");
    let commit = engine
        .begin_atomic_commit()
        .assert(roots, root())
        .assert(chats, chat())
        .assert(
            configurations,
            StoredConfigurationBeforeRenderer {
                configuration: before(),
            },
        );
    engine.commit_atomic(commit).expect("0.3's records commit");
    drop(engine);
}

#[test]
fn a_configuration_kept_before_the_renderer_is_upgraded_with_every_value_kept() {
    let scratch = Scratch::new();
    let path = scratch.0.join("communication.matrix");
    written_by_0_3(&path);

    let store = Store::open(&path).expect("the Matrix is upgraded on open");
    let configuration = store.configuration().expect("readable");
    let before = before();
    assert_eq!(configuration.text_budget_option, before.text_budget_option);
    assert_eq!(configuration.credential_option, before.credential_option);
    assert_eq!(
        configuration.secret_reader_option,
        before.secret_reader_option
    );
    assert_eq!(configuration.living_option, before.living_option);
    assert_eq!(configuration.device_option, before.device_option);
    assert_eq!(
        configuration.flow_program_option,
        before.flow_program_option
    );
    assert_eq!(configuration.listening_option, before.listening_option);
    assert_eq!(
        configuration.call_timeout_option,
        before.call_timeout_option
    );
    assert_eq!(configuration.pause_option, before.pause_option);
    assert_eq!(configuration.choosing_option, before.choosing_option);
    assert_eq!(configuration.unthreaded_option, before.unthreaded_option);
    assert_eq!(configuration.renderer_option, None);
    assert_eq!(configuration.matrix_client_option, None);

    assert!(configuration.ready().is_none());

    assert_eq!(store.chat().expect("readable"), Some(chat()));
    assert_eq!(
        store.root(&EventId("$old".into())).expect("readable"),
        Some(root())
    );
}

#[test]
fn the_upgraded_nexus_is_ready_once_a_renderer_is_set_and_the_upgrade_is_kept() {
    let scratch = Scratch::new();
    let path = scratch.0.join("communication.matrix");
    written_by_0_3(&path);

    let nexus = Nexus::new(
        Store::open(&path).expect("upgraded"),
        Fake::default(),
        ingress_routing(),
    );
    assert!(nexus.store.configuration().unwrap().ready().is_none());
    for set in [
        Set::Renderer(renderer()),
        Set::MatrixClient(matrix_client()),
    ] {
        nexus.configure(&set).expect("a value kept");
    }
    let configuration = nexus.store.configuration().expect("readable");
    let ready = configuration
        .ready()
        .expect("ready with a renderer and a Matrix client");
    assert_eq!(ready.renderer, renderer());
    assert_eq!(
        ready.choosing,
        Choosing::Listed(vec![faculty("Communication")])
    );
    assert_eq!(ready.unthreaded, Unthreaded(Some(faculty("Belief"))));
    drop(nexus);

    // Opened again, the upgraded Matrix is current and keeps the renderer.
    let reopened = Store::open(&path).expect("opens as current");
    let configuration = reopened.configuration().expect("readable");
    assert_eq!(configuration.renderer_option, Some(renderer()));
    assert!(configuration.ready().is_some());
}

/// The configuration as 0.4 kept it: every value but the Matrix client and
/// the output limit, the renderer among them.
fn before_the_matrix_client() -> ConfigurationBeforeMatrixClient {
    let before = before();
    ConfigurationBeforeMatrixClient {
        text_budget_option: before.text_budget_option,
        credential_option: before.credential_option,
        secret_reader_option: before.secret_reader_option,
        living_option: before.living_option,
        device_option: before.device_option,
        flow_program_option: before.flow_program_option,
        listening_option: before.listening_option,
        call_timeout_option: before.call_timeout_option,
        pause_option: before.pause_option,
        choosing_option: before.choosing_option,
        unthreaded_option: before.unthreaded_option,
        renderer_option: Some(renderer()),
    }
}

/// A Matrix as 0.4 left it: its three families, the configuration under
/// the before-Matrix-client descriptor, then closed.
fn written_by_0_4(path: &std::path::Path) {
    let mut engine = Engine::open(
        EngineOpen::new(path, SchemaVersion::new(1))
            .with_family(&Root::descriptor())
            .with_family(&Chat::descriptor())
            .with_family(&StoredConfigurationBeforeMatrixClient::descriptor()),
    )
    .expect("a Matrix opens");
    let configurations = engine
        .register_table(StoredConfigurationBeforeMatrixClient::descriptor())
        .expect("the configuration registers");
    let commit = engine.begin_atomic_commit().assert(
        configurations,
        StoredConfigurationBeforeMatrixClient {
            configuration: before_the_matrix_client(),
        },
    );
    engine.commit_atomic(commit).expect("0.4's record commits");
    drop(engine);
}

#[test]
fn a_configuration_kept_by_0_4_keeps_its_renderer_and_is_ready_once_the_matrix_client_is_set() {
    let scratch = Scratch::new();
    let path = scratch.0.join("communication.matrix");
    written_by_0_4(&path);

    let nexus = Nexus::new(
        Store::open(&path).expect("upgraded"),
        Fake::default(),
        ingress_routing(),
    );
    let configuration = nexus.store.configuration().expect("readable");
    assert_eq!(configuration.renderer_option, Some(renderer()));
    assert_eq!(configuration.living_option, before().living_option);
    assert_eq!(configuration.matrix_client_option, None);

    assert!(configuration.ready().is_none());
    nexus
        .configure(&Set::MatrixClient(matrix_client()))
        .expect("a value kept");
    let ready = nexus
        .store
        .configuration()
        .expect("readable")
        .ready()
        .expect("ready");
    assert_eq!(ready.matrix_client, matrix_client());
}

#[test]
fn v3_drops_only_the_configured_output_limit_and_reopens_as_v4() {
    let scratch = Scratch::new();
    let path = scratch.0.join("communication.matrix");
    let before = before_the_matrix_client();
    let previous = ConfigurationWithOutputLimit {
        text_budget_option: before.text_budget_option,
        credential_option: before.credential_option,
        secret_reader_option: before.secret_reader_option,
        living_option: before.living_option,
        device_option: before.device_option,
        flow_program_option: before.flow_program_option,
        listening_option: before.listening_option,
        call_timeout_option: before.call_timeout_option,
        pause_option: before.pause_option,
        choosing_option: before.choosing_option,
        unthreaded_option: before.unthreaded_option,
        renderer_option: before.renderer_option,
        matrix_client_option: Some(matrix_client()),
        output_limit_option: Some(PreviousOutputLimit(8_388_608)),
    };
    let expected = meta_signal_communication_nexus::Configuration {
        text_budget_option: previous.text_budget_option.clone(),
        credential_option: previous.credential_option.clone(),
        secret_reader_option: previous.secret_reader_option.clone(),
        living_option: previous.living_option.clone(),
        device_option: previous.device_option.clone(),
        flow_program_option: previous.flow_program_option.clone(),
        listening_option: previous.listening_option,
        call_timeout_option: previous.call_timeout_option,
        pause_option: previous.pause_option,
        choosing_option: previous.choosing_option.clone(),
        unthreaded_option: previous.unthreaded_option.clone(),
        renderer_option: previous.renderer_option.clone(),
        matrix_client_option: previous.matrix_client_option.clone(),
    };
    {
        let mut engine = Engine::open(
            EngineOpen::new(&path, SchemaVersion::new(1))
                .with_family(&StoredConfigurationWithOutputLimit::descriptor()),
        )
        .expect("open the v3 store");
        let table = engine
            .register_table(StoredConfigurationWithOutputLimit::descriptor())
            .expect("register the predecessor configuration");
        let commit = engine.begin_atomic_commit().assert(
            table,
            StoredConfigurationWithOutputLimit {
                configuration: previous,
            },
        );
        engine.commit_atomic(commit).expect("commit the v3 setting");
    }
    for _ in 0..2 {
        let store = Store::open(&path).expect("open the store");
        let actual = store
            .configuration()
            .expect("read the upgraded configuration");
        assert_eq!(actual, expected);
        assert!(actual.ready().is_some());
    }
}
