//! A game in the editor's Viewport says what the editor needs to draw its tools over its
//! frames: the view of the camera of each frame, where the entities that the editor watches
//! are drawn, and on request where every entity with a mesh or a sprite is (REQ-CORE-027,
//! ADR-0130).

use glam::{Mat4, Vec3};
use uuid::Uuid;
use vibe_core::App;
use vibe_renderer::{Mesh, MeshShadow};
use vibe_scene::{EntityIdMap, SceneBuilderExt, SceneDocument};

use super::edit_tests::{playing, step, yard};
use super::play::{run_with, Player};
use super::sight::frame_view;
use super::tests::{accept, cube_scene, next};
use super::*;
use crate::render::ScreenSize;

/// The yard with a camera, and a handle under the crate that the crate carries.
fn yard_with_camera() -> (SceneDocument, Uuid) {
    let mut scene = yard();
    scene
        .spawn("Camera")
        .position_vec(Vec3::new(0.0, 2.0, 8.0))
        .looking_at(Vec3::ZERO)
        .camera_perspective(60.0)
        .build();
    let crate_id = scene.entities[1].id;
    let handle = scene
        .spawn("Handle")
        .position(0.0, 0.5, 0.0)
        .parent(crate_id)
        .build();
    (scene, handle)
}

/// The game of `scene` in the Viewport, past its first frame, as if a picture of 64 by 48
/// pixels had been drawn.
fn in_viewport(scene: &SceneDocument) -> (App, Player) {
    let (mut app, player) = playing(scene);
    let frames = Box::new(FileFrameSender::default());
    app.insert_resource(PlayInEditor::new(frames));
    app.insert_resource(ScreenSize {
        width: 64,
        height: 48,
    });
    (app, player)
}

/// The world matrix of the entity of `id`.
fn global(app: &App, id: Uuid) -> Mat4 {
    let entity = app.world().resource::<EntityIdMap>().get_entity(id);
    let entity = entity.expect("spawned");
    let global = app.world().get::<vibe_core::GlobalTransform>(entity);
    global.expect("a world transform").matrix()
}

#[test]
fn req_core_027_a_frame_says_where_the_watched_entities_are_drawn() {
    let (scene, handle) = yard_with_camera();
    let crate_id = scene.entities[1].id;
    let (mut app, mut player) = in_viewport(&scene);
    for _ in 0..20 {
        step(&mut app, &mut player);
    }
    let gone = Uuid::from_u128(7);
    let view = frame_view(app.world_mut(), &[crate_id, handle, gone]);

    let [fallen, held] = view.places.as_slice() else {
        panic!("the crate and the handle, not an id the game lacks: {view:?}");
    };
    assert_eq!(fallen.id, crate_id);
    let height = fallen.place.w_axis.y;
    assert!(
        height < 5.0,
        "physics moved the crate down from 5 m: {height}"
    );
    assert_eq!(fallen.place, global(&app, crate_id));
    assert_eq!(fallen.parent, Mat4::IDENTITY);
    assert_eq!(held.id, handle);
    assert_eq!(
        held.parent, fallen.place,
        "the handle's parent is the crate"
    );
    assert!((held.place.w_axis.y - height - 0.5).abs() < 1e-4);
}

#[test]
fn req_core_027_a_frame_says_the_view_of_the_camera_that_drew_it() {
    let (scene, _) = yard_with_camera();
    let (mut app, _) = in_viewport(&scene);
    let view = frame_view(app.world_mut(), &[]);
    let camera = view.camera.expect("the camera of the scene is active");
    assert_eq!(camera.size(), glam::Vec2::new(64.0, 48.0));
    assert!(camera.position().distance(Vec3::new(0.0, 2.0, 8.0)) < 1e-4);
    let middle = camera.point_of(Vec3::ZERO).expect("in front of the camera");
    assert!(
        middle.distance(glam::Vec2::new(32.0, 24.0)) < 1e-3,
        "{middle}"
    );

    let (mut without, _) = in_viewport(&yard());
    let view = frame_view(without.world_mut(), &[]);
    assert_eq!(view.camera, None, "no camera of the game is active");
}

#[test]
fn req_core_027_the_editor_chooses_what_is_watched_and_asks_for_every_place() {
    let (scene, handle) = yard_with_camera();
    let (lamp, crate_id) = (scene.entities[0].id, scene.entities[1].id);
    let (mut app, mut player) = in_viewport(&scene);

    player.apply(app.world_mut(), ToGame::Watch(vec![lamp, handle]));
    let watched = app.world().resource::<PlayInEditor>().watched().to_vec();
    assert_eq!(watched, [lamp, handle]);
    player.apply(app.world_mut(), ToGame::Watch(Vec::new()));
    assert!(app.world().resource::<PlayInEditor>().watched().is_empty());

    player.apply(app.world_mut(), ToGame::AskPlaces);
    let outbox = std::mem::take(&mut app.world_mut().resource_mut::<PlayInEditor>().outbox);
    let [ToEditor::Places(places)] = outbox.as_slice() else {
        panic!("the places, at once: {outbox:?}");
    };
    // Only the crate has a mesh: not the lamp, the camera or the handle.
    assert_eq!(places, &[(crate_id, global(&app, crate_id))]);
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_a_game_says_no_place_for_a_mesh_that_only_casts() {
    let (scene, _) = yard_with_camera();
    let crate_id = scene.entities[1].id;
    let (mut app, mut player) = in_viewport(&scene);
    let entity = app.world().resource::<EntityIdMap>().get_entity(crate_id);
    let entity = entity.expect("spawned");
    for (shadow, drawn) in [
        (MeshShadow::None, true),
        (MeshShadow::Only, false),
        (MeshShadow::Casts, true),
    ] {
        let world = app.world_mut();
        world.get_mut::<Mesh>(entity).expect("a mesh").shadow = shadow;
        player.apply(world, ToGame::AskPlaces);
        let outbox = std::mem::take(&mut world.resource_mut::<PlayInEditor>().outbox);
        let [ToEditor::Places(places)] = outbox.as_slice() else {
            panic!("the places, at once: {outbox:?}");
        };
        let said = places.iter().any(|(id, _)| *id == crate_id);
        assert_eq!(said, drawn, "{shadow:?}");
    }
}

#[test]
fn req_core_027_the_messages_are_lines_of_json_and_a_game_of_version_5_is_refused() {
    let id = Uuid::from_u128(1);
    let watch = serde_json::to_string(&ToGame::Watch(vec![id])).expect("written");
    assert_eq!(
        watch,
        r#"{"Watch":["00000000-0000-0000-0000-000000000001"]}"#
    );
    let ask = serde_json::to_string(&ToGame::AskPlaces).expect("written");
    assert_eq!(ask, r#""AskPlaces""#);
    let places = ToEditor::Places(vec![(id, Mat4::IDENTITY)]);
    let text = serde_json::to_string(&places).expect("written");
    assert_eq!(
        serde_json::from_str::<ToEditor>(&text).expect("read"),
        places
    );

    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    const { assert!(CHANNEL_VERSION > 7) };
    let old = ToEditor::Hello { version: 7, key };
    let refused = listener.check_hello(&old).expect_err("refused");
    assert!(refused.contains("version 7"), "{refused}");
}

/// The editor's end of the test below: watches the cube and gives back each frame; returns
/// the view of the first frame that has the cube's place.
fn watch_as_editor(listener: &GameListener, cube: Uuid) -> FrameView {
    let mut editor = accept(listener);
    listener.check_hello(&next(&editor)).expect("the hello");
    editor.send(&ToGame::Watch(vec![cube])).expect("sent");
    let size = ToGame::Size {
        width: 64,
        height: 48,
        scale: 2.0,
    };
    editor.send(&size).expect("sent");
    loop {
        match next(&editor) {
            ToEditor::Frame {
                set, slot, view, ..
            } => {
                editor.send(&ToGame::Taken { set, slot }).expect("sent");
                if !view.places.is_empty() {
                    return view;
                }
            }
            ToEditor::Frames(_) | ToEditor::Cursor { .. } => {}
            other => panic!("not a message of this test: {other:?}"),
        }
    }
}

#[test]
fn req_core_027_the_game_sends_the_view_with_each_frame_that_it_draws() {
    if crate::render::test_gpu::headless(1, 1).is_none() {
        return;
    }
    let scene = cube_scene();
    let cube = scene.entities[2].id;
    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let editor = std::thread::spawn(move || watch_as_editor(&listener, cube));

    let app = crate::Game::new().scene_document(scene).into_app();
    let link = Link::connect(&variable).expect("the game connects");
    run_with(app, link, Box::new(FileFrameSender::default()));

    let view = editor.join().expect("the editor's end passed");
    let camera = view.camera.expect("the camera of the frame");
    assert_eq!(camera.size(), glam::Vec2::new(64.0, 48.0));
    assert_eq!(view.places[0].id, cube);
    let centre = camera.point_of(view.places[0].place.w_axis.truncate());
    let centre = centre.expect("the cube is in front of the camera");
    assert!(
        centre.distance(glam::Vec2::new(32.0, 24.0)) < 1e-3,
        "{centre}"
    );
}

#[test]
fn req_core_027_a_body_that_edits_hold_in_place_does_not_gather_speed() {
    let scene = yard();
    let crate_id = scene.entities[1].id;
    let (mut app, mut player) = playing(&scene);
    // So that the speed of the body can be read.
    let body = app.world().resource::<EntityIdMap>().get_entity(crate_id);
    let body = body.expect("spawned");
    app.world_mut()
        .insert(body, vibe_physics::Velocity::default());
    for _ in 0..20 {
        step(&mut app, &mut player);
    }
    let held = vibe_core::Transform::from_xyz(0.0, 5.0, 0.0);
    for _ in 0..30 {
        let before: vibe_core::Transform = super::edit_tests::component(&app, crate_id);
        let edit = vibe_scene::SceneEdit {
            scene: scene.id,
            changed: vibe_scene::EntityEdit::of_transform(crate_id, &before, &held)
                .into_iter()
                .collect(),
            ..vibe_scene::SceneEdit::default()
        };
        player.apply(app.world_mut(), ToGame::Edit(edit));
        step(&mut app, &mut player);
    }
    let speed: vibe_physics::Velocity = super::edit_tests::component(&app, crate_id);
    // One step of gravity at most, not the half second that the edits held it.
    assert!(speed.linear.length() < 0.5, "{speed:?}");
    let place: vibe_core::Transform = super::edit_tests::component(&app, crate_id);
    assert!((place.position.y - 5.0).abs() < 0.05, "{place:?}");
}

mod camera;
