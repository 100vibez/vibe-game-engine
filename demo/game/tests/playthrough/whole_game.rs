//! REQ-DEMO-018, criteria 1 to 4: one recording plays the whole demo, from the title through
//! the Courtyard, the Archive and the Tower to the End and back to the title.
//!
//! The recording is `tests/recordings/whole_game.json`, made from the acts of
//! `common::acts::whole_game` with
//!
//! ```text
//! cargo test -p vibe-demo --test playthrough -- --ignored make_the_whole_game_recording
//! ```
//!
//! It is played as the program plays it with `--replay` (`vibe_demo::replay::replaying`): the
//! game's own trace gives the checkpoints, which are compared with the list written here, one
//! after the other, while the run goes. The landmarks of the levels are checked by the test on
//! its own. A run stops with the scene, the checkpoint expected and the step of the recording
//! when it reaches something else, stalls, waits too long for a load or ends too early.

use std::time::{Duration, Instant};

use super::common::gate::Gated;
use super::common::{acts, Act, Run};
use vibe_demo::credits::{credits, pages, shown};
use vibe_demo::menus::START;
use vibe_demo::replay::{replaying, Checkpoint, Milestone, Trace};
use vibe_demo::{game, project_folder, Mode, TitleTravel};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::AssetReader;
use vibe_engine::core::FixedTime;
use vibe_engine::input::{InputPlayer, InputRecording};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;

/// The file of the recording, in this crate.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/recordings/whole_game.json"
);

/// The longest that a change may wait for its load, and the whole run may take.
const LOAD_LIMIT: Duration = Duration::from_secs(5);
const RUN_LIMIT: Duration = Duration::from_secs(300);

/// Frames without a step of the recording, out of a load, before a run counts as stalled.
const STALL_LIMIT: u32 = 20;

fn recording() -> InputRecording {
    InputRecording::read_file(FILE).expect("the recording of the whole game is read")
}

fn record_the_acts() -> InputRecording {
    Run::title().record(&acts::whole_game())
}

#[test]
#[ignore = "writes tests/recordings/whole_game.json; run it to make the recording again"]
fn make_the_whole_game_recording() {
    record_the_acts()
        .write_file(FILE)
        .expect("the recording is written");
}

/// The frames that the acts take, counted from the acts: each frame of a hold and its release.
fn frames_of(acts: &[Act]) -> u64 {
    let frames = |act: &Act| match *act {
        Act::Wait(frames) => frames,
        Act::Hold(_, frames) | Act::HoldBoth(_, _, frames) => frames + 1,
        Act::Tap(_) => 2,
        Act::WalkAndJump { frames, .. } => frames + 1,
        Act::Mouse(..) => 1,
    };
    acts.iter().map(|act| u64::from(frames(act))).sum()
}

/// Criterion 1: the file is the recording of the acts, one fixed step to a frame.
#[test]
fn req_demo_018_whole_game_the_recording_is_that_of_the_acts() {
    let kept = recording();
    assert!(
        kept == record_the_acts(),
        "tests/recordings/whole_game.json is not the recording of the acts: make it again"
    );
    assert_eq!(kept.frame_count(), frames_of(&acts::whole_game()));
    let run = Run::title();
    assert_eq!(kept.step(), run.app.world().resource::<FixedTime>().step());
    let text = std::fs::read_to_string(FILE).expect("the file");
    assert!(text.contains("\"version\": 2"), "the loads are in it");
}

/// A checkpoint as the list expects it: its scene and milestone.
type Expected = (&'static str, Milestone);

/// The checkpoints of the whole game, in order.
fn expected() -> Vec<Expected> {
    use Milestone::*;
    let s = String::from;
    let mut list = vec![
        ("Menu", Arrived),
        ("Menu", Pressed(s(START))),
        ("Menu", Left(s("Courtyard"))),
        ("Courtyard", Arrived),
        ("Courtyard", Carried(s("Box"))),
        ("Courtyard", Plate(s("Plate"))),
        ("Courtyard", Opened(s("Gate"))),
        ("Courtyard", Touched(s("Exit"))),
        ("Courtyard", Left(s("Archive"))),
        ("Archive", Arrived),
        ("Archive", Carried(s("BoxLeft"))),
        ("Archive", Plate(s("PlateLeft"))),
        ("Archive", Carried(s("BoxRight"))),
        ("Archive", Plate(s("PlateRight"))),
        ("Archive", Opened(s("Gate"))),
        ("Archive", Lever(s("Lever"))),
    ];
    let lamp = |i: usize| ("Archive", Lamp(format!("ReadingLamp{i:02}")));
    list.extend((0..5).map(lamp));
    list.push(("Archive", Opened(s("PowerDoor"))));
    list.extend((5..14).map(lamp));
    list.extend([
        ("Archive", Touched(s("Exit"))),
        ("Archive", Left(s("Tower"))),
        ("Tower", Arrived),
        ("Tower", Carried(s("Crate1"))),
        ("Tower", Carried(s("Crate2"))),
        ("Tower", StoodOn(s("Crate3"))),
        ("Tower", StoodOn(s("Crate2"))),
        ("Tower", StoodOn(s("Lift"))),
        ("Tower", Departed(s("Board"))),
        ("Tower", Departed(s("Crown"))),
        ("Tower", Switch),
        ("Tower", Left(s("End"))),
        ("End", Arrived),
        ("End", Pressed(s(vibe_demo::credits::NEXT))),
        ("End", Pressed(s(vibe_demo::credits::NEXT))),
        ("End", Pressed(s(vibe_demo::menus::MAIN_MENU))),
        ("End", Left(s("Menu"))),
        ("Menu", Arrived),
    ]);
    list
}

/// Why a run stopped: where, what it expected next, at which step of the recording.
#[derive(Debug, PartialEq)]
pub struct Stop {
    pub scene: String,
    pub expected: Option<Expected>,
    pub position: u64,
    pub reason: String,
}

/// What a run reached: the checkpoints, the step of the recording of each, where the player
/// was then, and the frames that each load took.
#[derive(Debug, Default)]
pub struct Played {
    pub checkpoints: Vec<Checkpoint>,
    pub positions: Vec<u64>,
    pub players: Vec<Option<Vec3>>,
    pub waits: Vec<(String, u64)>,
    landmarks: Landmarks,
}

/// The landmarks of the levels that the test sees for itself, by the step of the recording.
#[derive(Debug, Default)]
struct Landmarks {
    ledge: Option<u64>,
    summit: Option<u64>,
}

/// The settings of the reads of a run.
#[derive(Default)]
pub struct Reads {
    pub gate: Option<Gated>,
}

/// Plays a recording of the whole game from the start of the demo, as `--replay` does.
pub fn play(recording: InputRecording, reads: &Reads) -> Result<Played, Stop> {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let mut game = replaying(game(project), recording);
    if let Some(gate) = reads.gate.clone() {
        game = game.resource(AssetReader::new(move |path| gate.read(path)));
    }
    let mut run = Run::of(game);
    run.loads = false;
    let mut played = Played::default();
    let (start, mut loading, mut idle) = (Instant::now(), None::<Instant>, 0);
    let mut before = 0;
    loop {
        let position = run.app.world().resource::<InputPlayer>().frames_played();
        let stop = |played: &Played, reason: String| stopped(played, position, reason);
        if start.elapsed() > RUN_LIMIT {
            return Err(stop(&played, "the run takes too long".into()));
        }
        let waits = *run.app.world().resource::<Mode>() == Mode::Loading;
        loading = if waits {
            loading.or(Some(Instant::now()))
        } else {
            None
        };
        if loading.is_some_and(|since| since.elapsed() > LOAD_LIMIT) {
            return Err(stop(&played, "a load never completes".into()));
        }
        if waits {
            std::thread::sleep(Duration::from_millis(1));
        }
        run.frame_alone(&[]);
        let player = run.app.world().resource::<InputPlayer>();
        let (now, ended) = (player.frames_played(), player.has_ended());
        idle = if now > before || waits { 0 } else { idle + 1 };
        if idle > STALL_LIMIT && !ended {
            return Err(stop(&played, "the run stalled".into()));
        }
        before = now;
        follow(&mut run, &mut played, now)?;
        if ended {
            return finish(&mut run, played, now);
        }
        let mut player = run.app.world_mut().resource_mut::<InputPlayer>();
        if let Some(failure) = player.loads().failure() {
            let reason = format!("a load failed: {failure}");
            return Err(stopped(&played, now, reason));
        }
    }
}

/// The stop of a run at a step of the recording, with the checkpoint that it expected next.
fn stopped(played: &Played, position: u64, reason: String) -> Stop {
    let expected = expected().into_iter().nth(played.checkpoints.len());
    let scene = played
        .checkpoints
        .last()
        .map_or_else(String::new, |last| last.scene.clone());
    Stop {
        scene: expected
            .as_ref()
            .map_or(scene, |(scene, _)| (*scene).to_owned()),
        expected,
        position,
        reason,
    }
}

/// Takes the new checkpoints of the frame, each compared with the list, and the landmarks.
fn follow(run: &mut Run, played: &mut Played, position: u64) -> Result<(), Stop> {
    let trace = run.app.world().resource::<Trace>();
    let new: Vec<Checkpoint> = trace.checkpoints[played.checkpoints.len()..].to_vec();
    played.waits.clone_from(&trace.waits);
    for checkpoint in new {
        let expected = expected().into_iter().nth(played.checkpoints.len());
        let wanted = expected
            .as_ref()
            .map(|(scene, milestone)| (*scene, milestone));
        if wanted != Some((checkpoint.scene.as_str(), &checkpoint.milestone)) {
            let reason = format!("reached {checkpoint:?}");
            return Err(stopped(played, position, reason));
        }
        check_checkpoint(run, played, &checkpoint);
        let player = run
            .app
            .world()
            .resource::<Mode>()
            .plays()
            .then(|| run.position("Player"));
        played.players.push(player);
        played.positions.push(position);
        played.checkpoints.push(checkpoint);
    }
    note_landmarks(run, &mut played.landmarks, position);
    Ok(())
}

/// What the test checks for itself at a checkpoint: a fresh Courtyard, the summit before the
/// switch, the ledge before the box, and the first view of the End.
fn check_checkpoint(run: &mut Run, played: &Played, checkpoint: &Checkpoint) {
    let marks = &played.landmarks;
    match (checkpoint.scene.as_str(), &checkpoint.milestone) {
        ("Courtyard", Milestone::Arrived) => {
            let file = std::path::Path::new(vibe_demo::PROJECT_FOLDER)
                .join("Content/Scenes/Courtyard.vscene");
            let scene = SceneDocument::load(file).expect("the Courtyard");
            let spawn = scene.entities.iter().find(|e| e.name == "Player");
            let spawn = spawn.expect("a player").transform.position;
            assert!(
                run.position("Player").distance(spawn) < 0.05,
                "a fresh Courtyard"
            );
        }
        ("Courtyard", Milestone::Carried(_)) => assert!(marks.ledge.is_some(), "the ledge"),
        ("Tower", Milestone::Switch) => assert!(marks.summit.is_some(), "the summit"),
        ("End", Milestone::Arrived) => {
            let (_, menu, _) = super::common::ending::end_menu(run);
            assert_eq!(menu.items[0].text(), "Thank you for playing");
            assert_eq!(shown(&menu), Some(pages(&credits())[0].as_str()));
        }
        _ => {}
    }
}

/// The ledge of the Courtyard and the summit of the Tower, the first time the player stands
/// on them.
fn note_landmarks(run: &mut Run, marks: &mut Landmarks, position: u64) {
    if !run.app.world().resource::<Mode>().plays() {
        return;
    }
    let scene = run.scene();
    let player = run.entity("Player");
    let Some(character) = run.app.world().get::<CharacterState>(player).copied() else {
        return;
    };
    if scene == "Courtyard" && character.grounded && run.position("Player").y > 0.7 + 0.9 {
        marks.ledge = marks.ledge.or(Some(position));
    }
    if scene == "Tower" && character.ground == Some(run.entity("Summit")) {
        marks.summit = marks.summit.or(Some(position));
    }
}

/// The end of the recording: every checkpoint reached, and the working title after them.
fn finish(run: &mut Run, played: Played, position: u64) -> Result<Played, Stop> {
    if played.checkpoints.len() < expected().len() {
        return Err(stopped(&played, position, "the recording ended".into()));
    }
    assert_eq!(*run.app.world().resource::<Mode>(), Mode::Title);
    assert_eq!(super::common::menu::focused(run, Mode::Title), START);
    let world = run.app.world_mut();
    let views = world.query::<&TitleTravel>().iter(world).count();
    assert_eq!(views, 1, "the title view travels");
    Ok(played)
}

/// Criteria 2 and 4: the whole game in order, without a window, graphics, sound or the
/// fetched content, with the landmarks, every exit touched, one switch and five changes.
#[test]
fn req_demo_018_whole_game_plays_from_the_menu_to_the_end_and_back() {
    let played = play(recording(), &Reads::default()).unwrap_or_else(|stop| panic!("{stop:?}"));
    let marks = &played.landmarks;
    assert!(marks.ledge.is_some() && marks.summit.is_some(), "{marks:?}");
    let count = |wanted: fn(&Milestone) -> bool| {
        played
            .checkpoints
            .iter()
            .filter(|c| wanted(&c.milestone))
            .count()
    };
    assert_eq!(count(|m| matches!(m, Milestone::Left(_))), 5);
    assert_eq!(count(|m| matches!(m, Milestone::Switch)), 1);
    assert_eq!(count(|m| matches!(m, Milestone::Touched(_))), 2);
    assert_eq!(played.waits.len(), 5, "one load for each change");
}

/// Criterion 4: two fresh runs in one process agree at every checkpoint, step and place.
#[test]
fn req_demo_018_whole_game_two_runs_agree() {
    let first = play(recording(), &Reads::default()).unwrap_or_else(|stop| panic!("{stop:?}"));
    let second = play(recording(), &Reads::default()).unwrap_or_else(|stop| panic!("{stop:?}"));
    assert_eq!(first.checkpoints, second.checkpoints);
    assert_eq!(first.positions, second.positions);
    assert_eq!(first.players, second.players);
}

/// Criterion 3: slower reads of every scene change the frames that the loads wait, and no step
/// or checkpoint of the recording.
#[test]
fn req_demo_018_whole_game_slow_reads_change_no_step() {
    let fast = play(recording(), &Reads::default()).unwrap_or_else(|stop| panic!("{stop:?}"));
    let gate = Gated::default();
    gate.set(|gate| gate.delay = Some(Duration::from_millis(150)));
    let reads = Reads { gate: Some(gate) };
    let slow = play(recording(), &reads).unwrap_or_else(|stop| panic!("{stop:?}"));
    assert_eq!(fast.checkpoints, slow.checkpoints);
    assert_eq!(fast.positions, slow.positions);
    let frames = |played: &Played| played.waits.iter().map(|(_, n)| n).sum::<u64>();
    assert!(
        frames(&slow) > frames(&fast),
        "{:?} {:?}",
        slow.waits,
        fast.waits
    );
}

/// A scene file of the project with a change made to its text.
fn changed_scene(name: &str, change: impl FnOnce(&mut SceneDocument)) -> Vec<u8> {
    let file = std::path::Path::new(vibe_demo::PROJECT_FOLDER)
        .join("Content/Scenes")
        .join(name);
    let mut scene = SceneDocument::load(file).expect("the scene");
    change(&mut scene);
    scene.to_json().expect("the scene is written").into_bytes()
}

/// A run with one scene file read as other bytes.
fn swapped(name: &'static str, bytes: Vec<u8>) -> Result<Played, Stop> {
    let gate = Gated::default();
    gate.set(|gate| gate.swap = Some((name, bytes)));
    play(recording(), &Reads { gate: Some(gate) })
}

/// Criterion 3: a Courtyard without its exit stops the run in the Courtyard at its exit.
#[test]
fn req_demo_018_whole_game_fails_without_an_exit() {
    let bytes = changed_scene("Courtyard.vscene", |scene| {
        scene.entities.retain(|entity| entity.name != "Exit");
    });
    let stop = swapped("Courtyard.vscene", bytes).expect_err("the run stops");
    let exit = ("Courtyard", Milestone::Touched("Exit".into()));
    assert_eq!(
        (stop.scene.as_str(), stop.expected),
        ("Courtyard", Some(exit))
    );
    assert!(stop.position > 700, "{}", stop.reason);
}

/// Criterion 3: an exit of the Courtyard that leads to another scene stops the run when the
/// change is asked for.
#[test]
fn req_demo_018_whole_game_fails_at_a_wrong_destination() {
    let bytes = changed_scene("Courtyard.vscene", |scene| {
        let exit = scene
            .entities
            .iter_mut()
            .find(|entity| entity.name == "Exit");
        let exit = exit.expect("the exit").get_component_mut("LevelExit");
        exit.expect("a level exit").0["scene"] = "Scenes/Room.vscene".into();
    });
    let stop = swapped("Courtyard.vscene", bytes).expect_err("the run stops");
    let archive = ("Courtyard", Milestone::Left("Archive".into()));
    assert_eq!(stop.expected, Some(archive));
    assert!(stop.reason.contains("Room"), "{}", stop.reason);
}

/// Criterion 3: a read that never completes stops the run at the watchdog of the load.
#[test]
fn req_demo_018_whole_game_fails_when_a_read_never_completes() {
    let gate = Gated::default();
    gate.set(|gate| gate.held = Some("Tower.vscene"));
    let reads = Reads {
        gate: Some(gate.clone()),
    };
    let stop = play(recording(), &reads).expect_err("the run stops");
    gate.set(|gate| gate.held = None);
    assert_eq!(stop.expected, Some(("Tower", Milestone::Arrived)));
    assert_eq!(stop.reason, "a load never completes");
}

/// Criterion 3: a recording cut short ends before the final title.
#[test]
fn req_demo_018_whole_game_fails_when_the_recording_is_cut() {
    let text = recording().to_json();
    let mut json: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    json["frame_count"] = 3000.into();
    let frames = json["frames"].as_array_mut().expect("frames");
    frames.retain(|frame| frame["frame"].as_u64().is_some_and(|at| at < 3000));
    let waits = json["waits"].as_array_mut().expect("waits");
    waits.retain(|wait| wait["step"].as_u64().is_some_and(|at| at < 3000));
    let cut = InputRecording::from_json(&json.to_string()).expect("the cut recording");
    let stop = play(cut, &Reads::default()).expect_err("the run stops");
    assert_eq!(stop.scene, "Tower");
    assert_eq!(stop.position, 3000);
    assert_eq!(stop.reason, "the recording ended");
}
