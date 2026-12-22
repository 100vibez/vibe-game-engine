//! A game asks for a scene to be loaded in the background (REQ-SCENE-044): the scene is
//! read off the main thread and put into the running world unit by unit, within the
//! budget of a frame, and the world at the end is the one that `Scenes::load` gives.
//!
//! The games have the camp of `town_pack/camp.rs` in a pack that they read through a gate.

mod both_ways;
mod town_pack;

use std::collections::BTreeMap;
use std::time::Duration;

use both_ways::{engine_writers, seen, Seen, Writer};
use town_pack::camp::{after_units, game, load, state, until_settled, CAMP, UNITS};
use town_pack::yard::{until_more, AT_ONCE};
use town_pack::{named, names, Door, Lock};
use uuid::Uuid;
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::{Query, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneHandle;

/// Criteria 1 and 2: while the reader of the scene has not returned, frames go on, the
/// request is loading, and nothing of the scene is in the running world. The scene is
/// read on another thread than that of the game.
#[test]
fn req_scene_044_frames_go_on_while_a_scene_is_read() {
    let (mut app, gate) = game(AT_ONCE);
    app.update();
    let before = gate.reads().len();
    gate.set(true);
    let camp = load(&mut app);
    assert!(matches!(state(&app, camp), SceneState::Waiting));

    for _ in 0..20 {
        app.update();
        assert!(state(&app, camp).is_loading());
        assert_eq!(names(&mut app), [] as [&str; 0]);
        assert_eq!(app.world().resource::<Scenes>().loaded(), []);
    }

    gate.set(false);
    assert!(until_settled(&mut app, camp).is_loaded());
    assert_eq!(names(&mut app), after_units(5));
    let reads = gate.reads();
    let [(name, thread)] = &reads[before..] else {
        panic!("{reads:?}");
    };
    assert_eq!(name, CAMP);
    assert_ne!(*thread, std::thread::current().id());
    assert_eq!(app.world().resource::<Scenes>().loaded(), [camp]);
}

/// The entity that the lock of an entity names, by the names of the two.
fn key_of(app: &mut App, name: &str) -> Option<String> {
    let locked = named(app, name);
    let key = app.world().get::<Lock>(locked)?.key.entity();
    let key = app.world().get::<Name>(key).expect("the key has a name");
    Some(key.0.clone())
}

/// Criteria 3, 4, 5 and 7: with a budget of zero, one unit of the camp appears in each of
/// five frames, whole: the tent with what is under it, and the chest with the key that its
/// lock names, though the key is written after two other units. The request is loading
/// until the frame of the last unit, and loaded in it, and the ambient light of the scene
/// is a resource from that frame on.
#[test]
fn req_scene_044_with_a_budget_of_zero_one_unit_appears_in_each_frame() {
    let (mut app, _) = game(Duration::ZERO);
    let light = |app: &App| {
        let light = app.world().get_resource::<AmbientLight>();
        light.map(|light| light.intensity)
    };
    assert_eq!(light(&app), None);
    let camp = load(&mut app);

    assert_eq!(until_more(&mut app, 0), after_units(1));
    for units in 2..=5 {
        assert!(state(&app, camp).is_loading(), "{units} units");
        assert_eq!(light(&app), None);
        app.update();
        assert_eq!(names(&mut app), after_units(units), "{units} units");
        if units >= 3 {
            assert_eq!(key_of(&mut app, "Chest").as_deref(), Some("Key"));
        }
    }
    assert!(state(&app, camp).is_loaded());
    assert_eq!(light(&app), Some(0.75));
    for _ in 0..3 {
        app.update();
        assert_eq!(names(&mut app), after_units(5));
    }
}

/// What two systems of a game saw in each frame.
#[derive(Default)]
struct Watched {
    /// The names of the entities, sorted, and whether the request was loaded, in `Update`.
    early: Vec<(Vec<String>, bool)>,
    /// The names of the entities, sorted, late in the frame.
    late: Vec<Vec<String>>,
}
vibe_engine::resource!(Watched);

/// The request that the systems read the state of.
struct TheCamp(SceneRequest);
vibe_engine::resource!(TheCamp);

fn sorted(named: &Query<&Name>) -> Vec<String> {
    let mut names: Vec<String> = named.iter().map(|name| name.0.clone()).collect();
    names.sort();
    names
}

fn see_early(
    named: Query<&Name>,
    scenes: Res<Scenes>,
    camp: Res<TheCamp>,
    mut seen: ResMut<Watched>,
) {
    let loaded = scenes.state(camp.0).is_loaded();
    seen.early.push((sorted(&named), loaded));
}

fn see_late(named: Query<&Name>, mut seen: ResMut<Watched>) {
    seen.late.push(sorted(&named));
}

/// Criteria 5, 6 and 7: units appear at one point of the frame, before the systems of the
/// game. A system that reads the entities early in a frame and one that reads them late
/// see the same, in every frame, and what they see is a number of whole units. In the
/// frame in which a system first reads that the request is loaded, it sees the whole
/// scene.
#[test]
fn req_scene_044_no_entity_appears_between_two_systems_of_a_frame() {
    let (mut app, _) = game(Duration::ZERO);
    let camp = load(&mut app);
    app.insert_resource(TheCamp(camp));
    app.insert_resource(Watched::default());
    app.add_system(see_early);
    app.add_system_in(Phase::Collect, see_late);

    until_settled(&mut app, camp);
    app.update();

    let seen = app.world().resource::<Watched>();
    let early: Vec<&Vec<String>> = seen.early.iter().map(|(names, _)| names).collect();
    assert_eq!(early, seen.late.iter().collect::<Vec<_>>());
    let mut steps: Vec<Vec<String>> = early.into_iter().cloned().collect();
    steps.dedup();
    steps.retain(|names| !names.is_empty());
    let whole_units: Vec<Vec<String>> = (1..=UNITS.len()).map(after_units).collect();
    assert_eq!(steps, whole_units);
    let first_loaded = seen.early.iter().find(|(_, loaded)| *loaded);
    assert_eq!(first_loaded, Some(&(after_units(5), true)));
    let before = seen.early.iter().filter(|(_, loaded)| !loaded);
    assert!(before.clone().all(|(names, _)| names.len() < 9));
}

/// What a world has of the entities of a spawn, by their ids.
fn by_id(app: &App, spawn: SceneHandle) -> BTreeMap<Uuid, Seen> {
    let mut writers = engine_writers();
    writers.push(("Door", Writer::text::<Door>()));
    writers.push(("Lock", Writer::text::<Lock>()));
    let all = seen(app.world(), spawn, &writers).into_iter();
    all.map(|entity| (entity.id, entity)).collect()
}

/// Criterion 8: the world of a scene that was loaded in the background, one unit in each
/// frame, is the one that `Scenes::load` gives in another game: the same entities, with
/// the same ids, components, parents and order of children, in one spawn, and the same
/// ambient light.
#[test]
fn req_scene_044_the_world_is_the_one_that_load_gives() {
    let (mut in_steps, _) = game(Duration::ZERO);
    let camp = load(&mut in_steps);
    let SceneState::Loaded(of_steps) = until_settled(&mut in_steps, camp) else {
        panic!("the camp is {:?}", state(&in_steps, camp));
    };

    let (mut at_once, _) = game(Duration::ZERO);
    let mut scenes = at_once.world_mut().resource_mut::<Scenes>();
    let whole = scenes.load(SceneSource::File(CAMP.into()));
    at_once.update();
    let SceneState::Loaded(of_whole) = state(&at_once, whole) else {
        panic!("the camp is {:?}", state(&at_once, whole));
    };

    let (steps, whole) = (by_id(&in_steps, of_steps), by_id(&at_once, of_whole));
    assert_eq!(steps.len(), 9);
    assert_eq!(steps, whole);
    let tent = steps.values().find(|entity| entity.name == "Tent");
    assert_eq!(tent.expect("the tent").children.0.len(), 1);
    let light = |app: &App| {
        let light = app.world().resource::<AmbientLight>();
        (light.color, light.intensity)
    };
    assert_eq!(light(&in_steps), light(&at_once));
    assert_eq!(light(&in_steps).1, 0.75);
    assert_eq!(names(&mut in_steps), names(&mut at_once));
}
