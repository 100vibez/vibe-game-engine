//! A game reads the bindings of the player from a file, over its own, and keeps its own when
//! the file is missing or bad, with the reason in the log (REQ-INPUT-012).
//!
//! Every test writes or reads a file, which Miri does not allow, so they are not built under
//! Miri.

#![cfg(not(miri))]

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use vibe_input::{ActionBindings, BindingsError, InputActions, KeyCode, MouseButton};

/// Keeps every line of the log of this test program.
struct Lines(Mutex<Vec<(log::Level, String)>>);

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let line = (record.level(), record.args().to_string());
        self.0.lock().expect("the log").push(line);
    }

    fn flush(&self) {}
}

fn log_lines() -> &'static Lines {
    static LINES: OnceLock<&'static Lines> = OnceLock::new();
    LINES.get_or_init(|| {
        let lines: &'static Lines = Box::leak(Box::new(Lines(Mutex::new(Vec::new()))));
        log::set_logger(lines).expect("the only logger of this program");
        log::set_max_level(log::LevelFilter::Trace);
        lines
    })
}

/// The lines of the log that name a path, with their level.
fn logged_about(path: &std::path::Path) -> Vec<(log::Level, String)> {
    let shown = path.display().to_string();
    let lines = log_lines().0.lock().expect("the log");
    lines
        .iter()
        .filter(|(_, line)| line.contains(&shown))
        .cloned()
        .collect()
}

/// A folder of its own for each test, empty. The log is kept from here on.
fn folder(test: &str) -> PathBuf {
    log_lines();
    let folder = std::env::temp_dir().join(format!("vibe-input-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    folder
}

/// The bindings that a first-person game sets in its code.
fn game_defaults() -> InputActions {
    let mut actions = InputActions::new();
    actions.add_action(
        "Move",
        ActionBindings::new().with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D),
    );
    actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.002));
    actions.add_action("Jump", ActionBindings::new().with_key(KeyCode::Space));
    actions.add_action(
        "Use",
        ActionBindings::new()
            .with_key(KeyCode::E)
            .with_mouse_button(MouseButton::Left),
    );
    actions
}

#[test]
fn req_input_012_a_missing_file_keeps_the_bindings_of_the_game_and_says_so() {
    let path = folder("missing").join("controls.json");
    let mut actions = game_defaults();

    let result = actions.apply_file(&path);

    assert!(matches!(result, Err(BindingsError::Missing)), "{result:?}");
    assert_eq!(actions, game_defaults());
    let logged = logged_about(&path);
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(logged[0].0, log::Level::Info);
}

#[test]
fn req_input_012_a_bad_file_keeps_the_bindings_of_the_game_and_warns_why() {
    let folder = folder("bad");
    let texts = [
        ("empty.json", ""),
        ("broken.json", r#"{"actions": {"Jump": [{"key": "Space"}"#),
        (
            "unknown_key.json",
            r#"{"actions": {"Jump": [{"key": "Spacebar"}]}}"#,
        ),
    ];
    for (name, text) in texts {
        let path = folder.join(name);
        std::fs::write(&path, text).expect("a bad file");
        let mut actions = game_defaults();

        let result = actions.apply_file(&path);

        assert!(matches!(result, Err(BindingsError::Invalid(_))), "{name}");
        assert_eq!(actions, game_defaults(), "{name}");
        let logged = logged_about(&path);
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert_eq!(logged[0].0, log::Level::Warn);
        assert!(logged[0].1.contains("not a file of bindings"), "{logged:?}");
    }
    // The reason names the line and the column.
    let error = InputActions::from_json(texts[2].1).expect_err("an unknown key");
    assert!(error.to_string().contains("Spacebar"), "{error}");
    assert!(error.to_string().contains("column"), "{error}");
}

#[test]
fn req_input_012_a_file_replaces_the_actions_it_names_and_keeps_the_others() {
    let path = folder("partial").join("controls.json");
    let player = r#"{
  "actions": {
    "Move": [{ "vector": { "up": "ArrowUp", "down": "ArrowDown", "left": "ArrowLeft", "right": "ArrowRight" } }],
    "Look": [{ "mouse_motion": { "sensitivity": 0.004, "invert_y": true } }],
    "Crouch": [{ "key": "ControlLeft" }]
  }
}"#;
    std::fs::write(&path, player).expect("a file of the player");
    let mut actions = game_defaults();

    actions.apply_file(&path).expect("the file is used");

    let from_file = InputActions::from_json(player).expect("the same text");
    for name in ["Move", "Look", "Crouch"] {
        assert_eq!(
            actions.get_bindings(name),
            from_file.get_bindings(name),
            "{name}"
        );
    }
    let defaults = game_defaults();
    for name in ["Jump", "Use"] {
        assert_eq!(
            actions.get_bindings(name),
            defaults.get_bindings(name),
            "{name}"
        );
    }
    assert_eq!(logged_about(&path)[0].0, log::Level::Info);
}

#[test]
fn req_input_012_a_written_file_is_read_back_as_the_same_actions() {
    let path = folder("written").join("controls.json");
    game_defaults().write_file(&path).expect("written");

    let mut actions = InputActions::new();
    actions.apply_file(&path).expect("read");

    assert_eq!(actions, game_defaults());
    let text = std::fs::read_to_string(&path).expect("the file");
    assert_eq!(text, game_defaults().to_json());
}
