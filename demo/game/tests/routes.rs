//! The routes of the changes of scene of the demo (REQ-DEMO-005, criteria 1 and 3): Restart
//! level and Main menu from every level, a start with `VIBE_START_SCENE`, and contacts with
//! an exit that repeat or come while a change is pending.
//!
//! The exit to the End and the routes of a build are not here: the End is issue #913, and a
//! build reads the packs of the fetched content, which the tests do not have.

mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use common::gate::*;
use common::menu::*;
use common::Run;
use vibe_demo::change::start_scene;
use vibe_demo::menus::{MAIN_MENU, RESTART};
use vibe_demo::{game_at, project_folder, Destination, Mode, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;
use vibe_engine::{FrameTrace, TraceEvent};

/// The levels that a player plays, by their keys in the content folder.
const LEVELS: [&str; 3] = [
    "Scenes/Courtyard.vscene",
    "Scenes/Archive.vscene",
    "Scenes/Tower.vscene",
];

fn project() -> Project {
    Project::open(&project_folder(std::iter::empty())).expect("the demo opens")
}

/// A run started directly in `level`, with a screen for the mouse.
fn run_in(level: Destination) -> Run {
    with_screen(Run::of(game_at(project(), level)))
}

/// Restart level, then Main menu: the level as it began, with the same ids, then the title.
fn restart_then_main_menu(mut run: Run, name: &str) {
    let start_ids = ids(&run);
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, RESTART);
    settle_alone(&mut run);
    assert_eq!((mode(&run), shows(&mut run)), (Mode::Playing, name.into()));
    assert_eq!(ids(&run), start_ids, "{name}: the same ids");
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, MAIN_MENU);
    settle_alone(&mut run);
    let shown = (mode(&run), shows(&mut run));
    assert_eq!(shown, (Mode::Title, "title".into()), "{name}");
    assert_eq!(playing(&mut run, "Player"), 0, "{name}");
}

/// Criterion 1: Restart level and Main menu from each level.
#[test]
fn req_demo_005_restart_and_main_menu_from_every_level() {
    for key in LEVELS {
        let level = Destination::of_key(Some(&project()), key);
        let name = level.name.clone();
        restart_then_main_menu(run_in(level), &name);
    }
}

/// Criterion 1: after a start with `VIBE_START_SCENE`, Restart level gives the level as it
/// was at launch, also when its file changed since.
#[test]
fn req_demo_005_restart_after_an_override_gives_the_level_at_launch() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo_override");
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let file = folder.join("Override.vscene");
    let scenes = Path::new(PROJECT_FOLDER).join("Content/Scenes");
    std::fs::copy(scenes.join("Archive.vscene"), &file).expect("the level is copied");
    let level = start_scene(Some(file.clone().into_os_string())).expect("a direct start");
    assert!(matches!(level.source, SceneSource::Document(_)));
    let mut run = run_in(level);
    let start_ids = ids(&run);
    std::fs::copy(scenes.join("Courtyard.vscene"), &file).expect("the file changes");
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, RESTART);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Archive".into())
    );
    assert_eq!(ids(&run), start_ids, "the level as it was at launch");
}

/// Criterion 3: two contacts with the exit in one frame, and more while the change is
/// pending, ask for one change, which takes the player to the scene of the exit.
#[test]
fn req_demo_005_contacts_with_an_exit_ask_for_one_change() {
    let (mut run, gate) = gated(Run::start());
    run.app.insert_resource(FrameTrace::default());
    let (exit, player) = (run.entity("Exit"), run.entity("Player"));
    gate.set(|gate| gate.held = Some("Archive.vscene"));
    for _ in 0..10 {
        for _ in 0..2 {
            run.app.world_mut().send_event(CollisionStarted {
                entity_a: exit,
                entity_b: player,
                sensor_a: true,
                sensor_b: false,
            });
        }
        run.frame(&[]);
    }
    assert_eq!(mode(&run), Mode::Loading);
    gate.set(|gate| gate.held = None);
    let start = Instant::now();
    while mode(&run) == Mode::Loading && start.elapsed().as_secs() < 10 {
        settle_alone(&mut run);
    }
    let trace = run.app.world().resource::<FrameTrace>();
    let events = trace.records().iter().flat_map(|record| &record.events);
    let asked = events.filter(|event| matches!(event, TraceEvent::Requested(_)));
    assert_eq!(asked.count(), 1, "one change");
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Archive".into())
    );
}
