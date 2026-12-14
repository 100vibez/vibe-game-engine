//! A game changes to another scene without a long frame (REQ-SCENE-045): the new scene is
//! loaded in the background next to the scenes that are there, and takes their place in
//! the frame in which its last unit appears.
//!
//! The games have the camp of `town_pack/camp.rs` in a pack that they read through a gate.
//! The scene that is there before the change is the menu of the pack, with one entity,
//! `Title`.

mod town_pack;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use town_pack::camp::{after_units, camp, game, state, until_settled, CAMP};
use town_pack::yard::{self, until_more, Gate, AT_ONCE, WALLS, YARD};
use town_pack::{
    game_reading, id, names, open, point, run, scene, sources, worlds, Pack, DISTANCES, MENU,
};
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::{Query, Res};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneError};

/// Loads the menu in one frame, and makes an entity of the game in code.
fn with_the_menu(app: &mut App) -> SceneRequest {
    let menu = with_a_scene(app, SceneSource::File(MENU.into()));
    assert_eq!(names(app), ["Mine", "Title"]);
    menu
}

/// Loads a scene in one frame, and makes an entity of the game in code.
fn with_a_scene(app: &mut App, scene: SceneSource) -> SceneRequest {
    let request = app.world_mut().resource_mut::<Scenes>().load(scene);
    app.world_mut().spawn(Name::new("Mine"));
    app.update();
    assert!(state(app, request).is_loaded(), "{:?}", state(app, request));
    request
}

/// Asks for a change to a scene of the pack in the background, as a system does.
fn change_to(app: &mut App, scene: &str) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.change_to_in_background(SceneSource::File(scene.into()))
}

/// The names of the first units of the camp and `more`, sorted.
fn camp_and(units: usize, more: &[&str]) -> Vec<String> {
    let mut names = after_units(units);
    names.extend(more.iter().map(|name| (*name).to_owned()));
    names.sort();
    names
}

fn ambient_light(app: &App) -> Option<f32> {
    let light = app.world().get_resource::<AmbientLight>();
    light.map(|light| light.intensity)
}

/// Criteria 1, 2, 3 and 4: frames go on while the new scene is read, and the scene that
/// is there stays whole. With a budget of zero one unit of the new scene appears in a
/// frame, next to it. In the frame of the last unit the old scene is gone, the settings of
/// the new one are resources, and the request is loaded. What the game made stays.
#[test]
fn req_scene_045_the_old_scene_stays_whole_until_the_last_unit_of_the_new_one() {
    let (mut app, gate) = game(Duration::ZERO);
    let menu = with_the_menu(&mut app);
    gate.set(true);
    let level = change_to(&mut app, CAMP);
    for _ in 0..20 {
        app.update();
        assert!(state(&app, level).is_loading());
        assert!(state(&app, menu).is_loaded());
        assert_eq!(names(&mut app), ["Mine", "Title"]);
    }

    gate.set(false);
    assert_eq!(until_more(&mut app, 2), camp_and(1, &["Mine", "Title"]));
    for units in 2..=4 {
        assert!(state(&app, level).is_loading());
        assert!(state(&app, menu).is_loaded());
        assert_eq!(ambient_light(&app), None);
        app.update();
        assert_eq!(names(&mut app), camp_and(units, &["Mine", "Title"]));
    }
    assert!(state(&app, level).is_loading());

    app.update();

    assert_eq!(names(&mut app), camp_and(5, &["Mine"]));
    assert!(state(&app, level).is_loaded());
    assert!(matches!(state(&app, menu), SceneState::Removed));
    assert_eq!(ambient_light(&app), Some(0.75));
    assert_eq!(app.world().resource::<Scenes>().loaded(), [level]);
    for _ in 0..5 {
        app.update();
        assert_eq!(names(&mut app), camp_and(5, &["Mine"]));
    }
}

/// What a system of the game saw in a frame: whether the title of the menu was there, and
/// the number of entities of the camp.
#[derive(Clone, Default)]
struct Seen(Arc<Mutex<Vec<(bool, usize)>>>);
vibe_engine::resource!(Seen);

fn look(names: Query<&Name>, seen: Res<Seen>) {
    let title = names.iter().any(|name| name.0 == "Title");
    let of_camp = names.iter().filter(|name| name.0 != "Title").count();
    seen.0.lock().expect("what was seen").push((title, of_camp));
}

/// Criterion 4: no system sees the new scene whole next to the old one, and none sees a
/// frame with neither. With a budget of zero and with a budget for everything at once.
#[test]
fn req_scene_045_no_frame_has_both_scenes_whole_and_none_has_neither() {
    for budget in [Duration::ZERO, AT_ONCE] {
        let (mut app, _) = game(budget);
        let seen = Seen::default();
        app.insert_resource(seen.clone());
        app.add_system(look);
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        scenes.load(SceneSource::File(MENU.into()));
        app.update();
        let level = change_to(&mut app, CAMP);

        assert!(until_settled(&mut app, level).is_loaded());
        app.update();

        let seen = seen.0.lock().expect("what was seen").clone();
        let whole = after_units(5).len();
        for (title, of_camp) in &seen {
            assert_eq!(*title, *of_camp < whole, "{budget:?}: {seen:?}");
        }
        assert_eq!(seen.first(), Some(&(true, 0)), "{budget:?}");
        assert_eq!(seen.last(), Some(&(false, whole)), "{budget:?}");
    }
}

/// A scene with one entity, whose id no entity of the yard, the camp or the menu has.
const HUT: &str = "levels/hut.vscene";

/// A game whose pack has the yard as a world, and the camp, the hut and the menu as
/// scenes.
fn game_with_a_world() -> (App, Gate) {
    let hut = scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]);
    let from = sources(vec![(CAMP, camp()), (HUT, hut), (YARD, yard::yard())]);
    let scenes = [CAMP, HUT, MENU];
    let pack = Pack::build(&scenes, worlds(&[YARD]), &from).expect("the pack is built");
    let gate = Gate::default();
    (
        game_reading(gate.in_front_of(pack.reader()), DISTANCES),
        gate,
    )
}

/// Criteria 5 and 6: the scenes that leave are those that were asked for before the
/// change: a scene that is loaded, and one that was asked for in the background and is
/// read with the new scene. A scene that is asked for after the change stays, though it
/// is loaded before the change is done. An open world stays.
#[test]
fn req_scene_045_the_scenes_asked_for_before_the_change_leave() {
    let (mut app, gate) = game_with_a_world();
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    // An entity of the yard has the id of the title of the menu of the pack.
    let lobby = scene("Lobby", vec![point(81, "Title", 0.0, 0.0)]);
    let menu = with_a_scene(&mut app, SceneSource::Document(lobby));
    gate.set(true);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let hut = scenes.load_in_background(SceneSource::File(HUT.into()));
    let level = change_to(&mut app, CAMP);
    let shed = scene("Shed", vec![point(61, "Shed", 0.0, 0.0)]);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let later = scenes.load(SceneSource::Document(shed));
    app.update();
    assert!(state(&app, later).is_loaded());
    assert!(state(&app, hut).is_loading());
    assert!(state(&app, level).is_loading());
    let with_walls = |units: usize, more: &[&str]| {
        let more: Vec<&str> = WALLS.iter().chain(more).copied().collect();
        camp_and(units, &more)
    };
    assert_eq!(names(&mut app), with_walls(0, &["Mine", "Shed", "Title"]));

    gate.set(false);
    assert!(until_settled(&mut app, level).is_loaded());

    assert_eq!(names(&mut app), with_walls(5, &["Mine", "Shed"]));
    assert!(matches!(state(&app, menu), SceneState::Removed));
    assert!(matches!(state(&app, hut), SceneState::Removed));
    assert!(state(&app, later).is_loaded());
    assert!(app.world().resource::<Worlds>().is_ready(yard));
    assert_eq!(app.world().resource::<Scenes>().loaded(), [level, later]);
}

/// Criterion 6: of two changes that load at once, the one that was asked for last is the
/// scene at the end.
#[test]
fn req_scene_045_of_two_changes_the_last_one_stays() {
    let (mut app, gate) = game_with_a_world();
    let menu = with_the_menu(&mut app);
    gate.set(true);
    let first = change_to(&mut app, CAMP);
    let second = change_to(&mut app, HUT);
    app.update();
    gate.set(false);

    assert!(until_settled(&mut app, second).is_loaded());

    assert_eq!(names(&mut app), ["Hut", "Mine"]);
    assert!(matches!(state(&app, first), SceneState::Removed));
    assert!(matches!(state(&app, menu), SceneState::Removed));
    assert_eq!(app.world().resource::<Scenes>().loaded(), [second]);
}

/// Criterion 7: a change that fails removes nothing. A scene that the pack does not have,
/// and a scene whose fifth unit cannot be spawned: the units that appeared are removed,
/// and the menu is whole and loaded.
#[test]
fn req_scene_045_a_change_that_fails_removes_nothing() {
    let (mut app, _) = game(Duration::ZERO);
    let menu = with_the_menu(&mut app);
    let missing = change_to(&mut app, "levels/no-such-level.vscene");
    let SceneState::Failed(error) = until_settled(&mut app, missing) else {
        panic!("the scene is {:?}", state(&app, missing));
    };
    assert!(matches!(&*error, SceneError::FromPack { .. }), "{error:?}");
    assert_eq!(names(&mut app), ["Mine", "Title"]);
    assert!(state(&app, menu).is_loaded());

    // The flag of the fifth unit has this id.
    let other = app.world_mut().spawn(Name::new("Other"));
    let mut ids = app.world_mut().resource_mut::<EntityIdMap>();
    ids.insert(id(27), other);
    let level = change_to(&mut app, CAMP);
    assert_eq!(
        until_more(&mut app, 3),
        camp_and(1, &["Mine", "Other", "Title"])
    );
    let SceneState::Failed(error) = until_settled(&mut app, level) else {
        panic!("the camp is {:?}", state(&app, level));
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    for _ in 0..5 {
        assert_eq!(names(&mut app), ["Mine", "Other", "Title"]);
        assert!(state(&app, menu).is_loaded());
        assert_eq!(ambient_light(&app), None);
        app.update();
    }
}

/// Criterion 8: the new scene cannot have an entity with the id of an entity of a loaded
/// scene, because the two are in the world together for a time. A change to the scene
/// that is loaded fails and leaves it whole. `Scenes::change_to` does that change.
#[test]
fn req_scene_045_a_change_to_a_scene_with_an_id_of_a_loaded_scene_fails() {
    let (mut app, _) = game(Duration::ZERO);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let camp = scenes.load(SceneSource::File(CAMP.into()));
    app.update();
    assert_eq!(names(&mut app), after_units(5));

    let again = change_to(&mut app, CAMP);

    let SceneState::Failed(error) = until_settled(&mut app, again) else {
        panic!("the camp is {:?}", state(&app, again));
    };
    assert!(
        matches!(&*error, SceneError::IdInWorld { entity, .. } if *entity == id(21)),
        "{error:?}"
    );
    assert_eq!(names(&mut app), after_units(5));
    assert!(state(&app, camp).is_loaded());

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let whole = scenes.change_to(SceneSource::File(CAMP.into()));
    app.update();
    assert!(state(&app, whole).is_loaded());
    assert!(matches!(state(&app, camp), SceneState::Removed));
    assert_eq!(names(&mut app), after_units(5));
}

/// Criterion 9: a change that is removed while it loads leaves the scenes that are there:
/// its units that appeared are removed, and the menu is whole and loaded.
#[test]
fn req_scene_045_a_change_that_is_removed_while_it_loads_leaves_the_old_scene() {
    let (mut app, _) = game(Duration::ZERO);
    let menu = with_the_menu(&mut app);
    let level = change_to(&mut app, CAMP);
    assert_eq!(until_more(&mut app, 2), camp_and(1, &["Mine", "Title"]));
    app.update();
    assert_eq!(names(&mut app), camp_and(2, &["Mine", "Title"]));

    app.world_mut().resource_mut::<Scenes>().remove(level);

    for _ in 0..10 {
        app.update();
        assert_eq!(names(&mut app), ["Mine", "Title"]);
        assert!(matches!(state(&app, level), SceneState::Removed));
        assert!(state(&app, menu).is_loaded());
    }
}

/// Criterion 10: a scene from a document, and every scene of a game without a pack, has
/// no thread. The change is then done in one frame, as `Scenes::change_to` does it.
#[test]
fn req_scene_045_a_change_without_a_thread_is_done_in_one_frame() {
    let hut = || SceneSource::Document(scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]));
    let (with_pack, _) = game(Duration::ZERO);
    let without_pack = Game::new()
        .resource(WorldLoadSettings {
            budget: Duration::ZERO,
            ..DISTANCES
        })
        .into_app();
    let is_changed_in_one_frame = |mut app: App| {
        let old = scene("Old", vec![point(71, "Old", 0.0, 0.0)]);
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        let old = scenes.load(SceneSource::Document(old));
        app.update();
        assert_eq!(names(&mut app), ["Old"]);
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        let request = scenes.change_to_in_background(hut());
        app.update();
        assert!(state(&app, request).is_loaded());
        assert!(matches!(state(&app, old), SceneState::Removed));
        assert_eq!(names(&mut app), ["Hut"]);
    };
    is_changed_in_one_frame(with_pack);
    is_changed_in_one_frame(without_pack);
}

/// Criterion 11: a scene that is loaded in the background and is not a change removes
/// nothing, with the thread and without it. The scenes that were there are next to it.
#[test]
fn req_scene_045_a_load_in_the_background_is_not_a_change() {
    let (mut app, _) = game(Duration::ZERO);
    let menu = with_the_menu(&mut app);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let level = scenes.load_in_background(SceneSource::File(CAMP.into()));
    assert!(until_settled(&mut app, level).is_loaded());
    assert_eq!(names(&mut app), camp_and(5, &["Mine", "Title"]));
    assert!(state(&app, menu).is_loaded());

    let hut = scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let hut = scenes.load_in_background(SceneSource::Document(hut));
    app.update();
    assert!(state(&app, hut).is_loaded());
    assert_eq!(names(&mut app), camp_and(5, &["Hut", "Mine", "Title"]));
    let scenes = app.world().resource::<Scenes>();
    assert_eq!(scenes.loaded(), [menu, level, hut]);
}
