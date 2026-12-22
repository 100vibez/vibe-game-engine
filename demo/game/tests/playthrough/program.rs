//! REQ-DEMO-018, criterion 5: the program plays the recording of the whole game with
//! `--replay`, and its trace is held to the route of the runs in CI.
//!
//! The limit of time of a replay is tested here in the test process: it is the same for a
//! replay in a window and one without. The built program is tested by two ignored tests, which
//! need the folder of a build of the demo, made as File > Build of the editor makes it:
//!
//! ```text
//! VIBE_DEMO_BUILD=<the build folder> \
//!     cargo test -p vibe-demo --test playthrough -- --ignored --nocapture built_program
//! ```
//!
//! They run the program of the build with a copy of the recording outside the build, read the
//! checkpoints and the pages of the credits that it prints, and compare them with the route
//! of [`super::route`] and with the run of the same recording in this process. One runs the
//! demo of the build; the other runs the project with the change of
//! `tests/fixtures/wrong_destination.json`, which must fail. Each prints the commit that the
//! program was built from, the build folder and the digests of the program and the recording.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::common::gate::Gated;
use super::common::Run;
use super::route::{check_pages, expected};
use super::whole_game::{play, recording, Reads};
use vibe_demo::replay::{replaying_within, ReplayOutcome};
use vibe_demo::{game, project_folder, Mode, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::AssetReader;
use vibe_engine::core::EndRequest;
use vibe_engine::scene::SceneDocument;

/// A replay whose read never completes ends as failed at its limit of time, with the loading
/// view up, instead of waiting for ever: in a window as without one.
#[test]
fn req_demo_018_a_replay_ends_failed_at_its_limit_of_time() {
    let gate = Gated::default();
    gate.set(|gate| gate.held = Some("Tower.vscene"));
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let limit = Duration::from_secs(2);
    let held = gate.clone();
    let game = replaying_within(game(project), recording(), limit)
        .resource(AssetReader::new(move |path| held.read(path)));
    let start = Instant::now();
    let mut run = Run::of(game);
    run.loads = false;
    while !run.app.world().resource::<EndRequest>().is_asked() {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "the replay never ends"
        );
        run.frame_alone(&[]);
    }
    gate.set(|gate| gate.held = None);
    assert!(start.elapsed() >= limit);
    let outcome = run.app.world().resource::<ReplayOutcome>().clone();
    assert_eq!(outcome.passed, Some(false));
    assert!(
        outcome.line.starts_with("replay failed: "),
        "{}",
        outcome.line
    );
    assert!(
        outcome
            .line
            .ends_with("ended in Loading, not ended within 2 s"),
        "{}",
        outcome.line
    );
    assert_eq!(*run.app.world().resource::<Mode>(), Mode::Loading);
}

/// What the program printed: the commit it was built from, its checkpoints without their
/// steps and with them, the pages of the credits, and the outcome.
#[derive(Debug, Default)]
struct Printed {
    revision: String,
    route: Vec<String>,
    checkpoints: Vec<String>,
    pages: Vec<String>,
    outcome: String,
}

fn read_printed(output: &str) -> Printed {
    let mut printed = Printed::default();
    for line in output.lines() {
        if let Some((_, revision)) = line.split_once(" built from ") {
            revision.clone_into(&mut printed.revision);
        } else if let Some(checkpoint) = line.strip_prefix("checkpoint ") {
            let mut parts = checkpoint.splitn(3, ' ');
            let (scene, _, milestone) = (parts.next(), parts.next(), parts.next());
            let scene = scene.unwrap_or_default();
            printed
                .route
                .push(format!("{scene} {}", milestone.unwrap_or_default()));
            printed.checkpoints.push(checkpoint.to_owned());
        } else if let Some(page) = line.strip_prefix("credits ") {
            let page: String = serde_json::from_str(page).expect("a page is printed as JSON");
            printed.pages.push(page);
        } else if line.starts_with("replay passed") || line.starts_with("replay failed") {
            line.clone_into(&mut printed.outcome);
        }
    }
    printed
}

/// The route as the list of CI expects it, in the form the program prints.
fn expected_route() -> Vec<String> {
    let list = expected().into_iter();
    list.map(|(scene, milestone)| format!("{scene} {milestone:?}"))
        .collect()
}

/// Whether the printed route is the expected one; else the first checkpoint that differs.
fn compare_route(printed: &[String], wanted: &[String]) -> Result<(), String> {
    let at = printed.iter().zip(wanted).position(|(a, b)| a != b);
    if let Some(at) = at {
        return Err(format!(
            "checkpoint {at}: expected {}, the program reached {}",
            wanted[at], printed[at]
        ));
    }
    if printed.len() != wanted.len() {
        let next = wanted
            .get(printed.len())
            .map_or("nothing more", String::as_str);
        return Err(format!(
            "{} checkpoints of {}: expected next {next}",
            printed.len(),
            wanted.len()
        ));
    }
    Ok(())
}

/// The build folder that the tests of the program run, from `VIBE_DEMO_BUILD`.
fn build_folder() -> PathBuf {
    let folder = std::env::var_os("VIBE_DEMO_BUILD")
        .expect("VIBE_DEMO_BUILD names the folder of a build of the demo");
    let folder = PathBuf::from(folder)
        .canonicalize()
        .expect("the build folder");
    assert!(
        folder.join("Demo.vproject").is_file(),
        "not a build: {folder:?}"
    );
    folder
}

/// A folder of its own for a test, outside the build and the project.
fn work_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the work folder");
    folder
}

fn git(arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(PROJECT_FOLDER)
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// The SHA-256 digest of a file, by the tool of the system.
fn digest(file: &Path) -> String {
    let tools: [(&str, &[&str]); 2] = [("sha256sum", &[]), ("shasum", &["-a", "256"])];
    for (tool, arguments) in tools {
        match Command::new(tool).args(arguments).arg(file).output() {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                return text
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
            }
            _ => {}
        }
    }
    "unknown".to_owned()
}

/// Runs the program of the build with `--replay` and `--no-window`, on `project` if given,
/// with a copy of the recording outside the build; prints what the run was.
fn run_program(build: &Path, work: &Path, project: Option<&Path>) -> (bool, Printed) {
    let input = work.join("whole_game.json");
    std::fs::copy(super::whole_game::FILE, &input).expect("the recording is copied");
    let program = build.join(format!("vibe-demo{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(&program);
    command.current_dir(build).args(project);
    command.arg("--replay").arg(&input).arg("--no-window");
    let output = command.output().expect("the program of the build runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    std::fs::write(work.join("output.txt"), &text).expect("the output is kept");
    let printed = read_printed(&text);
    println!("build folder: {}", build.display());
    println!("program: {} sha256 {}", program.display(), digest(&program));
    println!("recording: {} sha256 {}", input.display(), digest(&input));
    println!("built from: {}", printed.revision);
    println!(
        "platform: {}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("exit: {:?}; {}", output.status.code(), printed.outcome);
    (output.status.success(), printed)
}

/// The program of a build plays the recording as the run in CI does: the same digest of the
/// recording, the route of the list, the same steps as this process, every entry of the
/// credits, and an exit that says it passed. The build is of the commit checked out here.
#[test]
#[ignore = "needs VIBE_DEMO_BUILD, a build of the demo made by the editor"]
fn req_demo_018_built_program_plays_as_in_ci() {
    let build = build_folder();
    let work = work_folder("built-program");
    let (passed, printed) = run_program(&build, &work, None);
    let head = git(&["rev-parse", "HEAD"]);
    let changed = git(&["status", "--porcelain", "--untracked-files=no"]);
    println!(
        "checked out: {head}{}",
        if changed.is_empty() {
            ""
        } else {
            " with changes"
        }
    );
    assert_eq!(printed.revision, head, "the build is of another commit");
    let kept = std::fs::read(super::whole_game::FILE).expect("the recording");
    assert_eq!(std::fs::read(work.join("whole_game.json")).ok(), Some(kept));
    compare_route(&printed.route, &expected_route()).unwrap_or_else(|error| panic!("{error}"));
    check_pages(&printed.pages).unwrap_or_else(|error| panic!("{error}"));
    let here = play(recording(), &Reads::default()).unwrap_or_else(|stop| panic!("{stop:?}"));
    let steps = here.checkpoints.iter();
    let steps: Vec<String> = steps
        .map(|c| format!("{} {} {:?}", c.scene, c.step, c.milestone))
        .collect();
    assert_eq!(printed.checkpoints, steps, "the steps of this process");
    let count = expected_route().len();
    let frames = recording().frame_count();
    let outcome = format!("replay passed: {frames} steps, {count} checkpoints, ended in Title");
    assert_eq!(printed.outcome, outcome);
    assert!(passed, "the exit code says it passed");
}

/// The demo project with the change of the fixture, in a folder of its own: the scenes,
/// settings and project file, without what a build or a fetch adds.
fn project_with_fixture(work: &Path) -> PathBuf {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wrong_destination.json");
    let fixture: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture).expect("the fixture")).expect("JSON");
    let field = |name: &str| fixture[name].as_str().expect("a field of the fixture");
    let project = work.join("project");
    copy_project(Path::new(PROJECT_FOLDER), &project);
    let file = project.join(field("scene"));
    let mut scene = SceneDocument::load(&file).expect("the scene of the fixture");
    let entity = scene
        .entities
        .iter_mut()
        .find(|e| e.name == field("entity"));
    let entity = entity.expect("the entity of the fixture");
    let component = entity.get_component_mut(field("component"));
    component.expect("the component of the fixture").0[field("field")] = field("value").into();
    std::fs::write(&file, scene.to_json().expect("the scene")).expect("the scene is written");
    project
}

/// Copies a project folder, leaving out its build, its local state and the fetched content.
fn copy_project(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("the project") {
        let entry = entry.expect("an entry");
        let name = entry.file_name();
        if ["Build", ".vibe", "Fetched"]
            .iter()
            .any(|left| name == *left)
        {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type().expect("a type").is_dir() {
            copy_project(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("a file is copied");
        }
    }
}

/// The program of a build, given the project of the fixture whose Courtyard leads to the
/// Room, fails: its route differs where the Courtyard is left, its outcome says that the load
/// that the recording waits for is another, and its exit code says it failed.
#[test]
#[ignore = "needs VIBE_DEMO_BUILD, a build of the demo made by the editor"]
fn req_demo_018_built_program_fails_at_a_wrong_destination() {
    let build = build_folder();
    let work = work_folder("built-program-wrong-destination");
    let project = project_with_fixture(&work);
    let (passed, printed) = run_program(&build, &work, Some(&project));
    let error = compare_route(&printed.route, &expected_route()).expect_err("another route");
    println!("route: {error}");
    let left = "expected Courtyard Left(\"Archive\"), the program reached Courtyard Left(\"Room\")";
    assert!(error.ends_with(left), "{error}");
    assert!(
        printed.outcome.starts_with("replay failed: "),
        "{}",
        printed.outcome
    );
    // The recording waits for the load of the Archive; the program loads the Room.
    let outcome = &printed.outcome;
    assert!(
        outcome.contains("load failed") && outcome.contains("Room"),
        "{outcome}"
    );
    assert!(!passed, "the exit code says it failed");
}
