//! REQ-EDITOR-005: the editor opens a real window and presents frames.
//!
//! The headless tests cannot find a fault in the creation of the window or its surface, so
//! this test opens the window. A window needs the main thread, so the test has its own
//! `main` (`harness = false`) and runs on it. Without a display it is reported as ignored.

use libtest_mimic::{Arguments, Failed, Trial};
use vibe_editor::window::{run, RunOptions};

const FRAMES: u64 = 3;

fn has_display() -> bool {
    if cfg!(all(unix, not(target_os = "macos"))) {
        ["WAYLAND_DISPLAY", "DISPLAY"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
    } else {
        true
    }
}

fn window_presents_frames() -> Result<(), Failed> {
    let dir = tempfile::TempDir::new()?;
    let preferences_path = dir.path().join("preferences.json");
    let report = run(RunOptions {
        preferences_path: Some(preferences_path.clone()),
        exit_after_frames: Some(FRAMES),
    })?;
    if report.frames_presented != FRAMES {
        return Err(format!("presented {} frames", report.frames_presented).into());
    }
    if !preferences_path.exists() {
        return Err("the preferences were not saved on exit".into());
    }
    // REQ-EDITOR-037: the pane layout is saved with them.
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&preferences_path)?)?;
    if !saved["pane_layout"].is_object() {
        return Err("the pane layout was not saved on exit".into());
    }
    Ok(())
}

fn main() {
    let mut args = Arguments::from_args();
    // One thread: libtest-mimic then runs the test on the main thread.
    args.test_threads = Some(1);
    let test = Trial::test(
        "req_editor_005_window_presents_frames",
        window_presents_frames,
    )
    .with_ignored_flag(!has_display());
    libtest_mimic::run(&args, vec![test]).exit();
}
