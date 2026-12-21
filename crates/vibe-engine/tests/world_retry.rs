//! REQ-SCENE-052. Failed cells of packed worlds, with and without a layer.
mod town_pack;

#[path = "world_retry/reader.rs"]
mod reader;
#[path = "world_retry/removal.rs"]
mod removal;
use reader::{game, Reply, ERRORS};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use town_pack::harbour::{harbour, layer, turn_off, turn_on, worlds, TIDE_IN};
use town_pack::yard::{is_ready, Gate, THE_CELL};
use town_pack::{cell, game_reading, id, load_point, move_to, names, run, sources, DISTANCES};
use vibe_engine::assets::AssetReader;
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneError, SceneSources};

const FIRST: &str = "worlds/first.vscene";
const SECOND: &str = "worlds/second.vscene";
const SIDES: [Option<&str>; 2] = [None, Some(TIDE_IN)];

struct Trial {
    app: App,
    world: WorldRequest,
    side: Option<&'static str>,
    gate: Gate,
    reply: Arc<Mutex<Reply>>,
    point: Entity,
}

fn ask(app: &mut App, path: &str, side: Option<&str>) -> WorldRequest {
    app.world_mut()
        .resource_mut::<Worlds>()
        .open_with_layers(path, side)
}

fn state(app: &App, world: WorldRequest, side: Option<&str>) -> CellState {
    let Some(name) = side else {
        return worlds(app).cell(world, THE_CELL);
    };
    worlds(app)
        .layer_cells(world, name)
        .into_iter()
        .find(|(cell, _)| *cell == THE_CELL)
        .expect("layer cell")
        .1
}

impl Trial {
    fn new(side: Option<&'static str>) -> Self {
        let (mut app, gate, reply) = game(side);
        let point = load_point(&mut app, 2.0, 2.0);
        let world = ask(&mut app, FIRST, side);
        let mut trial = Self {
            app,
            world,
            side,
            gate,
            reply,
            point,
        };
        assert!(matches!(trial.retry(), Err(SceneError::WorldNotOpen)));
        trial.settle();
        assert!(trial.state().is_failed());
        assert_eq!(ERRORS.get(), 1);
        trial
    }

    fn settle(&mut self) {
        run(&mut self.app, &[self.world]);
    }

    fn state(&self) -> CellState {
        state(&self.app, self.world, self.side)
    }

    fn retry(&mut self) -> Result<bool, SceneError> {
        self.app
            .world_mut()
            .resource_mut::<Worlds>()
            .retry_cell(self.world, THE_CELL, self.side)
    }

    fn request(&mut self, answer: Reply) {
        *self.reply.lock().expect("next answer") = answer;
        let before = self.gate.reads();
        assert!(self.retry().expect("open"));
        assert!(!self.retry().expect("duplicate"));
        assert!(matches!(self.state(), CellState::NotLoaded));
        assert!(!is_ready(&self.app, self.world));
        assert_eq!(self.gate.reads(), before);
        self.empty();
    }

    fn empty(&mut self) {
        assert!(names(&mut self.app).is_empty());
        let ids = self.app.world().resource::<EntityIdMap>();
        for n in 10..=12 {
            assert!(ids.get_entity(id(n)).is_none());
        }
    }

    fn loaded(&mut self) {
        let CellState::Loaded(handle) = self.state() else {
            panic!("expected a loaded cell")
        };
        let entities = SceneSpawner::entities(self.app.world(), handle).expect("spawn");
        assert_eq!(entities.len(), 2);
        let ids = self.app.world().resource::<EntityIdMap>();
        for n in [10, 11] {
            assert!(entities.contains(&ids.get_entity(id(n)).expect("unit")));
        }
        assert_eq!(names(&mut self.app), ["One", "Two"]);
        assert!(is_ready(&self.app, self.world));
        assert!(!self.retry().expect("loaded"));
        if let Some(name) = self.side {
            assert_eq!(layer(&self.app, self.world, name), LayerState::Loaded);
        }
    }

    fn reads(&self) -> Vec<String> {
        self.gate
            .reads()
            .into_iter()
            .filter(|(path, _)| path.contains("/cells/"))
            .map(|(path, reader)| {
                assert_ne!(reader, thread::current().id());
                path
            })
            .collect()
    }

    fn hold(&mut self, answer: Reply) {
        self.gate.set(true);
        self.request(answer);
        self.app.update();
        let start = Instant::now();
        while self.reads().len() < 2 {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(self.state(), CellState::Loading));
        assert!(!self.retry().expect("loading"));
        assert!(!is_ready(&self.app, self.world));
        self.empty();
    }
}

#[test]
fn req_scene_052_one_failure() {
    for side in SIDES {
        let mut t = Trial::new(side);
        let CellState::Failed(first) = t.state() else {
            unreachable!()
        };
        move_to(&mut t.app, t.point, -50.0, 2.0);
        t.settle();
        if let Some(name) = side {
            turn_off(&mut t.app, t.world, name);
            t.settle();
            turn_on(&mut t.app, t.world, name);
        }
        move_to(&mut t.app, t.point, 2.0, 2.0);
        for _ in 0..5 {
            t.app.update();
        }
        assert_eq!(t.reads().len(), 1);
        assert_eq!(ERRORS.get(), 1);
        let other = ask(&mut t.app, SECOND, side);
        run(&mut t.app, &[other]);
        let mut all = t.app.world_mut().resource_mut::<Worlds>();
        assert!(matches!(
            all.retry_cell(t.world, THE_CELL, Some("absent")),
            Err(SceneError::NoSuchLayer { .. })
        ));
        for absent in [cell(1, 0, 0), cell(0, 0, 1), cell(0, 1, 0), cell(0, 2, 0)] {
            assert!(!all.retry_cell(t.world, absent, side).expect("open"));
        }
        assert!(all.is_ready(t.world));
        let CellState::Failed(same) = t.state() else {
            unreachable!()
        };
        assert!(Arc::ptr_eq(&first, &same));
        t.request(Reply::Original);
        t.settle();
        t.loaded();
        assert!(state(&t.app, other, side).is_failed());
        assert!(is_ready(&t.app, other));
    }
}

#[test]
fn req_scene_052_only_the_named_content() {
    use town_pack::harbour::{pack, HARBOUR, TIDE_OUT};
    let reader = pack().reader();
    let broken = AssetReader::new(move |file| {
        if file.to_string_lossy().contains("/cells/") {
            return Ok(vec![0]);
        }
        reader.read(file)
    });
    let mut app = game_reading(broken, DISTANCES);
    let world = app
        .world_mut()
        .resource_mut::<Worlds>()
        .open_with_layers(HARBOUR, [TIDE_IN, TIDE_OUT]);
    load_point(&mut app, 4.0, 4.0);
    run(&mut app, &[world]);
    for side in [Some(TIDE_IN), None] {
        assert!(state(&app, world, side).is_failed());
        assert!(app
            .world_mut()
            .resource_mut::<Worlds>()
            .retry_cell(world, THE_CELL, side)
            .expect("open"));
        assert!(matches!(state(&app, world, side), CellState::NotLoaded));
        assert!(state(&app, world, Some(TIDE_OUT)).is_failed());
        assert_eq!(layer(&app, world, TIDE_OUT), LayerState::Loaded);
    }
    assert_eq!(layer(&app, world, TIDE_IN), LayerState::Loading);
    run(&mut app, &[world]);
    assert!(state(&app, world, None).is_failed());
    assert!(state(&app, world, Some(TIDE_IN)).is_failed());
}

#[test]
fn req_scene_052_text_has_no_cells() {
    let path = std::env::temp_dir().join(format!("retry-{}.vscene", std::process::id()));
    std::fs::write(&path, harbour().to_json().expect("text")).expect("file");
    let mut app = Game::new().into_app();
    app.insert_resource::<SceneSources>(sources(vec![]));
    let world = app.world_mut().resource_mut::<Worlds>().open(&path);
    run(&mut app, &[world]);
    std::fs::remove_file(path).expect("removed");
    for side in SIDES {
        assert!(!app
            .world_mut()
            .resource_mut::<Worlds>()
            .retry_cell(world, THE_CELL, side)
            .expect("open"));
        assert!(is_ready(&app, world));
    }
}

#[test]
fn req_scene_052_when_wanted() {
    for side in SIDES {
        // Exactly at load distance, in the margin, at removal distance, or no point.
        for x in [Some(-8.0), Some(-10.0), Some(-12.0), None] {
            let mut t = Trial::new(side);
            t.request(Reply::Original);
            if let Some(name) = side {
                assert_eq!(layer(&t.app, t.world, name), LayerState::Loading);
            }
            if let Some(x) = x {
                move_to(&mut t.app, t.point, x, 2.0);
            } else {
                t.app.world_mut().despawn(t.point);
            }
            t.app.update();
            assert!(is_ready(&t.app, t.world));
            assert!(matches!(t.state(), CellState::NotLoaded));
            if let Some(name) = side {
                assert_eq!(layer(&t.app, t.world, name), LayerState::Loaded);
            }
            load_point(&mut t.app, 2.0, 2.0);
            t.settle();
            t.loaded();
            assert_eq!(t.reads().len(), 2);
        }
        let mut t = Trial::new(side);
        t.request(Reply::Original);
        t.app.world_mut().resource_mut::<Worlds>().close(t.world);
        t.app.update();
        assert!(matches!(t.retry(), Err(SceneError::WorldNotOpen)));
        assert_eq!(t.reads().len(), 1);
        t.empty();
    }
}

#[test]
fn req_scene_052_off_layer() {
    let mut t = Trial::new(Some(TIDE_IN));
    turn_off(&mut t.app, t.world, TIDE_IN);
    t.settle();
    t.request(Reply::Original);
    assert_eq!(layer(&t.app, t.world, TIDE_IN), LayerState::Off);
    t.app.update();
    assert!(is_ready(&t.app, t.world));
    assert!(matches!(t.state(), CellState::NotLoaded));
    turn_on(&mut t.app, t.world, TIDE_IN);
    t.settle();
    t.loaded();
    assert_eq!(t.reads().len(), 2);
}

fn first_unit(t: &mut Trial) {
    let start = Instant::now();
    loop {
        t.app.update();
        if !names(&mut t.app).is_empty() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_micros(200));
    }
    assert_eq!(names(&mut t.app), ["One"]);
    assert!(matches!(t.state(), CellState::Loading));
    assert!(!t.retry().expect("putting"));
    assert!(!is_ready(&t.app, t.world));
}

#[test]
fn req_scene_052_fresh_attempt() {
    for side in SIDES {
        let mut t = Trial::new(side);
        for (index, answer) in [Reply::Missing, Reply::Damaged].into_iter().enumerate() {
            let CellState::Failed(old) = t.state() else {
                unreachable!()
            };
            t.request(answer);
            t.settle();
            let CellState::Failed(new) = t.state() else {
                panic!("expected another failure")
            };
            assert!(!Arc::ptr_eq(&old, &new));
            if index == 1 {
                assert_ne!(old.to_string(), new.to_string());
            }
            assert_eq!(ERRORS.get(), index + 2);
            assert!(is_ready(&t.app, t.world));
            if let Some(name) = side {
                assert_eq!(layer(&t.app, t.world, name), LayerState::Loaded);
            }
        }
        spawn_failure(&mut t);
        t.request(Reply::Original);
        first_unit(&mut t);
        t.app.update();
        t.loaded();
        assert_eq!(t.reads().len(), 5);
        assert_eq!(ERRORS.get(), 4);
    }
}

fn spawn_failure(t: &mut Trial) {
    t.request(Reply::Original);
    first_unit(t);
    let taken = t.app.world_mut().spawn_empty();
    t.app
        .world_mut()
        .resource_mut::<EntityIdMap>()
        .insert(id(11), taken);
    t.app.update();
    let CellState::Failed(error) = t.state() else {
        panic!("second unit should fail")
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }));
    assert_eq!(ERRORS.get(), 4);
    assert!(is_ready(&t.app, t.world));
    assert_eq!(
        t.app
            .world_mut()
            .resource_mut::<EntityIdMap>()
            .remove_by_id(id(11)),
        Some(taken)
    );
}

#[test]
fn req_scene_052_nearest_first() {
    for side in SIDES {
        let mut t = Trial::new(side);
        move_to(&mut t.app, t.point, 22.0, 2.0);
        t.settle();
        assert_eq!(ERRORS.get(), 2);
        t.app
            .world_mut()
            .resource_mut::<WorldLoadSettings>()
            .load_distance = 30.0;
        t.request(Reply::Original);
        assert!(t
            .app
            .world_mut()
            .resource_mut::<Worlds>()
            .retry_cell(t.world, cell(0, 2, 0), side)
            .expect("far"));
        t.settle();
        let reads = t.reads();
        assert_eq!(reads.len(), 4);
        assert!(reads[2].ends_with("/2_0.vscene"));
        assert!(reads[3].ends_with("/0_0.vscene"));
        assert_eq!(names(&mut t.app), ["Far", "One", "Two"]);
    }
}

#[test]
fn req_scene_052_dropped_attempt() {
    for side in SIDES {
        let mut t = Trial::new(side);
        t.hold(Reply::Damaged);
        move_to(&mut t.app, t.point, -12.0, 2.0);
        t.app.update();
        assert!(matches!(t.state(), CellState::NotLoaded));
        *t.reply.lock().expect("answer") = Reply::Original;
        move_to(&mut t.app, t.point, 2.0, 2.0);
        t.app.update();
        assert!(matches!(t.state(), CellState::Loading));
        t.gate.set(false);
        t.settle();
        t.loaded();
        assert_eq!(t.reads().len(), 3);
        assert_eq!(ERRORS.get(), 1);

        let mut t = Trial::new(side);
        t.request(Reply::Original);
        first_unit(&mut t);
        move_to(&mut t.app, t.point, -12.0, 2.0);
        t.app.update();
        t.empty();
        assert!(is_ready(&t.app, t.world));
        move_to(&mut t.app, t.point, 2.0, 2.0);
        t.settle();
        t.loaded();
    }
}

#[test]
fn req_scene_052_close_or_disable_during_retry() {
    for side in SIDES {
        let mut t = Trial::new(side);
        t.hold(Reply::Damaged);
        t.app.world_mut().resource_mut::<Worlds>().close(t.world);
        t.world = ask(&mut t.app, FIRST, side);
        t.app.update();
        t.empty();
        *t.reply.lock().expect("answer") = Reply::Original;
        t.gate.set(false);
        t.settle();
        t.loaded();
        assert_eq!(ERRORS.get(), 1);
    }
    let mut t = Trial::new(Some(TIDE_IN));
    t.hold(Reply::Damaged);
    turn_off(&mut t.app, t.world, TIDE_IN);
    t.app.update();
    t.empty();
    assert_eq!(layer(&t.app, t.world, TIDE_IN), LayerState::Off);
    turn_on(&mut t.app, t.world, TIDE_IN);
    t.app.update();
    *t.reply.lock().expect("answer") = Reply::Original;
    t.gate.set(false);
    t.settle();
    t.loaded();
    assert_eq!(ERRORS.get(), 1);
}

#[test]
fn req_scene_052_game_system_retries_before_the_next_check() {
    for side in SIDES {
        let mut t = Trial::new(side);
        let world = t.world;
        t.gate.set(true);
        *t.reply.lock().expect("answer") = Reply::Original;
        let mut asked = false;
        t.app
            .add_system(move |mut all: vibe_engine::ecs::ResMut<Worlds>| {
                if !asked {
                    asked = all.retry_cell(world, THE_CELL, side).expect("open");
                    assert!(asked);
                }
            });
        t.app.update();
        assert!(matches!(t.state(), CellState::NotLoaded));
        assert_eq!(t.reads().len(), 1);
        t.app.update();
        assert!(matches!(t.state(), CellState::Loading));
        if let Some(name) = side {
            assert_eq!(layer(&t.app, world, name), LayerState::Loading);
        }
        t.gate.set(false);
        t.settle();
        t.loaded();
    }
}
