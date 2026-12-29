//! REQ-EDITOR-005: the editor opens a real window and presents frames, and none while nothing
//! happens, also while the build in the background watches a game (REQ-EDITOR-257).
//! REQ-EDITOR-052: with autosave on, it writes the copies also when no input arrives and when
//! the window cannot draw. REQ-EDITOR-048: the window gets the title that names the project and
//! the scene.
//!
//! The headless tests cannot find a fault in the creation of the window or its surface, so
//! these tests open the window. A window needs the main thread, so the binary has its own
//! `main` (`harness = false`). Without a display the tests are reported as ignored.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use libtest_mimic::{Arguments, Failed, Trial};
use vibe_assets::project::GameConfig;
use vibe_editor::session::{autosave_path, EditorSession};
use vibe_editor::window::{run, RunOptions, RunReport};
use vibe_engine::renderer::RenderChoices;

const FRAMES: u64 = 3;
/// The longest the test waits for [`FRAMES`] frames. A window that is hidden, or a display
/// that is off, presents none.
const FRAME_TIME_LIMIT: Duration = Duration::from_secs(60);
/// How long the idle run lasts.
const IDLE_RUN: Duration = Duration::from_secs(8);
/// How long before the end of the idle run the last frame must have been presented. The
/// frames of the start are over long before, also where a software driver has to make the
/// engine's renderer and the first picture: they end with the project browser faded in.
const IDLE_AT_END: Duration = Duration::from_secs(1);
/// How long the run with autosave on lasts: the frames of the start are over long before
/// its end, so a frame near the end was asked for by autosave.
const AUTOSAVE_RUN: Duration = Duration::from_secs(8);
/// The autosave interval of that run, the shortest the editor waits.
const AUTOSAVE_INTERVAL_SECS: u32 = 1;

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
    let start = Instant::now();
    let report = run(RunOptions {
        preferences_path: Some(preferences_path.clone()),
        exit_after_frames: Some(FRAMES),
        exit_after: Some(FRAME_TIME_LIMIT),
        ..RunOptions::default()
    })?;
    if report.frames_presented != FRAMES {
        let hint = if report.frames_presented < FRAMES {
            " Is the window hidden or the display off?"
        } else {
            ""
        };
        return Err(format!(
            "presented {} of {FRAMES} frames in {:.3} s (time limit {} s).{hint}",
            report.frames_presented,
            start.elapsed().as_secs_f64(),
            FRAME_TIME_LIMIT.as_secs()
        )
        .into());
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

fn idle_window_draws_no_frames() -> Result<(), Failed> {
    let dir = tempfile::TempDir::new()?;
    let report = run(RunOptions {
        preferences_path: Some(dir.path().join("preferences.json")),
        exit_after_frames: None,
        exit_after: Some(IDLE_RUN),
        ..RunOptions::default()
    })?;
    let Some(idle) = report.idle_at_end else {
        return Err("presented no frame".into());
    };
    if idle < IDLE_AT_END {
        return Err(format!(
            "with no input, the last of {} frames was presented {} ms before the end",
            report.frames_presented,
            idle.as_millis()
        )
        .into());
    }
    Ok(())
}

/// A project whose game is the Cargo package `game` in its folder `game`, opened when the
/// editor starts. Returns the preferences file and the folder that holds them.
fn project_with_a_cargo_game() -> Result<(PathBuf, tempfile::TempDir), Failed> {
    let dir = tempfile::TempDir::new()?;
    let preferences_path = dir.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences_path.clone());
    let root = session.create_project(dir.path(), "Game")?;
    // An empty scene: a new scene with a sky draws until its light has settled (#791).
    let scene = root.join("Content").join("Scenes").join("Main.vscene");
    vibe_scene::SceneDocument::new("Main").save(&scene)?;
    // The engine's default render settings, whose picture settles with the first one; a new
    // project's temporal smoothing mixes 32 pictures, which a software driver draws over most
    // of the idle run (#1124). That the picture settles is REQ-EDITOR-095's.
    let config = &session
        .project
        .as_ref()
        .ok_or("no project")?
        .paths
        .config_dir;
    let rendering = vibe_engine::rendering_file(config);
    vibe_engine::write_render_choices(&rendering, &RenderChoices::default())?;
    let package = root.join("game");
    std::fs::create_dir_all(package.join("src"))?;
    let manifest = "[package]\nname = \"game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    std::fs::write(package.join("Cargo.toml"), manifest)?;
    std::fs::write(package.join("src").join("main.rs"), "fn main() {}\n")?;
    let project = session.project.as_mut().ok_or("no project")?;
    project.descriptor.game = Some(GameConfig {
        manifest: Some("game/Cargo.toml".to_owned()),
        ..GameConfig::cargo("game")
    });
    project.descriptor.save(&project.file)?;
    session.preferences.project.auto_load_last_project = true;
    session.save_preferences()?;
    Ok((preferences_path, dir))
}

/// Waits, before the window opens, until the project has opened and the build in the
/// background watches its game.
fn wait_for_the_watch(session: &mut EditorSession) {
    let start = Instant::now();
    while session.background_build_watches().is_none() && start.elapsed() < FRAME_TIME_LIMIT {
        session.update_background_work();
        session.update_game();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        session.background_build_watches().is_some(),
        "the build in the background never watched the game"
    );
}

fn idle_window_with_a_watched_game_draws_no_frames() -> Result<(), Failed> {
    let (preferences_path, dir) = project_with_a_cargo_game()?;
    let report = run(RunOptions {
        preferences_path: Some(preferences_path),
        exit_after: Some(IDLE_RUN),
        prepare: Some(wait_for_the_watch),
        ..RunOptions::default()
    })?;
    // Cargo writes the lock file of the game when it builds, and looking at the sources does
    // not: the build of the opening ran in the run (REQ-EDITOR-274).
    if !dir
        .path()
        .join("Game")
        .join("game")
        .join("Cargo.lock")
        .exists()
    {
        return Err("the build in the background did not run when the project opened".into());
    }
    let Some(idle) = report.idle_at_end else {
        return Err("presented no frame".into());
    };
    if idle < IDLE_AT_END {
        return Err(format!(
            "while the build in the background watched the game and nothing changed, the \
             last of {} frames was presented {} ms before the end",
            report.frames_presented,
            idle.as_millis()
        )
        .into());
    }
    Ok(())
}

/// Runs the editor with autosave on and no input, in a project that opens with the scene
/// `Main` changed. Returns the report, the scene file and the folder that holds them.
fn autosave_run(options: RunOptions) -> Result<(RunReport, PathBuf, tempfile::TempDir), Failed> {
    let dir = tempfile::TempDir::new()?;
    let preferences_path = dir.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences_path.clone());
    let root = session.create_project(dir.path(), "Game")?;
    let scene = root.join("Content").join("Scenes").join("Main.vscene");
    session.create_entity("Cube");
    session.save_active_scene_as(&scene, Instant::now());
    session.remember_open_scenes();
    session.preferences.project.auto_load_last_project = true;
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = AUTOSAVE_INTERVAL_SECS;
    session.save_preferences()?;
    let report = run(RunOptions {
        preferences_path: Some(preferences_path),
        exit_after: Some(AUTOSAVE_RUN),
        // The project opens with Main, and a change makes it need an autosaved copy.
        prepare: Some(|session| {
            session.create_entity("Sphere");
        }),
        ..options
    })?;
    if !autosave_path(&scene).is_file() {
        return Err(format!(
            "with autosave every {AUTOSAVE_INTERVAL_SECS} s and no input, no copy of the \
             changed scene was written ({} frames presented, {} skipped)",
            report.frames_presented, report.frames_skipped
        )
        .into());
    }
    Ok((report, scene, dir))
}

fn idle_window_autosaves() -> Result<(), Failed> {
    let (report, _, _dir) = autosave_run(RunOptions::default())?;
    // Covered by other windows, the window draws no frame, as a minimised one does.
    if report.frames_skipped > 0 {
        return Ok(());
    }
    let Some(idle) = report.idle_at_end else {
        return Err("presented no frame".into());
    };
    let limit = Duration::from_secs(u64::from(AUTOSAVE_INTERVAL_SECS) * 2);
    if idle >= limit {
        return Err(format!(
            "with autosave every {AUTOSAVE_INTERVAL_SECS} s and no input, the last of {} frames \
             was presented {} ms before the end",
            report.frames_presented,
            idle.as_millis()
        )
        .into());
    }
    Ok(())
}

fn minimised_window_autosaves() -> Result<(), Failed> {
    let (report, scene, _dir) = autosave_run(RunOptions {
        minimise_after_frames: Some(FRAMES),
        ..RunOptions::default()
    })?;
    let copy_age = std::fs::metadata(autosave_path(&scene))?
        .modified()?
        .elapsed()?;
    let Some(idle) = report.idle_at_end else {
        return Err("presented no frame".into());
    };
    // Only on macOS does a window that cannot be seen give no texture (wgpu's `Occluded`).
    // Elsewhere, and on a display without a window manager, a minimised window goes on
    // drawing, and autosave runs in its frames.
    if report.frames_skipped == 0 && !cfg!(target_os = "macos") {
        return Ok(());
    }
    // A window that the system never showed, as while the screen is locked, is not minimised,
    // and wgpu gives it textures: there is nothing to check.
    if !report.minimised {
        eprintln!("skipped: the window was never visible, so it was not minimised");
        return Ok(());
    }
    // The window draws until it is minimised, and none after that.
    if report.frames_skipped == 0 {
        return Err(format!(
            "the window went on drawing after it was minimised ({} frames)",
            report.frames_presented
        )
        .into());
    }
    if copy_age >= idle {
        return Err(format!(
            "the minimised window presented its last frame {} ms before the end and skipped \
             {} frames; the copy was written {} ms before the end, not after that frame",
            idle.as_millis(),
            report.frames_skipped,
            copy_age.as_millis()
        )
        .into());
    }
    Ok(())
}

/// A window whose requests for a redraw are not answered after its first frames, as on
/// Wayland while the system shows it no frame (#1693): it writes the copy all the same, and
/// draws no frame to do so.
fn window_without_an_answer_to_a_redraw_autosaves() -> Result<(), Failed> {
    let (report, scene, _dir) = autosave_run(RunOptions {
        unanswered_after_frames: Some(FRAMES),
        ..RunOptions::default()
    })?;
    if report.frames_presented > FRAMES {
        return Err(format!("{} frames were presented", report.frames_presented).into());
    }
    let copy_age = std::fs::metadata(autosave_path(&scene))?
        .modified()?
        .elapsed()?;
    let Some(idle) = report.idle_at_end else {
        return Err("presented no frame".into());
    };
    if copy_age >= idle || report.redraws_unanswered == 0 {
        return Err(format!(
            "the last frame was presented {} ms before the end and the copy was written {} ms \
             before the end, not after that frame ({} rounds without a frame)",
            idle.as_millis(),
            copy_age.as_millis(),
            report.redraws_unanswered
        )
        .into());
    }
    Ok(())
}

/// The title of the window after a run that opened the project `Game` with its start scene
/// `Main`, which a new project has and opens (REQ-EDITOR-203).
const PROJECT_TITLE: &str = "Vibe Editor - Game - Main";

fn window_shows_the_title_of_the_project_and_the_scene() -> Result<(), Failed> {
    let dir = tempfile::TempDir::new()?;
    let preferences_path = dir.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences_path.clone());
    session.create_project(dir.path(), "Game")?;
    session.preferences.project.auto_load_last_project = true;
    session.save_preferences()?;
    let report = run(RunOptions {
        preferences_path: Some(preferences_path),
        exit_after_frames: Some(FRAMES),
        exit_after: Some(FRAME_TIME_LIMIT),
        ..RunOptions::default()
    })?;
    let Some(title) = report.window_title else {
        return Err("no window was opened".into());
    };
    // X11 and Wayland do not report the title of a window: winit gives an empty one.
    if title.is_empty() && cfg!(all(unix, not(target_os = "macos"))) {
        return Ok(());
    }
    if title != PROJECT_TITLE {
        return Err(format!("the window's title is {title:?}, not {PROJECT_TITLE:?}").into());
    }
    Ok(())
}

/// The tests by name. Each opens a window, and a process can have only one event loop, so
/// each runs in a process of its own: this binary started again with [`CHILD_VARIABLE`].
const TESTS: [(&str, fn() -> Result<(), Failed>); 7] = [
    (
        "req_editor_005_window_presents_frames",
        window_presents_frames,
    ),
    (
        "req_editor_005_idle_window_draws_no_frames",
        idle_window_draws_no_frames,
    ),
    (
        "req_editor_257_idle_window_with_a_watched_game_draws_no_frames",
        idle_window_with_a_watched_game_draws_no_frames,
    ),
    (
        "req_editor_052_idle_window_autosaves",
        idle_window_autosaves,
    ),
    (
        "req_editor_052_minimised_window_autosaves",
        minimised_window_autosaves,
    ),
    (
        "req_editor_052_window_without_an_answer_to_a_redraw_autosaves",
        window_without_an_answer_to_a_redraw_autosaves,
    ),
    (
        "req_editor_048_the_window_shows_the_title_of_the_project_and_the_scene",
        window_shows_the_title_of_the_project_and_the_scene,
    ),
];
/// Names the test that this process runs on its main thread.
const CHILD_VARIABLE: &str = "VIBE_EDITOR_WINDOW_TEST";

/// Runs the test `name` in a child process and reports what it wrote when it failed.
fn run_in_child(name: &str) -> Result<(), Failed> {
    let output = std::process::Command::new(std::env::current_exe()?)
        .env(CHILD_VARIABLE, name)
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr)
        .trim()
        .to_string()
        .into())
}

/// The body of a child process: runs the test named by [`CHILD_VARIABLE`].
fn child_main(name: &str) -> std::process::ExitCode {
    let Some((_, test)) = TESTS.iter().find(|(test_name, _)| *test_name == name) else {
        eprintln!("no window test is called {name}");
        return std::process::ExitCode::FAILURE;
    };
    match test() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(failed) => {
            eprintln!("{}", failed.message().unwrap_or("the test failed"));
            std::process::ExitCode::FAILURE
        }
    }
}

fn main() -> std::process::ExitCode {
    if let Ok(name) = std::env::var(CHILD_VARIABLE) {
        return child_main(&name);
    }
    let mut args = Arguments::from_args();
    // One at a time: two windows at once would disturb the idle test.
    args.test_threads = Some(1);
    let tests = TESTS
        .iter()
        .map(|(name, _)| {
            Trial::test(*name, move || run_in_child(name)).with_ignored_flag(!has_display())
        })
        .collect();
    libtest_mimic::run(&args, tests).exit_code()
}
