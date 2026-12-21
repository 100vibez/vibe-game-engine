//! The changes of scene of the demo keep drawing while the destination is read, and the
//! loading view, Quit, a failure and Retry around them (REQ-DEMO-005, criteria 1 to 3).
//!
//! The reads of scene files go through a gate, an `AssetReader` that holds the read of the
//! destination until the test releases it, or fails it. The runs do not wait for a change in
//! each frame (`Run::loads` is off): the test steps frame after frame through the load.

mod common;

use std::io;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use common::menu::*;
use common::Run;
use vibe_demo::menus::{MAIN_MENU, QUIT, RESTART, RETRY, START};
use vibe_demo::{Mode, SceneChanges};
use vibe_engine::assets::AssetReader;
use vibe_engine::core::{MouseButton, Name, WindowReport};
use vibe_engine::ecs::{Entity, Without};
use vibe_engine::prelude::*;
use vibe_engine::scene::EntityIdMap;
use vibe_engine::ui::MenuItem;

const COURTYARD: &str = "Courtyard.vscene";

/// What the gate does with the reads of scene files.
#[derive(Default)]
struct Gate {
    /// A read whose path has this in it waits.
    held: Option<&'static str>,
    /// A read whose path has this in it fails.
    failing: Option<&'static str>,
    /// Each read: its path and the name of its thread.
    reads: Vec<(String, String)>,
}

#[derive(Clone, Default)]
struct Gated(Arc<(Mutex<Gate>, Condvar)>);

impl Gated {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let shown = path.to_string_lossy().replace('\\', "/");
        let (lock, wake) = &*self.0;
        let mut gate = lock.lock().expect("the gate");
        let thread = std::thread::current().name().unwrap_or_default().to_owned();
        gate.reads.push((shown.clone(), thread));
        let start = Instant::now();
        while gate.held.is_some_and(|held| shown.contains(held)) {
            if start.elapsed() > Duration::from_secs(10) {
                return Err(io::Error::other("the gate was never opened"));
            }
            let wait = wake.wait_timeout(gate, Duration::from_millis(50));
            gate = wait.expect("the gate").0;
        }
        if gate.failing.is_some_and(|failing| shown.contains(failing)) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "taken away by the test",
            ));
        }
        drop(gate);
        std::fs::read(path)
    }

    fn set(&self, change: impl FnOnce(&mut Gate)) {
        change(&mut self.0 .0.lock().expect("the gate"));
        self.0 .1.notify_all();
    }

    fn reads_of(&self, name: &str) -> Vec<String> {
        let gate = self.0 .0.lock().expect("the gate");
        let reads = gate.reads.iter().filter(|(path, _)| path.contains(name));
        reads.map(|(_, thread)| thread.clone()).collect()
    }
}

/// A run with a screen for the mouse, whose files are read through a gate.
fn gated(run: Run) -> (Run, Gated) {
    let mut run = with_screen(run);
    run.loads = false;
    let gate = Gated::default();
    let reader = gate.clone();
    run.app
        .insert_resource(AssetReader::new(move |path| reader.read(path)));
    (run, gate)
}

/// The active entities of a name that play: not staged for a change.
fn playing(run: &mut Run, name: &str) -> usize {
    let world = run.app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Name), Without<Staged>>();
    let named: Vec<Entity> = query
        .iter(world)
        .filter(|(_, named)| named.0 == name)
        .map(|(entity, _)| entity)
        .collect();
    named.into_iter().filter(|e| world.is_active(*e)).count()
}

/// Frames while the destination is held: the old scene plays alone, the loading view has
/// the focus on Quit, and the cursor is free.
fn while_held(run: &mut Run, scene: &str, frames: usize) {
    for _ in 0..frames {
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(mode(run), Mode::Loading);
        assert_eq!(shows(run), scene, "the old scene is still there");
        assert_eq!(focused(run, Mode::Loading), QUIT);
        assert!(!run.app.world().resource::<CursorGrab>().is_grabbed());
    }
}

/// Runs frames until the change is over, checking in each that no frame has two players.
fn settle_alone(run: &mut Run) {
    let start = Instant::now();
    while mode(run) == Mode::Loading {
        assert!(
            start.elapsed().as_secs() < 10,
            "the change is still loading"
        );
        assert!(playing(run, "Player") <= 1, "two levels at once");
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
    }
    run.frame(&[]);
}

/// The same place of the player, but for the capsule settling on the ground in its first
/// steps, which a run that starts in another frame takes at another time.
fn near(at: Vec3, expected: Vec3) -> bool {
    (at - expected).length() < 0.01
}

/// The ids of the entities of the scenes, sorted.
fn ids(run: &Run) -> Vec<String> {
    let map = run.app.world().resource::<EntityIdMap>();
    let mut ids: Vec<String> = map.iter().map(|(id, _)| id.to_string()).collect();
    ids.sort();
    ids
}

/// Criteria 1 to 3 for Start: the read is on a thread of its own, the title keeps drawing
/// with the loading view for frames that answer input, the commands of criterion 3 are
/// ignored, and the Courtyard is played after one handover.
#[test]
fn req_demo_005_routes_start_keeps_the_title_until_the_courtyard_is_ready() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    while_held(&mut run, "title", 3);
    // Ignored while the change is pending: pause, Escape, a middle press.
    key(&mut run, KeyCode::Escape);
    run.frame(&[button(MouseButton::Middle, true)]);
    run.frame(&[button(MouseButton::Middle, false)]);
    while_held(&mut run, "title", 3);
    // The press of Quit dragged off it is no press.
    let on_quit = over(&mut run, Mode::Loading, QUIT);
    run.frame(&[on_quit]);
    run.frame(&[button(MouseButton::Left, true)]);
    run.frame(&[WindowReport::PointerMoved { x: 2.0, y: 2.0 }]);
    run.frame(&[button(MouseButton::Left, false)]);
    assert!(!ended(&run));
    while_held(&mut run, "title", 3);
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Courtyard".into())
    );
    assert_eq!(heard(&run).1, [START], "one press, no Quit");
    assert_eq!(playing(&mut run, "Player"), 1);
    let threads = gate.reads_of(COURTYARD);
    assert_eq!(threads, ["vibe-worlds"], "one read, off the frame thread");
    let fresh = Run::start().position("Player");
    assert!(
        near(run.position("Player"), fresh),
        "the start of the level"
    );
}

/// Criterion 3: Quit by keyboard ends a stalled change without waiting for its read, and a
/// late result changes nothing.
#[test]
fn req_demo_005_quit_by_keyboard_ends_a_stalled_change() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    while_held(&mut run, "title", 3);
    key(&mut run, KeyCode::Enter);
    assert!(ended(&run));
    assert!(run
        .app
        .world()
        .resource::<SceneChanges>()
        .pending()
        .is_none());
    gate.set(|gate| gate.held = None);
    after_release(&mut run);
}

/// Criterion 3: Quit by mouse ends a stalled change in the same way.
#[test]
fn req_demo_005_quit_by_mouse_ends_a_stalled_change() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.held = Some(COURTYARD));
    click(&mut run, Mode::Title, START);
    while_held(&mut run, "title", 3);
    click(&mut run, Mode::Loading, QUIT);
    assert!(ended(&run));
    gate.set(|gate| gate.held = None);
    after_release(&mut run);
}

/// After the read of a dropped change returns: nothing of the Courtyard appears.
fn after_release(run: &mut Run) {
    for _ in 0..30 {
        run.frame(&[]);
        std::thread::sleep(Duration::from_millis(1));
        assert_eq!(playing(run, "Player"), 0);
        assert_eq!(shows(run), "title");
    }
    let world = run.app.world_mut();
    assert_eq!(world.query::<&Staged>().iter(world).count(), 0);
}

/// Criterion 3: a change that fails names the destination and the reason, and offers Retry,
/// Main menu and Quit. Retry, after the file is back, asks for the same destination.
#[test]
fn req_demo_005_a_failed_change_offers_retry() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.failing = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Failed);
    let (_, menu, _) = menu_of(&mut run, Mode::Failed);
    let Some(MenuItem::Label { text }) = menu.items.first() else {
        panic!("the failure has a message");
    };
    assert!(text.contains("Courtyard"), "{text}");
    assert!(text.contains("taken away by the test"), "{text}");
    let buttons: Vec<&str> = menu
        .buttons()
        .filter_map(|item| menu.items[item].button_name())
        .collect();
    assert_eq!(buttons, [RETRY, MAIN_MENU, QUIT]);
    assert_eq!(shows(&mut run), "title", "the title is still there");
    gate.set(|gate| gate.failing = None);
    click(&mut run, Mode::Failed, RETRY);
    settle_alone(&mut run);
    assert_eq!(
        (mode(&run), shows(&mut run)),
        (Mode::Playing, "Courtyard".into())
    );
}

/// Criterion 3: from a failure, Main menu goes back to the title.
#[test]
fn req_demo_005_a_failed_change_goes_back_to_the_title() {
    let (mut run, gate) = gated(Run::title());
    gate.set(|gate| gate.failing = Some(COURTYARD));
    key(&mut run, KeyCode::Enter);
    settle_alone(&mut run);
    // The title is made of the Courtyard too: its file reads again.
    gate.set(|gate| gate.failing = None);
    click(&mut run, Mode::Failed, MAIN_MENU);
    settle_alone(&mut run);
    assert_eq!((mode(&run), shows(&mut run)), (Mode::Title, "title".into()));
}

/// Criterion 1: Restart level, after a direct start, gives the level as it began with the
/// same ids, and the old level plays alone until the handover; Main menu then goes back to
/// the title.
#[test]
fn req_demo_005_restart_and_main_menu_from_the_courtyard() {
    let (mut run, gate) = gated(Run::start());
    let (start_ids, start_at) = (ids(&run), run.position("Player"));
    run.play(&[common::Act::Hold(KeyCode::W, 40)]);
    assert_ne!(run.position("Player"), start_at);
    gate.set(|gate| gate.held = Some(COURTYARD));
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, RESTART);
    while_held(&mut run, "Courtyard", 3);
    assert_eq!(playing(&mut run, "Player"), 1);
    gate.set(|gate| gate.held = None);
    settle_alone(&mut run);
    assert_eq!(mode(&run), Mode::Playing);
    assert_eq!(ids(&run), start_ids, "the same ids");
    assert!(
        near(run.position("Player"), start_at),
        "the level as it began"
    );
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, MAIN_MENU);
    settle_alone(&mut run);
    assert_eq!((mode(&run), shows(&mut run)), (Mode::Title, "title".into()));
    assert_eq!(playing(&mut run, "Player"), 0);
}
