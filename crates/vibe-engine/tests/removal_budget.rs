//! Gradual removal and the shared frame budget (REQ-SCENE-054).

mod town_pack;

use std::time::Duration;

use town_pack::camp::{self, CAMP};
use town_pack::harbour::{self, HARBOUR, TIDE_IN, TIDE_OUT};
use town_pack::yard::{self, AT_ONCE, WALLS, YARD};
use town_pack::{id, load_point, move_to, named, names, open, run, MENU};
use vibe_engine::core::{App, Parent};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneSpawner};

fn budget(app: &mut App, time: Duration) {
    app.world_mut().resource_mut::<WorldLoadSettings>().budget = time;
}

fn close(app: &mut App, request: WorldRequest) {
    app.world_mut().resource_mut::<Worlds>().close(request);
}

fn file(name: &str) -> SceneSource {
    SceneSource::File(name.into())
}

fn gradual(app: &mut App, request: SceneRequest) -> bool {
    app.world_mut()
        .resource_mut::<Scenes>()
        .remove_gradually(request)
}

fn loaded_camp(app: &mut App) -> SceneRequest {
    let request = app.world_mut().resource_mut::<Scenes>().load(file(CAMP));
    assert!(!gradual(app, request));
    app.update();
    assert!(camp::state(app, request).is_loaded());
    request
}

// Criteria 1, 2, 4–7. The five original units go in reverse order.
#[test]
fn req_scene_054_the_world_waits_only_if_the_point_returns() {
    let (mut app, gate) = yard::game(Duration::ZERO);
    let point = load_point(&mut app, 3.0, 3.0);
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    let CellState::Loaded(handle) = yard::cell_state(&app, yard) else {
        panic!("no cell")
    };
    let original = named(&mut app, "One");
    let before = gate.reads().len();
    move_to(&mut app, point, 40.0, 3.0);
    for left in (0..5).rev() {
        if left == 2 {
            move_to(&mut app, point, 3.0, 3.0);
        }
        app.update();
        assert_eq!(names(&mut app), yard::after_units(left));
        assert_eq!(yard::is_ready(&app, yard), left > 2);
        let spawn = SceneSpawner::entities(app.world(), handle);
        let ids = app.world().resource::<EntityIdMap>();
        assert_eq!(ids.get_entity(id(11)).is_some(), left > 0);
        assert!(ids.get_entity(id(15)).is_none());
        if left == 0 {
            assert!(matches!(yard::cell_state(&app, yard), CellState::NotLoaded));
            assert!(spawn.is_err());
        } else {
            assert!(matches!(yard::cell_state(&app, yard), CellState::Removing));
            assert_eq!(
                spawn.expect("spawn").len(),
                yard::after_units(left).len() - WALLS.len()
            );
        }
        assert_eq!(gate.reads().len(), before);
    }
    run(&mut app, &[yard]);
    assert_eq!(gate.reads().len(), before + 1);
    assert_ne!(named(&mut app, "One"), original);
}

#[test]
fn req_scene_054_the_margin_does_not_restart_a_read() {
    let (mut app, gate) = yard::game(Duration::ZERO);
    let point = load_point(&mut app, 3.0, 3.0);
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    let count = gate.reads().len();
    move_to(&mut app, point, 40.0, 3.0);
    app.update();
    move_to(&mut app, point, 3.0, 3.0);
    app.update();
    assert!(!yard::is_ready(&app, yard));
    move_to(&mut app, point, 17.0, 3.0);
    budget(&mut app, AT_ONCE);
    app.update();
    app.update();
    assert_eq!(names(&mut app), WALLS);
    assert!(yard::is_ready(&app, yard));
    assert_eq!(gate.reads().len(), count);
}

// Criteria 8–9. Even with enough time left to finish closing, the read waits.
#[test]
fn req_scene_054_close_before_reopening() {
    for allowance in [Duration::ZERO, AT_ONCE] {
        let (mut app, gate) = yard::game(allowance);
        load_point(&mut app, 3.0, 3.0);
        let yard = open(&mut app, YARD);
        run(&mut app, &[yard]);
        let old = named(&mut app, "Wall A");
        let before = gate.reads().len();
        close(&mut app, yard);
        let next = open(&mut app, "./worlds/yard.vscene");
        let cancel = open(&mut app, YARD);
        close(&mut app, cancel);
        let turns = if allowance.is_zero() { 8 } else { 1 };
        for left in (0..turns).rev() {
            app.update();
            let worlds = app.world().resource::<Worlds>();
            assert!(matches!(worlds.state(cancel), WorldState::Closed));
            assert!(matches!(worlds.state(next), WorldState::Waiting));
            assert_eq!(matches!(worlds.state(yard), WorldState::Closing), left != 0);
            assert!(!worlds.is_ready(yard));
            assert!(worlds.cells(yard).is_empty());
            assert!(worlds.layer(yard, "").is_err());
            assert!(app
                .world_mut()
                .resource_mut::<Worlds>()
                .retry_cell(yard, yard::THE_CELL, None)
                .is_err());
            assert_eq!(gate.reads().len(), before);
            if left >= 3 {
                assert_eq!(names(&mut app), yard::after_units(left - 3));
            } else {
                assert_eq!(names(&mut app), WALLS[..left]);
            }
        }
        assert!(matches!(yard::state(&app, yard), WorldState::Closed));
        run(&mut app, &[next]);
        assert_ne!(named(&mut app, "Wall A"), old);
        assert_eq!(gate.reads().len(), before + 3);
    }
}

#[test]
fn req_scene_054_layer_off_finishes_its_removal_and_can_load_fresh() {
    let mut app = town_pack::game_with(&harbour::pack(), town_pack::DISTANCES);
    let point = load_point(&mut app, 5.0, 5.0);
    let world = app
        .world_mut()
        .resource_mut::<Worlds>()
        .open_with_layers(HARBOUR, [TIDE_IN, TIDE_OUT]);
    run(&mut app, &[world]);
    let ship = named(&mut app, "Ship");
    budget(&mut app, Duration::ZERO);
    move_to(&mut app, point, 60.0, 5.0);
    app.update();
    assert!(yard::is_ready(&app, world));
    assert!(harbour::layer(&app, world, TIDE_IN).is_loaded());
    move_to(&mut app, point, 5.0, 5.0);
    app.update();
    assert_eq!(harbour::layer(&app, world, TIDE_IN), LayerState::Loading);
    assert_eq!(harbour::layer(&app, world, TIDE_OUT), LayerState::Loading);
    harbour::turn_off(&mut app, world, TIDE_OUT);
    app.update();
    assert!(!names(&mut app).contains(&String::from("Wreck")));
    harbour::turn_on(&mut app, world, TIDE_OUT);
    run(&mut app, &[world]);
    assert_ne!(named(&mut app, "Ship"), ship);
    assert!(names(&mut app).contains(&String::from("Wreck")));
}

// Criteria 4, 5 and 10. Changing the live hierarchy does not change unit membership.
#[test]
fn req_scene_054_original_units_survive_reparenting() {
    for background in [false, true] {
        let (mut app, _) = camp::game(Duration::ZERO);
        let scene = if background {
            let scene = camp::load(&mut app);
            assert!(camp::until_settled(&mut app, scene).is_loaded());
            scene
        } else {
            loaded_camp(&mut app)
        };
        let SceneState::Loaded(handle) = camp::state(&app, scene) else {
            panic!("camp")
        };
        let flag = named(&mut app, "Flag");
        let fire = named(&mut app, "Fire");
        let pillow = named(&mut app, "Pillow");
        app.world_mut().despawn(pillow);
        app.world_mut().set_parent(fire, flag).expect("moved root");
        let foreign = app.world_mut().spawn(Parent(flag));
        assert!(gradual(&mut app, scene));
        assert!(!gradual(&mut app, scene));
        for left in (0..5).rev() {
            app.update();
            let mut expected = camp::after_units(left);
            expected.retain(|name| name != "Pillow");
            assert_eq!(names(&mut app), expected);
            assert!(app.world().resource::<Scenes>().loaded().is_empty());
            assert!(app.world().contains(foreign));
            assert!(app.world().get::<Parent>(foreign).is_none());
            assert!(app.world().get::<Parent>(fire).is_none());
            let state = camp::state(&app, scene);
            assert_eq!(matches!(state, SceneState::Removing(_)), left > 0);
            let remaining = SceneSpawner::entities(app.world(), handle);
            assert_eq!(remaining.is_ok(), left > 0);
            assert!(!gradual(&mut app, scene));
        }
    }
}

#[test]
fn req_scene_054_only_a_loaded_packed_scene_accepts_one_request() {
    let (mut app, _) = camp::game(Duration::ZERO);
    let doc = SceneSource::Document(town_pack::scene("nothing", vec![]));
    let text = app.world_mut().resource_mut::<Scenes>().load(doc);
    app.update();
    assert!(camp::state(&app, text).is_loaded());
    assert!(!gradual(&mut app, text));
    let scene = loaded_camp(&mut app);
    app.world_mut().resource_mut::<Scenes>().remove(scene);
    assert!(!gradual(&mut app, scene));
    let again = loaded_camp(&mut app);
    assert!(gradual(&mut app, again));
    app.update();
    app.world_mut().resource_mut::<Scenes>().remove(again);
    let fresh = loaded_camp(&mut app);
    app.update();
    assert!(camp::state(&app, fresh).is_loaded());
    assert_eq!(names(&mut app), camp::after_units(5));
}

#[test]
fn req_scene_054_request_order_controls_reload_before_spending_the_budget() {
    for allowance in [Duration::ZERO, AT_ONCE] {
        let (mut app, gate) = camp::game(allowance);
        let scene = loaded_camp(&mut app);
        let before = gate.reads().len();
        assert!(gradual(&mut app, scene));
        for _ in 0..if allowance.is_zero() { 5 } else { 1 } {
            let requests = {
                let mut scenes = app.world_mut().resource_mut::<Scenes>();
                [
                    scenes.load(file(CAMP)),
                    scenes.load_in_background(file("./levels/camp.vscene")),
                    scenes.change_to_in_background(file(CAMP)),
                ]
            };
            app.update();
            check_refusals(&app, requests);
            assert_eq!(gate.reads().len(), before);
        }
        assert!(matches!(camp::state(&app, scene), SceneState::Removed));
        let next = camp::load(&mut app);
        assert!(camp::until_settled(&mut app, next).is_loaded());
        assert_eq!(names(&mut app), camp::after_units(5));
    }
}

#[test]
fn req_scene_054_a_successful_change_clears_the_rest_of_a_scene() {
    let (mut app, _) = camp::game(Duration::ZERO);
    let scene = loaded_camp(&mut app);
    assert!(gradual(&mut app, scene));
    let absent = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to(file("missing"));
    app.update();
    assert!(camp::state(&app, absent).is_failed());
    assert_eq!(names(&mut app), camp::after_units(4));
    let fresh = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to(file(CAMP));
    app.update();
    assert_eq!(names(&mut app), camp::after_units(5));
    assert!(matches!(camp::state(&app, scene), SceneState::Removed));
    assert!(gradual(&mut app, fresh));
    let next = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to_in_background(file(MENU));
    assert!(camp::until_settled(&mut app, next).is_loaded());
    assert_eq!(names(&mut app), ["Title"]);
    assert!(matches!(camp::state(&app, fresh), SceneState::Removed));
}

#[test]
fn req_scene_054_each_fixed_step_sees_the_remaining_colliders() {
    use vibe_engine::advanced::PhysicsWorld;
    use vibe_engine::core::{Clock, FixedTime};
    use vibe_engine::physics::{Collider, RigidBodyType};

    let (mut app, _) = yard::game(Duration::ZERO);
    let point = load_point(&mut app, 3.0, 3.0);
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    let CellState::Loaded(handle) = yard::cell_state(&app, yard) else {
        panic!("no cell")
    };
    let members = SceneSpawner::entities(app.world(), handle).expect("spawn");
    for &entity in &members {
        let body = (RigidBodyType::Static, Collider::cuboid(0.1, 0.1, 0.1));
        app.world_mut().insert(entity, body);
    }
    let step = app.world().resource::<FixedTime>().step();
    for count in [7, 6, 5, 2, 1, 0] {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
        let physics = app.world().resource::<PhysicsWorld>();
        for (index, entity) in members.iter().enumerate() {
            assert_eq!(physics.collider_handle(*entity).is_some(), index < count);
        }
        move_to(&mut app, point, 40.0, 3.0);
    }
}

// Older scene first, then both worlds in opening order despite reverse close order.
// Place every other turn while another background scene is ready.
#[test]
fn req_scene_054_alternate_and_keep_removal_order_across_frames() {
    use town_pack::{block, game_with, point, scene, sources, worlds, Pack, DISTANCES};

    let walls = |n, name| block(n, name, 0.0, 0.0, [100.0, 1.0, 1.0]);
    let a = scene("A", vec![walls(201, "wall1"), walls(202, "wall2")]);
    let b = scene("B", vec![walls(203, "wall3")]);
    let incoming = (300..310).map(|id| point(id, "new", 0.0, 0.0)).collect();
    let from = sources(vec![
        ("a", a),
        ("b", b),
        (CAMP, camp::camp()),
        ("in", scene("in", incoming)),
    ]);
    let pack = Pack::build(&[CAMP, "in"], worlds(&["a", "b"]), &from).expect("pack");
    let mut app = game_with(&pack, DISTANCES);
    let first = open(&mut app, "a");
    let second = open(&mut app, "b");
    run(&mut app, &[first, second]);
    let camp = loaded_camp(&mut app);
    budget(&mut app, Duration::ZERO);
    let incoming = app
        .world_mut()
        .resource_mut::<Scenes>()
        .load_in_background(file("in"));
    yard::until_more(&mut app, 12);
    close(&mut app, second);
    close(&mut app, first);
    assert!(gradual(&mut app, camp));
    for turn in 1usize..=16 {
        app.update();
        let removed = turn.div_ceil(2);
        let mut expected = camp::after_units(5usize.saturating_sub(removed));
        for (wall, last) in [("wall2", 6), ("wall1", 7), ("wall3", 8)] {
            if removed < last {
                expected.push(wall.to_owned());
            }
        }
        expected.extend(vec!["new".to_owned(); 1 + turn / 2]);
        expected.sort();
        assert_eq!(names(&mut app), expected, "turn {turn}");
    }
    assert!(camp::until_settled(&mut app, incoming).is_loaded());
}

#[test]
fn req_scene_054_empty_removal_takes_no_turn_and_only_live_ids_still_conflict() {
    use town_pack::{game_with, point, scene, sources, worlds, Pack, DISTANCES};

    let flag = scene("Flag", vec![point(27, "Other", 0.0, 0.0)]);
    let empty = scene("Empty", vec![]);
    let from = sources(vec![
        (CAMP, camp::camp()),
        ("empty", empty),
        ("other", flag),
    ]);
    let pack = Pack::build(&[CAMP, "empty", "other"], worlds(&[]), &from).expect("pack");
    let mut app = game_with(&pack, DISTANCES);
    let empty = app.world_mut().resource_mut::<Scenes>().load(file("empty"));
    let camp = loaded_camp(&mut app);
    budget(&mut app, Duration::ZERO);
    assert!(gradual(&mut app, empty));
    assert!(gradual(&mut app, camp));
    let other = app.world_mut().resource_mut::<Scenes>().load(file("other"));
    app.update();
    assert!(matches!(camp::state(&app, empty), SceneState::Removed));
    assert!(camp::state(&app, other).is_failed());
    assert_eq!(names(&mut app), camp::after_units(4));
    let fresh = app.world_mut().resource_mut::<Scenes>().load(file("other"));
    app.update();
    assert!(camp::state(&app, fresh).is_loaded());
    assert!(matches!(camp::state(&app, camp), SceneState::Removing(_)));
}

// Closing drains header order even if the remaining cells have no load points.
#[test]
fn req_scene_054_close_four_cells_then_their_parent() {
    use town_pack::{game_with, point, scene, sources, worlds, Pack, DISTANCES};

    let mut entities = vec![point(1, "parent", 0.0, 0.0)];
    for index in (0..4).rev() {
        let name = format!("child{index}");
        let child = town_pack::block(index + 2, &name, 5.0 + index as f32 * 25.0, 5.0, [1.0; 3]);
        entities.push(child.with_parent(id(1)));
    }
    let from = sources(vec![("four", scene("Four", entities))]);
    let pack = Pack::build(&[], worlds(&["four"]), &from).expect("pack");
    let settings = WorldLoadSettings {
        load_distance: 100.0,
        ..DISTANCES
    };
    let mut app = game_with(&pack, settings);
    let point = load_point(&mut app, 0.0, 0.0);
    let world = open(&mut app, "four");
    run(&mut app, &[world]);
    assert_eq!(town_pack::loaded(&app, world).len(), 4);
    let parent = named(&mut app, "parent");
    budget(&mut app, Duration::ZERO);
    app.world_mut().despawn(point);
    close(&mut app, world);
    for first in 1..=4 {
        app.update();
        assert!(app.world().contains(parent));
        assert_eq!(names(&mut app).len(), 5 - first);
        for n in first..4 {
            let child = named(&mut app, &format!("child{n}"));
            assert_eq!(app.world().get::<Parent>(child).map(|p| p.0), Some(parent));
        }
    }
    app.update();
    assert!(matches!(yard::state(&app, world), WorldState::Closed));
    assert!(!app.world().contains(parent));
}

fn check_refusals(app: &App, requests: [SceneRequest; 3]) {
    for request in requests {
        let SceneState::Failed(error) = camp::state(app, request) else {
            panic!("accepted")
        };
        assert!(error.to_string().contains("being removed"));
    }
}

#[test]
fn req_scene_054_failed_immediate_spawn_restores_the_draining_ids() {
    let (mut app, _) = camp::game(Duration::ZERO);
    let camp = loaded_camp(&mut app);
    let fire = named(&mut app, "Fire");
    let other = app.world_mut().spawn_empty();
    app.world_mut()
        .resource_mut::<EntityIdMap>()
        .insert(id(1), other);
    assert!(gradual(&mut app, camp));
    let menu = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to(file(MENU));
    app.update();
    assert!(camp::state(&app, menu).is_failed());
    assert!(matches!(camp::state(&app, camp), SceneState::Removing(_)));
    assert_eq!(names(&mut app), camp::after_units(4));
    let ids = app.world().resource::<EntityIdMap>();
    assert_eq!(ids.get_entity(id(21)), Some(fire));
    assert_eq!(ids.get_entity(id(1)), Some(other));
    assert!(ids.get_entity(id(27)).is_none());
}
