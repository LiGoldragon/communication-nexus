//! A chart's picture read from the renderer's PNG, and a chart the renderer
//! does not draw: each refusal is the renderer's own word.

#![cfg(feature = "emitting")]

use communication_emission::{
    AccessToken, Chart, Draw_Data, Drawing_Data, Homeserver, Png, PngRefusal, Session,
};
use meta_signal_communication_nexus::{Argument, Device, MatrixClient, Program, Renderer};
use signal_communication_nexus::UserId;
use signal_communication_nexus::{Diagnostic, Failure};
use translator_contract::{Emittable as _, Milliseconds, Timeout};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

/// The signature and a header chunk naming `width` and `height`.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = SIGNATURE.to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes
}

#[test]
fn a_png_is_read_for_its_width_and_height() {
    let bytes = png(1230, 300);
    let picture = Png::try_from(bytes.clone()).expect("a PNG");
    assert_eq!((picture.width(), picture.height()), (1230, 300));
    assert_eq!(picture.bytes(), bytes.as_slice());
}

#[test]
fn bytes_without_the_signature_are_no_png() {
    assert_eq!(
        Png::try_from(b"not a picture".to_vec()),
        Err(PngRefusal::Unsigned)
    );
}

#[test]
fn a_signature_without_its_header_is_no_png() {
    let mut bytes = SIGNATURE.to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IDAT");
    bytes.extend_from_slice(&[0; 8]);
    assert_eq!(Png::try_from(bytes), Err(PngRefusal::Headless));
    assert_eq!(Png::try_from(SIGNATURE.to_vec()), Err(PngRefusal::Headless));
}

/// A Draw whose renderer is the shell running `script`, the chart on its
/// standard input.
fn draw(script: &str, chart: &str, seconds: i64) -> Draw_Data {
    Draw_Data {
        matrix_client: MatrixClient(Program(
            "/run/current-system/sw/bin/communication-matrix".into(),
        )),
        session: Session {
            homeserver: Homeserver("https://matrix.invalid".into()),
            user_id: UserId("@machine:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("CommunicationNexus".into()),
        },
        renderer: Renderer {
            program: Program("/bin/sh".into()),
            argument_vector: vec![Argument("-c".into()), Argument(script.into())],
        },
        chart: Chart(chart.into()),
        timeout: Timeout(Milliseconds(seconds * 1000)),
    }
}

fn unrendered(drawing: Drawing_Data) -> String {
    match drawing {
        Drawing_Data::Failure(Failure::Unrendered(Diagnostic(diagnostic))) => diagnostic,
        other => panic!("not unrendered: {other:?}"),
    }
}

fn the_chart_is_the_renderers_standard_input() {
    let diagnostic = unrendered(
        draw("cat >&2; exit 1", "flowchart TB\n  a --> b\n", 30)
            .emit()
            .expect("the emission is observed"),
    );
    assert!(diagnostic.ends_with(": a --> b"), "{diagnostic}");
}

fn a_chart_the_renderer_refuses_is_undrawn_with_its_last_word() {
    let diagnostic = unrendered(
        draw(
            "cat >/dev/null; echo 'Parse error on line 2' >&2; exit 1",
            "flowchart TB\n  a -->\n",
            30,
        )
        .emit()
        .expect("the emission is observed"),
    );
    assert!(
        diagnostic.ends_with(": Parse error on line 2"),
        "{diagnostic}"
    );
}

fn a_renderer_that_answers_no_png_leaves_the_chart_undrawn() {
    let diagnostic = unrendered(
        draw(
            "cat >/dev/null; echo not a picture > \"$0\"",
            "flowchart TB\n",
            30,
        )
        .emit()
        .expect("the emission is observed"),
    );
    assert!(diagnostic.contains("not a PNG"), "{diagnostic}");
}

fn a_renderer_past_the_call_timeout_is_killed_and_the_chart_undrawn() {
    let diagnostic = unrendered(
        draw("cat > \"$0\"; exec sleep 30", "flowchart TB\n", 1)
            .emit()
            .expect("the emission is observed"),
    );
    assert!(
        diagnostic.contains("the renderer did not finish within 1000 milliseconds"),
        "{diagnostic}"
    );
}

#[test]
fn renderer_calls_release_their_private_workspace() {
    let runtime = tempfile::tempdir().expect("private test runtime");
    let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", "render_in_private_runtime", "--ignored"])
        .env("XDG_RUNTIME_DIR", runtime.path())
        .output()
        .expect("launch the drawing scenarios with their own runtime directory");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(runtime.path().read_dir().unwrap().next().is_none());
}

#[test]
#[ignore = "launched by renderer_calls_release_their_private_workspace"]
fn render_in_private_runtime() {
    let runtime = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
    for exercise in [
        the_chart_is_the_renderers_standard_input,
        a_chart_the_renderer_refuses_is_undrawn_with_its_last_word,
        a_renderer_that_answers_no_png_leaves_the_chart_undrawn,
        a_renderer_past_the_call_timeout_is_killed_and_the_chart_undrawn,
    ] {
        exercise();
        assert!(runtime.read_dir().unwrap().next().is_none());
    }
}
