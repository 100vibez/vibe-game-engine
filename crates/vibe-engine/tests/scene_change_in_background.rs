//! A game changes to another scene without a long frame (REQ-SCENE-045): the new scene is
//! read in the background, staged inactive next to the scenes that are there, and takes
//! their place in one handover (ADR-0166).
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
use vibe_engine::ecs::{Entity, Without};
use vibe_engine::ecs::{Query, Res};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneError};
use vibe_engine::{FrameTrace, TraceEvent};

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

/// The names of the entities that play: active and not staged for a change, sorted.
fn shown(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Name), Without<Staged>>();
    let named: Vec<(Entity, String)> = query
        .iter(world)
        .map(|(entity, name)| (entity, name.0.clone()))
        .collect();
    let mut names: Vec<String> = named
        .into_iter()
        .filter(|(entity, _)| world.is_active(*entity))
        .map(|(_, name)| name)
        .collect();
    names.sort();
    names
}

/// How many entities are staged for a change.
fn staged(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query::<&Staged>().iter(world).count()
}

fn ambient_light(app: &App) -> Option<f32> {
    let light = app.world().get_resource::<AmbientLight>();
    light.map(|light| light.intensity)
}

/// Criteria 1, 2, 3 and 4 as ADR-0166 amends them: frames go on while the new scene is
/// read, and the scene that is there plays alone. With a budget of zero one unit of the new
/// scene is staged in a frame, inactive and marked. Then its roots turn on at a frame
/// boundary, and in the next frame the old scene is gone, the settings of the new one are
/// resources, and the request is loaded. What the game made stays.
#[test]
fn req_scene_045_the_new_scene_is_staged_until_one_handover() {
    let (mut app, gate) = game(Duration::ZERO);
    let menu = with_the_menu(&mut app);
    gate.set(true);
    let level = change_to(&mut app, CAMP);
    for _ in 0..20 {
        app.update();
        assert!(state(&app, level).is_loading());
        assert_eq!(staged(&mut app), 0);
    }
    gate.set(false);
    let (whole, mut counts) = (after_units(5).len(), Vec::new());
    let mut frames = 0;
    while !state(&app, level).is_loaded() {
        assert!(state(&app, level).is_loading(), "{:?}", state(&app, level));
        assert!(state(&app, menu).is_loaded());
        assert_eq!(
            shown(&mut app),
            ["Mine", "Title"],
            "the old scene plays alone"
        );
        assert_eq!(ambient_light(&app), None);
        let now = staged(&mut app);
        if now > 0 || counts.last().is_some_and(|last| *last > 0) {
            counts.push(now);
        } else {
            // The thread is still reading.
            std::thread::sleep(Duration::from_micros(200));
        }
        assert!(counts.len() < 100, "{counts:?}");
        frames += 1;
        assert!(frames < 50_000, "the camp is still read");
        app.update();
    }
    assert!(counts.len() >= 5, "a unit a frame: {counts:?}");
    assert!(
        counts.windows(2).all(|pair| pair[0] <= pair[1]),
        "{counts:?}"
    );
    assert_eq!(counts.last(), Some(&whole), "every unit was staged first");
    assert_eq!(shown(&mut app), camp_and(5, &["Mine"]));
    assert_eq!(staged(&mut app), 0);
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

fn look(names: Query<&Name, Without<Staged>>, seen: Res<Seen>) {
    let title = names.iter().any(|name| name.0 == "Title");
    let of_camp = names.iter().filter(|name| name.0 != "Title").count();
    seen.0.lock().expect("what was seen").push((title, of_camp));
}

/// Criterion 4: no system that leaves staged entities alone sees the new scene next to the
/// old one, and none sees a frame with neither. With a budget of zero and with a budget for everything at once.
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

/// Criterion 8 as ADR-0166 amends it: a change may carry the ids of the scenes that it
/// replaces. A change in the background to the scene that is loaded is a restart: the ids
/// are those of the new entities after the handover.
#[test]
fn req_scene_045_a_change_may_carry_the_ids_of_the_scenes_it_replaces() {
    let (mut app, _) = game(Duration::ZERO);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let camp = scenes.load(SceneSource::File(CAMP.into()));
    app.update();
    let before = app.world().resource::<EntityIdMap>().get_entity(id(21));
    let again = change_to(&mut app, CAMP);
    assert!(until_settled(&mut app, again).is_loaded());
    assert!(matches!(state(&app, camp), SceneState::Removed));
    assert_eq!(names(&mut app), after_units(5));
    let after = app.world().resource::<EntityIdMap>().get_entity(id(21));
    let after = after.expect("the id is live");
    assert_ne!(Some(after), before, "the id names the new entity");
    assert!(app.world().contains(after));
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

/// Criterion 10 as ADR-0166 amends it: a scene from a document, and every scene of a game
/// without a pack, is read on the thread too, and the change is staged as any other.
#[test]
fn req_scene_045_a_change_without_a_pack_is_read_on_the_thread() {
    let hut = || SceneSource::Document(scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]));
    let (with_pack, _) = game(Duration::ZERO);
    let without_pack = Game::new()
        .resource(WorldLoadSettings {
            budget: Duration::ZERO,
            ..DISTANCES
        })
        .into_app();
    let is_changed_in_the_background = |mut app: App| {
        let old = scene("Old", vec![point(71, "Old", 0.0, 0.0)]);
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        let old = scenes.load(SceneSource::Document(old));
        app.update();
        assert_eq!(names(&mut app), ["Old"]);
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        let request = scenes.change_to_in_background(hut());
        app.update();
        assert!(state(&app, request).is_loading());
        assert_eq!(shown(&mut app), ["Old"]);
        assert!(until_settled(&mut app, request).is_loaded());
        assert!(matches!(state(&app, old), SceneState::Removed));
        assert_eq!(names(&mut app), ["Hut"]);
    };
    is_changed_in_the_background(with_pack);
    is_changed_in_the_background(without_pack);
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
    assert!(until_settled(&mut app, hut).is_loaded());
    assert_eq!(names(&mut app), camp_and(5, &["Hut", "Mine", "Title"]));
    let scenes = app.world().resource::<Scenes>();
    assert_eq!(scenes.loaded(), [menu, level, hut]);
}

/// ADR-0166, decision 6: with `FrameTrace` a change notes, frame by frame, its request, its
/// read, its last unit, its assets and its handover, the handover one frame after the roots
/// were turned on. Without a window no picture is presented.
#[test]
fn req_scene_045_a_change_is_traced_frame_by_frame() {
    let mut app = Game::new().resource(FrameTrace::default()).into_app();
    let old = scene("Old", vec![point(71, "Old", 0.0, 0.0)]);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.load(SceneSource::Document(old));
    app.update();
    let hut = scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]);
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let request = scenes.change_to_in_background(SceneSource::Document(hut));
    assert!(until_settled(&mut app, request).is_loaded());
    let trace = app.world().resource::<FrameTrace>();
    let records = trace.records();
    let at = |event: TraceEvent| {
        let found = records.iter().find(|record| record.events.contains(&event));
        found
            .map(|record| record.frame)
            .expect("the event is traced")
    };
    let frames = [
        at(TraceEvent::Requested(request)),
        at(TraceEvent::Read(request)),
        at(TraceEvent::LastUnitPut(request)),
        at(TraceEvent::AssetsReady(request)),
        at(TraceEvent::HandedOver(request)),
    ];
    assert!(
        frames.windows(2).all(|pair| pair[0] <= pair[1]),
        "{frames:?}"
    );
    assert_eq!(frames[4], frames[3] + 1, "{frames:?}");
    assert!(records
        .windows(2)
        .all(|pair| pair[0].entry_ns < pair[1].entry_ns));
    let numbers: Vec<u64> = records.iter().map(|record| record.frame).collect();
    assert_eq!(numbers, (0..records.len() as u64).collect::<Vec<_>>());
    assert!(records
        .iter()
        .all(|record| record.before_present_ns.is_none()));
}
