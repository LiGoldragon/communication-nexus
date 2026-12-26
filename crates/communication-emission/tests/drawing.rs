//! A chart's picture read from the renderer's PNG, and a chart the renderer
//! does not draw: each refusal is the renderer's own word.

#![cfg(feature = "emitting")]

mod place;

use communication_emission::{
    AccessToken, Chart, Draw_Data, Drawing_Data, Homeserver, Png, PngRefusal, Programs, Renderer,
    Session,
};
use meta_signal_communication_nexus::Device;
use place::{Place, none, shell};
use signal_communication_nexus::{CallFailure, DrawingFailure, UserId};
use translator_contract::Emittable as _;
use translator_contract::{ExitCode, Program, Stopped, Timeout, Unstarted};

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

/// How the drawing of `chart` failed with `renderer` as the renderer, and
/// that nothing of it is left in the place.
fn failed(renderer: Option<Program>, chart: &str, seconds: i64) -> DrawingFailure {
    let _place = Place::tuned(&Programs {
        renderer: Renderer(renderer),
        ..none()
    });
    let draw = Draw_Data {
        session: Session {
            homeserver: Homeserver("https://matrix.invalid".into()),
            user_id: UserId("@machine:example.org".into()),
            access_token: AccessToken("unused".into()),
            device: Device("CommunicationNexus".into()),
        },
        chart: Chart(chart.into()),
        timeout: Timeout(seconds * 1000),
    };
    let drawing = draw.emit().expect("the emission is observed");
    let left = std::fs::read_dir(".").unwrap().count();
    assert_eq!(left, 1, "the programs alone");
    match drawing {
        Drawing_Data::Failure(failure) => failure,
        Drawing_Data::Picture(picture) => panic!("drawn: {picture:?}"),
    }
}

#[test]
fn a_renderer_nothing_was_tuned_to_draws_nothing() {
    assert_eq!(
        failed(None, "flowchart TB\n", 30),
        DrawingFailure::CallFailure(CallFailure::Untuned)
    );
}

#[test]
fn a_renderer_that_is_not_there_is_named_so() {
    let missing = Program {
        path: translator_contract::Path("/nowhere/renderer".into()),
        word_vector: vec![],
    };
    assert_eq!(
        failed(Some(missing), "flowchart TB\n", 30),
        DrawingFailure::CallFailure(CallFailure::Unstarted(Unstarted::NotFound))
    );
}

#[test]
fn a_chart_is_the_renderers_input_and_its_refusal_is_told_whole() {
    let failure = failed(
        shell("cat >&2; echo 'Parse error on line 2' >&2; exit 3"),
        "flowchart TB\n  a -->\n",
        30,
    );
    let DrawingFailure::CallFailure(CallFailure::FailedTool(failed)) = failure else {
        panic!("not the renderer's own: {failure:?}");
    };
    assert_eq!(failed.exit_code, ExitCode(3));
    assert_eq!(
        failed.standard_error.0,
        "flowchart TB\n  a -->\nParse error on line 2\n"
    );
}

#[test]
fn a_renderer_that_writes_no_png_leaves_the_chart_undrawn() {
    for script in [
        "cat >/dev/null",
        "cat >/dev/null; echo not a picture > \"$0\"",
    ] {
        assert!(matches!(
            failed(shell(script), "flowchart TB\n", 30),
            DrawingFailure::Pictureless(_)
        ));
    }
}

#[test]
fn a_renderer_past_the_call_timeout_is_killed() {
    assert_eq!(
        failed(shell("cat > \"$0\"; exec sleep 30"), "flowchart TB\n", 1),
        DrawingFailure::CallFailure(CallFailure::Stopped(Stopped::TimedOut))
    );
}
