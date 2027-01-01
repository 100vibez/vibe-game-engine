//! Recordings of input written to files and read again (REQ-INPUT-014).

mod common;

use vibe_core::{App, TouchPhase, WindowReport};
use vibe_input::{
    InputPlugin, InputRecorder, InputRecording, KeyCode, MouseButton, RecordingError,
};

use common::TestFolder;

/// A folder of its own for a test, which goes when the test ends.
fn temporary(test: &str) -> TestFolder {
    TestFolder::new(&format!("recording-{test}"))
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
    let folder = temporary("same");
    let path = folder.join("same.json");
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

    let folder = temporary(&format!("failed-{destination}"));
    let path = folder.join("recording.json");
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
    let folder = temporary("missing");
    let read = InputRecording::read_file(folder.join("there-is-none.json"));
    assert!(matches!(read, Err(RecordingError::Missing)), "{read:?}");

    let inner = folder.join("a-folder");
    std::fs::create_dir_all(&inner).expect("a folder");
    let read = InputRecording::read_file(&inner);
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

/// A recording with every kind of report, in the format with waits and in the one without.
fn with_every_report() -> [String; 2] {
    let change = |change: &str| format!(r#"{{"gamepad":{{"pad":9,"change":{change}}}}}"#);
    let reports = [
        r#"{"key":{"key":"W","pressed":true}}"#.to_string(),
        r#"{"mouse_button":{"button":"Left","pressed":true}}"#.to_string(),
        r#"{"mouse_button":{"button":{"Other":7},"pressed":true}}"#.to_string(),
        r#"{"pointer_moved":{"x":1.0,"y":2.0}}"#.to_string(),
        r#""pointer_entered""#.to_string(),
        r#""pointer_left""#.to_string(),
        r#"{"raw_motion":{"x":1.0,"y":2.0}}"#.to_string(),
        r#"{"scrolled":{"x":0.0,"y":1.0,"unit":"Lines","phase":"Moved"}}"#.to_string(),
        r#"{"touch":{"id":1,"x":1.0,"y":2.0,"phase":"Started"}}"#.to_string(),
        r#"{"focused":true}"#.to_string(),
        change(r#""Connected""#),
        change(r#"{"Button":{"button":"South","pressed":true}}"#),
        change(r#"{"Axis":{"axis":"LeftStickX","value":0.5}}"#),
        change(r#"{"Stands":{"axis":"LeftStickX","value":0.5}}"#),
        change(r#""LetGo""#),
        change(r#""Removed""#),
    ]
    .join(",");
    ["", r#""version":2,"waits":[{"step":1,"destination":"town","occurrence":0}],"#].map(|version| {
        format!(
            r#"{{{version}"step_nanos":10,"frame_count":5,"frames":[{{"frame":3,"input":[{reports}]}}]}}"#
        )
    })
}

/// A field that no reader knows would be gone when the recording is written again. The types of
/// a report lie in each other, and each of them has to refuse it by itself.
#[test]
fn req_input_014_an_unknown_field_is_refused_wherever_it_stands() {
    for text in with_every_report() {
        InputRecording::from_json(&text).expect("a recording without the field");
        for (at, _) in text.match_indices('{') {
            let (before, after) = text.split_at(at + 1);
            let with = format!(r#"{before}"other":7,{after}"#);
            let Err(RecordingError::Invalid(reason)) = InputRecording::from_json(&with) else {
                panic!("the field is taken: {with}");
            };
            assert!(reason.contains("`other`"), "{with}: {reason}");
        }
    }
}
