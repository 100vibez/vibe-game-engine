//! REQ-EDITOR-275. The slow tests build fresh Cargo packages outside the workspace.
use std::path::Path;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NoticeLevel, ProjectTemplate};

fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("prefs.json"))
}

fn step(editor: &mut EditorSession, start: Instant) {
    editor.update_background_work();
    editor.update_game();
    for notice in editor.take_notices() {
        assert_ne!(notice.level, NoticeLevel::Error, "{}", notice.message);
    }
    assert!(start.elapsed() < Duration::from_mins(20), "game timed out");
    std::thread::sleep(Duration::from_millis(5));
}

fn first_picture(editor: &mut EditorSession) -> Duration {
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let start = Instant::now();
    assert!(editor.play());
    loop {
        step(editor, start);
        assert!(
            editor.play_state().is_playing(),
            "game stopped before the first frame"
        );
        editor.set_game_view([640, 360], 1.0);
        if let Some(frame) =
            editor.show_game_frame(|frames, slot| frames.show(&device, &queue, slot))
        {
            assert_eq!((frame.width(), frame.height()), (640, 360));
            assert!(editor.game_frame_shown());
            let elapsed = start.elapsed();
            assert!(editor.stop());
            return elapsed;
        }
    }
}

fn reopen(editor: &mut EditorSession, root: &Path) {
    editor.open_project(root).expect("reopen");
    let start = Instant::now();
    while editor.opening_project() {
        step(editor, start);
    }
    assert!(editor.take_failed_open().is_none());
}

fn check_unsaved(editor: &mut EditorSession) {
    assert!(editor.create(vibe_editor::session::NewEntity::Cube));
    let cube = editor
        .active_document()
        .expect("scene")
        .entities
        .last()
        .expect("cube")
        .id;
    editor.set_selection(vec![cube]);
    let (_, _, device, queue) = crate::support::viewport::gpu();
    assert!(editor.play());
    let start = Instant::now();
    while editor.game_place(cube).is_none() {
        step(editor, start);
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "game did not see unsaved cube"
        );
        editor.set_game_view([640, 360], 1.0);
        let _ = editor.show_game_frame(|frames, slot| frames.show(&device, &queue, slot));
    }
    assert!(editor.stop());
}

fn measure(template: ProjectTemplate, background: bool) {
    let dir = TempDir::new().expect("game folder");
    let mut editor = session(&dir);
    editor.set_build_in_background(background);
    let root = editor
        .create_project_from(dir.path(), "My Project", template)
        .expect("new game");
    let start = Instant::now();
    if background {
        while !editor.background_build_runs() {
            step(&mut editor, start);
        }
        while editor.background_build_wake().is_some() {
            step(&mut editor, start);
        }
        assert!(root.join("Components.vtypes").is_file());
    }
    eprintln!(
        "{template:?} background={background} before Play {:?}",
        start.elapsed()
    );
    for run in 1..=3 {
        let elapsed = first_picture(&mut editor);
        eprintln!("{template:?} background={background} Play {run}: {elapsed:?}");
    }
    reopen(&mut editor, &root);
    check_unsaved(&mut editor);
}

#[test]
#[ignore = "compiles four fresh games and presents real viewport frames"]
fn req_editor_275_first_and_repeat_play() {
    for background in [false, true] {
        for template in [ProjectTemplate::Empty, ProjectTemplate::SunAndSky] {
            measure(template, background);
        }
    }
}

fn build(editor: &mut EditorSession) {
    let start = Instant::now();
    assert!(editor.build_project());
    while editor.game_running() {
        step(editor, start);
    }
    assert!(editor.has_build());
}

fn check_scene(command: &mut std::process::Command, expected: &[&str]) {
    let output = command.output().expect("launch the generated game");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout
            .lines()
            .any(|line| line == format!("Scene entities: {expected:?}")),
        "{stdout}"
    );
}

fn source(root: &Path) -> std::process::Command {
    let mut command = std::process::Command::new("cargo");
    command.current_dir(root).args([
        "run",
        "--quiet",
        "--manifest-path",
        "Source/Cargo.toml",
        "--",
        "--check-scene",
        ".",
    ]);
    command
}

// A no-argument release launch must find the project next to the executable.
fn launch_standalone(program: &Path, cwd: &Path) {
    let report = cwd.join("frames.log");
    let mut child = std::process::Command::new(program)
        .current_dir(cwd)
        .env(vibe_engine::REPORT_SHOWN, "1")
        .stdout(std::fs::File::create(&report).expect("frame report"))
        .spawn()
        .expect("standalone launch");
    let start = Instant::now();
    let mut shown = false;
    while start.elapsed() < Duration::from_secs(60) {
        let lines = std::fs::read_to_string(&report).expect("read frame report");
        if lines.lines().any(|line| line == vibe_engine::SHOWN_LINE) {
            shown = true;
            break;
        }
        if child.try_wait().expect("check process").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    child.wait().expect("reap standalone game");
    assert!(shown, "no standalone frame");
}

fn verify_package(template: ProjectTemplate, names: &[&str]) {
    let dir = TempDir::new().expect("game folder");
    let mut editor = session(&dir);
    editor.set_build_in_background(false);
    let root = editor
        .create_project_from(dir.path(), "My Project", template)
        .expect("new game");
    build(&mut editor);
    let launcher = root.join("Source/src/main.rs");
    let edited = std::fs::read_to_string(&launcher).expect("launcher") + "\n// My rules\n";
    std::fs::write(&launcher, &edited).expect("edit");
    reopen(&mut editor, &root);
    check_scene(&mut source(&root), names);
    check_unsaved(&mut editor);
    build(&mut editor);
    assert_eq!(std::fs::read_to_string(launcher).expect("launcher"), edited);
    let start = Instant::now();
    assert!(editor.run_build());
    while editor.game_starting() {
        step(&mut editor, start);
    }
    assert!(editor.game_running());
    assert!(editor.stop());
    drop(editor);
    let copy = dir.path().join("Relocated");
    std::fs::rename(root.join("Build"), &copy).expect("move build");
    std::fs::remove_dir_all(&root).expect("remove temporary project");
    let program = copy.join(format!("vibe-game{}", std::env::consts::EXE_SUFFIX));
    let mut command = std::process::Command::new(&program);
    check_scene(command.current_dir(dir.path()).arg("--check-scene"), names);
    launch_standalone(&program, dir.path());
}

#[test]
#[ignore = "compiles debug and release games and opens their windows"]
fn req_editor_275_build_and_run_both_templates() {
    verify_package(ProjectTemplate::Empty, &[]);
    verify_package(
        ProjectTemplate::SunAndSky,
        &["Camera", "Floor", "Sky", "Sun"],
    );
}

#[test]
fn req_editor_275_both_templates_connect_the_program_and_keep_edits() {
    let dir = TempDir::new().expect("folder");
    let mut editor = session(&dir);
    for (name, template) in [
        ("My Project", ProjectTemplate::Empty),
        ("Daylight", ProjectTemplate::SunAndSky),
    ] {
        let root = editor
            .create_project_from(dir.path(), name, template)
            .expect("project");
        let project = vibe_editor::project::ProjectState::load(&root).expect("saved project");
        let game = project.descriptor.game.expect("game");
        assert_eq!(game.package.as_deref(), Some("vibe-game"));
        assert_eq!(game.manifest.as_deref(), Some("Source/Cargo.toml"));
        let manifest = root.join("Source/Cargo.toml");
        let cargo = std::fs::read_to_string(&manifest).expect("manifest");
        assert!(cargo.contains("[workspace]") && cargo.contains("vibe-engine"));
        let main = root.join("Source/src/main.rs");
        let code = std::fs::read_to_string(&main).expect("program");
        assert!(code.contains("Game::new().project(project)"));
        std::fs::write(&main, "// my edits").expect("edit");
        reopen(&mut editor, &root);
        assert_eq!(
            std::fs::read_to_string(main).expect("program"),
            "// my edits"
        );
        assert_eq!(std::fs::read_to_string(manifest).expect("manifest"), cargo);
    }
}

#[test]
fn req_editor_275_conflicts_preserve_files_and_the_open_project() {
    let dir = TempDir::new().expect("folder");
    let mut editor = session(&dir);
    let old = dir.path().join("Old");
    vibe_editor::project::ProjectState::create(&old, "Old").expect("older project");
    reopen(&mut editor, &old);
    assert!(!old.join("Source").exists());
    assert!(editor
        .project
        .as_ref()
        .expect("open")
        .descriptor
        .game
        .is_none());
    let root = dir.path().join("Game");
    std::fs::create_dir(&root).expect("existing folder");
    for relative in ["Source", "Source/src/main.rs", "Content/Scenes/Main.vscene"] {
        let conflict = root.join(relative);
        std::fs::create_dir_all(conflict.parent().expect("parent")).expect("folder");
        std::fs::write(&conflict, "preserve").expect("user file");
        let error = editor
            .create_project(dir.path(), "Game")
            .expect_err("conflict");
        assert!(error
            .to_string()
            .contains(relative.split('/').next().expect("folder")));
        assert_eq!(
            std::fs::read_to_string(&conflict).expect("user file"),
            "preserve"
        );
        assert!(!root.join("Game.vproject").exists());
        assert_eq!(editor.project.as_ref().expect("open").root, old);
        std::fs::remove_file(conflict).expect("clear conflict");
        if relative.starts_with("Source/") {
            std::fs::remove_dir_all(root.join("Source")).expect("remove empty folders");
        }
    }
    editor.create_project(dir.path(), "Game").expect("retry");
}

#[cfg(unix)]
#[test]
fn req_editor_275_refuses_a_dangling_source_link() {
    let dir = TempDir::new().expect("folder");
    let root = dir.path().join("Game");
    std::fs::create_dir(&root).expect("existing folder");
    let target = dir.path().join("Missing");
    let source = root.join("Source");
    std::os::unix::fs::symlink(&target, &source).expect("link");
    let mut editor = session(&dir);
    assert!(editor.create_project(dir.path(), "Game").is_err());
    assert_eq!(std::fs::read_link(source).expect("original link"), target);
    assert!(!target.exists());
    assert!(!root.join("Game.vproject").exists());
}
