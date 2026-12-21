//! A change of scene in the background waits for the assets of its entities, a later change
//! that is ready first stays alone, and a clash that comes just before the handover leaves
//! the old scene (REQ-SCENE-045, criteria 4, 6, 7 and 8, as ADR-0166 amends them).
//!
//! The games read files from memory; a picture is held in the state loading until the test
//! gives its data (`asset_files::slow_picture`).

mod asset_files;

use asset_files::{app, arrive, slow_picture, Files};
use serde_json::json;
use uuid::Uuid;
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::Without;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument, SceneError};
use vibe_engine::{FrameTrace, TraceEvent};

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

/// A scene of named cubes, each with a picture by name, or none.
fn scene(name: &str, entities: &[(u128, &str, Option<&str>)]) -> SceneSource {
    let mut scene = SceneDocument::new(name);
    scene.id = id(9000 + entities[0].0);
    for (number, named, picture) in entities {
        let mut entity = EntityData::with_id(id(*number), *named);
        let cube = json!({ "source": { "Primitive": "Cube" } });
        entity = entity.with_component("Mesh", ComponentData::from(cube));
        if let Some(picture) = picture {
            let material = json!({ "base_color_texture": picture });
            entity = entity.with_component("Material", ComponentData::from(material));
        }
        scene.entities.push(entity);
    }
    SceneSource::Document(scene)
}

fn state(app: &App, request: SceneRequest) -> SceneState {
    app.world().resource::<Scenes>().state(request)
}

/// The names of the entities that play, sorted: not staged for a change.
fn names(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Name, Without<Staged>>();
    let mut names: Vec<String> = query.iter(world).map(|name| name.0.clone()).collect();
    names.sort();
    names
}

/// Runs frames, with time for the thread, while `go_on` holds; at most a few seconds.
fn frames_while(app: &mut App, mut go_on: impl FnMut(&mut App) -> bool) {
    for _ in 0..5000 {
        if !go_on(app) {
            return;
        }
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("it went on too long");
}

/// A game with the scene `Old` loaded, and a picture that is slow.
fn with_old_scene() -> (App, Handle<EncodedImage>) {
    let mut app = app(&Files::good());
    let slow = slow_picture(&mut app, "textures/slow.png");
    let old = scene("Old", &[(1, "Old", None)]);
    app.world_mut().resource_mut::<Scenes>().load(old);
    app.update();
    assert_eq!(names(&mut app), ["Old"]);
    (app, slow)
}

fn on_its_way(state: SceneState) -> bool {
    matches!(state, SceneState::Waiting | SceneState::Loading)
}

fn change(app: &mut App, to: SceneSource) -> SceneRequest {
    app.world_mut()
        .resource_mut::<Scenes>()
        .change_to_in_background(to)
}

/// Criterion 4: the change stays loading, and the old scene plays alone, while an entity of
/// the change waits for its picture; once the picture is in, the change is handed over.
#[test]
fn req_scene_045_a_change_waits_for_the_assets_of_its_entities() {
    let (mut app, slow) = with_old_scene();
    let to = scene(
        "Hut",
        &[(2, "Hut", Some("textures/slow.png")), (3, "Stool", None)],
    );
    let hut = change(&mut app, to);
    let staged = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&Staged>().iter(world).count()
    };
    frames_while(&mut app, |app| staged(app) < 2);
    for _ in 0..30 {
        app.update();
        assert!(state(&app, hut).is_loading(), "{:?}", state(&app, hut));
        assert_eq!(names(&mut app), ["Old"]);
    }
    arrive(&mut app, slow);
    frames_while(&mut app, |app| on_its_way(state(app, hut)));
    assert!(state(&app, hut).is_loaded());
    assert_eq!(names(&mut app), ["Hut", "Stool"]);
}

/// Criteria 5 and 6: of two changes, the one asked for last stays, also when the first one
/// waits for a picture and the second is handed over first.
#[test]
fn req_scene_045_a_later_change_that_is_ready_first_stays_alone() {
    let (mut app, slow) = with_old_scene();
    let first = change(
        &mut app,
        scene("Slow", &[(2, "Slow", Some("textures/slow.png"))]),
    );
    let second = change(&mut app, scene("Quick", &[(3, "Quick", None)]));
    frames_while(&mut app, |app| on_its_way(state(app, second)));
    assert!(state(&app, second).is_loaded(), "{:?}", state(&app, second));
    assert!(
        matches!(state(&app, first), SceneState::Removed),
        "{:?}",
        state(&app, first)
    );
    arrive(&mut app, slow);
    for _ in 0..30 {
        app.update();
        assert_eq!(names(&mut app), ["Quick"]);
    }
    assert_eq!(app.world().resource::<Scenes>().loaded(), [second]);
}

/// Criteria 7 and 8: an entity with an id of the change that comes in the frame of the
/// handover, before it, fails the change, and the old scene stays whole and loaded.
#[test]
fn req_scene_045_a_clash_at_the_handover_leaves_the_old_scene() {
    let (mut app, slow) = with_old_scene();
    app.insert_resource(FrameTrace::default());
    let hut = change(
        &mut app,
        scene("Hut", &[(2, "Hut", Some("textures/slow.png"))]),
    );
    frames_while(&mut app, |app| {
        let world = app.world_mut();
        world.query::<&Staged>().iter(world).count() == 0
    });
    arrive(&mut app, slow);
    let turned_on = |app: &App| {
        let trace = app.world().resource::<FrameTrace>();
        let mut events = trace.records().iter().flat_map(|record| &record.events);
        events.any(|event| *event == TraceEvent::AssetsReady(hut))
    };
    frames_while(&mut app, |app| !turned_on(app));
    // In the next frame, before the handover, a scene with the id of the Hut is loaded.
    let other = scene("Other", &[(2, "Other", None)]);
    app.world_mut().resource_mut::<Scenes>().load(other);
    app.update();
    let SceneState::Failed(error) = state(&app, hut) else {
        panic!("the change is {:?}", state(&app, hut));
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    assert_eq!(names(&mut app), ["Old", "Other"]);
}
