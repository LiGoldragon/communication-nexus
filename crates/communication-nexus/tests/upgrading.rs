//! A Matrix written as 0.3 kept it, with the configuration before the
//! renderer, opened by this Nexus: every value kept and the renderer unset,
//! so the Nexus is not ready until a Renderer is set.

mod fake;

use communication_nexus::emission::{Batch, RoomId};
use communication_nexus::{
    Chat, ConfigurationBeforeRenderer, Familial as _, Nexus, Opening as _, Readying as _,
    Remembering as _, Root, Store, StoredConfigurationBeforeRenderer,
};
use fake::{Fake, LIVING, Scratch, faculty, renderer};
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

    let nexus = Nexus::new(Store::open(&path).expect("upgraded"), Fake::default());
    assert!(nexus.store.configuration().unwrap().ready().is_none());
    nexus
        .configure(&Set::Renderer(renderer()))
        .expect("a value kept");
    let configuration = nexus.store.configuration().expect("readable");
    let ready = configuration.ready().expect("ready with a renderer");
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
