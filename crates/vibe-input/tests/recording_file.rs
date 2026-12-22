//! Recordings of input written to files and read again (REQ-INPUT-014).

use std::path::PathBuf;

use vibe_core::{App, TouchPhase, WindowReport};
use vibe_input::{
    InputPlugin, InputRecorder, InputRecording, KeyCode, MouseButton, RecordingError,
};

/// A file of its own in the folder for the temporary files of the tests.
fn temporary(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("vibe-input-recording-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    folder.join(name)
}

/// A recording of four frames with every kind of report, made by the recorder.
fn recording() -> InputRecording {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.world_mut().resource_mut::<InputRecorder>().start();
    let frames: [&[WindowReport]; 4] = [
        &[
            WindowReport::Key {
                key: KeyCode::W,
                pressed: true,
            },
            WindowReport::RawMotion { x: 0.1, y: -3.0 },
        ],
        &[],
        &[
            WindowReport::PointerEntered,
            WindowReport::PointerMoved { x: 640.5, y: 360.0 },
            WindowReport::MouseButton {
                button: MouseButton::Other(4),
                pressed: true,
            },
            WindowReport::Scrolled {
                x: 0.0,
                y: 1.0,
                unit: vibe_core::ScrollUnit::Lines,
                phase: vibe_core::TouchPhase::Moved,
            },
            WindowReport::Touch {
                id: 2,
                x: 1.0,
                y: 2.0,
                phase: TouchPhase::Moved,
            },
            WindowReport::Focused(false),
            WindowReport::PointerLeft,
        ],
        &[],
    ];
    for reports in frames {
        for &report in reports {
            app.world_mut().send_event(report);
        }
        app.update();
    }
    app.world_mut().resource_mut::<InputRecorder>().stop()
}

const TEXT: &str = r#"{
  "step_nanos": 16666666,
  "frame_count": 4,
  "frames": [
    {"frame":0,"input":[{"key":{"key":"W","pressed":true}},{"raw_motion":{"x":0.1,"y":-3.0}}]},
    {"frame":2,"input":["pointer_entered",{"pointer_moved":{"x":640.5,"y":360.0}},{"mouse_button":{"button":{"Other":4},"pressed":true}},{"scrolled":{"x":0.0,"y":1.0,"unit":"Lines","phase":"Moved"}},{"touch":{"id":2,"x":1.0,"y":2.0,"phase":"Moved"}},{"focused":false},"pointer_left"]}
  ]
}
"#;

#[test]
fn req_input_014_the_file_names_each_report_and_puts_a_frame_on_a_line() {
    assert_eq!(recording().to_json(), TEXT);
}

#[test]
#[cfg_attr(miri, ignore = "writes and reads a file, which Miri does not allow")]
fn req_input_014_a_recording_written_and_read_again_is_the_same() {
    let recording = recording();
    let path = temporary("same.json");
    recording.write_file(&path).expect("the file is written");

    let read = InputRecording::read_file(&path).expect("the file is read");

    assert_eq!(read, recording);
    assert_eq!(read.to_json(), recording.to_json());
    let empty = InputRecording::from_json(
        &InputRecording::from_json(r#"{"step_nanos": 1000, "frame_count": 0, "frames": []}"#)
            .expect("a recording of no frames")
            .to_json(),
    )
    .expect("read again");
    assert_eq!(empty.frame_count(), 0);
}

/// Four planned game steps, with a load before the second and last step.
fn recording_with_loads(failed_step: Option<u64>) -> InputRecording {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .start_with_loads();
    for (step, destination) in [(0, None), (1, Some("town")), (2, None), (3, Some("tower"))] {
        if let Some(destination) = destination {
            let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
            let visit = recorder.loads().request(destination);
            if failed_step == Some(step) {
                recorder.loads().fail(&visit, "loading failed");
                assert!(!recorder.is_recording());
            } else {
                recorder.loads().ready(&visit);
            }
        }
        app.update();
    }
    app.world_mut().resource_mut::<InputRecorder>().stop()
}

fn assert_failed_load_refuses_write(step: u64, destination: &str) {
    let valid = recording_with_loads(None);
    let incomplete = recording_with_loads(Some(step));
    assert_eq!(incomplete.frame_count(), step);
    assert!(InputRecording::from_json(&incomplete.to_json()).is_err());

    let path = temporary(&format!("failed-{destination}.json"));
    let check_error = |error| {
        assert!(
            matches!(error, RecordingError::Invalid(ref reason)
            if reason.contains(destination)),
            "{error:?}"
        );
    };
    check_error(
        incomplete
            .write_file(&path)
            .expect_err("incomplete recording"),
    );
    assert!(!path.exists());

    valid
        .write_file(&path)
        .expect("complete recording is written");
    let before = std::fs::read(&path).expect("original bytes");
    check_error(
        incomplete
            .write_file(&path)
            .expect_err("incomplete recording"),
    );
    assert_eq!(std::fs::read(&path).expect("preserved bytes"), before);
    assert_eq!(
        InputRecording::read_file(&path).expect("still readable"),
        valid
    );
    std::fs::remove_file(path).expect("remove test file");
}

#[test]
#[cfg_attr(miri, ignore = "writes and reads a file, which Miri does not allow")]
fn req_input_020_a_failed_last_load_refuses_to_write() {
    assert_failed_load_refuses_write(3, "tower");
}

#[test]
#[cfg_attr(miri, ignore = "writes and reads a file, which Miri does not allow")]
fn req_input_020_a_failed_middle_load_refuses_to_write() {
    assert_failed_load_refuses_write(1, "town");
}

#[test]
#[cfg_attr(miri, ignore = "writes and reads a file, which Miri does not allow")]
fn req_input_014_a_missing_file_is_missing() {
    let read = InputRecording::read_file(temporary("there-is-none.json"));
    assert!(matches!(read, Err(RecordingError::Missing)), "{read:?}");

    let folder = temporary("a-folder");
    std::fs::create_dir_all(&folder).expect("a folder");
    let read = InputRecording::read_file(&folder);
    assert!(matches!(read, Err(RecordingError::Io(_))), "{read:?}");
}

/// Ten texts that are not recordings, each with a part of the reason it is refused.
fn not_recordings() -> Vec<(String, &'static str)> {
    let whole = |text: &str| text.to_string();
    let frame =
        |text: &str| format!(r#"{{"step_nanos": 10, "frame_count": 5, "frames": [{text}]}}"#);
    vec![
        (whole(""), "EOF"),
        (
            whole("{\"step_nanos\": 10,\n \"frame_count\": 5,\n \"frames\": [}"),
            "line 3",
        ),
        (
            whole(r#"{"step_nanos": 10, "frame_count": 5}"#),
            "missing field `frames`",
        ),
        (
            whole(r#"{"step_nanos": 10, "frame_count": 5, "frames": [], "seed": 1}"#),
            "unknown field `seed`",
        ),
        (
            whole(r#"{"step_nanos": 0, "frame_count": 5, "frames": []}"#),
            "the step is zero",
        ),
        (
            frame(r#"{"frame":0,"input":[{"jump":true}]}"#),
            "unknown variant `jump`",
        ),
        (
            frame(r#"{"frame":0,"input":[{"key":{"key":"Kettle","pressed":true}}]}"#),
            "unknown variant `Kettle`",
        ),
        (
            frame(r#"{"frame":0,"input":[{"key":{"key":"W"}}]}"#),
            "missing field `pressed`",
        ),
        (
            frame(r#"{"frame":3,"input":[]},{"frame":3,"input":[]}"#),
            "frame 3 comes after",
        ),
        (
            frame(r#"{"frame":5,"input":[]}"#),
            "not below the number of frames",
        ),
    ]
}

#[test]
fn req_input_014_a_text_that_is_not_a_recording_is_refused() {
    let cases = not_recordings();
    for (text, reason) in &cases {
        let read = InputRecording::from_json(text);
        let Err(RecordingError::Invalid(message)) = &read else {
            panic!("{text:?} gave {read:?}");
        };
        assert!(message.contains(reason), "{text:?}: {message}");
    }
    let message = InputRecording::from_json(&cases[1].0)
        .expect_err("broken")
        .to_string();
    assert!(message.contains("column"), "{message}");
}
