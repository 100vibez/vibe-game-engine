//! The game in the editor's Viewport takes the edits of the scene value by value
//! (REQ-CORE-021, ADR-0120).

use glam::{Vec3, Vec4};
use serde_json::json;
use uuid::Uuid;
use vibe_core::{App, Clock, FixedTime, Transform};
use vibe_renderer::{Material, PointLight};
use vibe_scene::{
    EntityEdit, EntityIdMap, RigidBodyType, SceneBuilderExt, SceneDocument, SceneEdit,
};

use super::play::Player;
use super::tests::{connected, next};
use super::*;

/// A lamp, and a crate with a body that falls.
pub(super) fn yard() -> SceneDocument {
    let mut scene = SceneDocument::new("Yard");
    scene
        .spawn("Lamp")
        .position(0.0, 3.0, 0.0)
        .component("PointLight", &PointLight::new(Vec3::ONE, 10.0))
        .build();
    scene
        .spawn("Crate")
        .position(0.0, 5.0, 0.0)
        .mesh_cube()
        .material(Material::default())
        .rigid_body(RigidBodyType::Dynamic)
        .collider_box(0.5, 0.5, 0.5)
        .build();
    scene
}

/// The game of the yard, past its first frame.
pub(super) fn playing(scene: &SceneDocument) -> (App, Player) {
    let mut app = crate::Game::new().scene_document(scene.clone()).into_app();
    let mut player = Player::default();
    player.update(&mut app);
    (app, player)
}

/// Runs a frame of the game that steps physics once.
pub(super) fn step(app: &mut App, player: &mut Player) {
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    player.update(app);
}

/// A component of the entity of the scene entity `id`.
pub(super) fn component<T: vibe_core::ecs::Component + Clone>(app: &App, id: Uuid) -> T {
    let ids = app.world().resource::<EntityIdMap>();
    let entity = ids.get_entity(id).expect("spawned");
    app.world().get::<T>(entity).expect("the component").clone()
}

/// The edit that changes `field` of the component `name` of the `index`th entity.
fn edit_of(
    scene: &SceneDocument,
    index: usize,
    name: &str,
    field: &str,
    value: serde_json::Value,
) -> SceneEdit {
    let mut after = scene.clone();
    let component = after.entities[index]
        .components
        .get_mut(name)
        .expect("the component");
    component.set(field, value);
    SceneEdit::between(scene, &after)
}

#[test]
fn req_core_021_a_change_of_a_light_reaches_the_world_of_the_game() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let edit = edit_of(&scene, 0, "PointLight", "intensity", json!(0.25));

    player.apply(app.world_mut(), ToGame::Edit(edit));
    player.update(&mut app);

    let light: PointLight = component(&app, scene.entities[0].id);
    assert_eq!((light.intensity, light.range), (0.25, 10.0));
}

#[test]
fn req_core_021_an_edit_before_the_first_frame_waits_for_the_scene() {
    let scene = yard();
    let mut app = crate::Game::new().scene_document(scene.clone()).into_app();
    let mut player = Player::default();
    let edit = edit_of(&scene, 0, "PointLight", "intensity", json!(2.0));

    player.apply(app.world_mut(), ToGame::Edit(edit));
    player.update(&mut app);

    let light: PointLight = component(&app, scene.entities[0].id);
    assert_eq!(light.intensity, 2.0);
}

#[test]
fn req_core_021_each_frame_of_a_drag_moves_the_entity() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let lamp = scene.entities[0].id;
    for x in 1..=3 {
        let before = Transform::from_xyz(x as f32 - 1.0, 3.0, 0.0);
        let after = Transform::from_xyz(x as f32, 3.0, 0.0);
        let moved = EntityEdit::of_transform(lamp, &before, &after).expect("a move");
        let edit = SceneEdit {
            scene: scene.id,
            changed: vec![moved],
            ..SceneEdit::default()
        };
        player.apply(app.world_mut(), ToGame::Edit(edit));
        player.update(&mut app);
        let place: Transform = component(&app, lamp);
        assert_eq!(place.position, Vec3::new(x as f32, 3.0, 0.0), "frame {x}");
    }
}

#[test]
fn req_core_021_a_body_that_physics_moved_keeps_its_place_when_its_colour_changes() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let body = scene.entities[1].id;
    for _ in 0..30 {
        step(&mut app, &mut player);
    }
    let fallen: Transform = component(&app, body);
    assert!(fallen.position.y < 4.0, "it fell: {:?}", fallen.position);
    let red = json!([1.0, 0.0, 0.0, 1.0]);

    let edit = edit_of(&scene, 1, "Material", "base_color", red);
    assert_eq!(edit.changed[0].position, None, "only the colour is sent");
    player.apply(app.world_mut(), ToGame::Edit(edit));
    step(&mut app, &mut player);

    let after: Transform = component(&app, body);
    let material: Material = component(&app, body);
    assert_eq!(material.base_color, Vec4::new(1.0, 0.0, 0.0, 1.0));
    assert!(
        after.position.y <= fallen.position.y,
        "it went on falling from where it was: {:?} after {:?}",
        after.position,
        fallen.position
    );
}

#[test]
fn req_core_021_an_unknown_component_is_a_warning_and_the_rest_applies() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let mut lamp = EntityEdit::new(scene.entities[0].id);
    lamp.set.insert("Hinge".into(), json!({ "angle": 90 }));
    lamp.set
        .insert("PointLight".into(), json!({ "intensity": 7.0 }));
    let missing = EntityEdit {
        position: Some(Vec3::ONE),
        ..EntityEdit::new(Uuid::from_u128(99))
    };
    let edit = SceneEdit {
        scene: scene.id,
        changed: vec![missing.clone(), lamp],
        ..SceneEdit::default()
    };

    let told = player.edits().receive(app.world_mut(), edit.clone());

    assert_eq!(told.len(), 2, "{told:#?}");
    assert!(told[0].contains("not in the running game"), "{}", told[0]);
    assert!(told[1].contains("Hinge"), "{}", told[1]);
    let light: PointLight = component(&app, scene.entities[0].id);
    assert_eq!(light.intensity, 7.0);
    let again = player.edits().receive(app.world_mut(), edit);
    assert_eq!(again.len(), 1, "a missing entity is told once: {again:#?}");
}

#[test]
fn req_core_021_the_edit_is_a_line_of_json() {
    let mut edit = EntityEdit::new(Uuid::from_u128(2));
    edit.set
        .insert("PointLight".into(), json!({ "intensity": 0.5 }));
    let message = ToGame::Edit(SceneEdit {
        scene: Uuid::from_u128(1),
        changed: vec![edit],
        ..SceneEdit::default()
    });
    let text = serde_json::to_string(&message).expect("written");
    assert_eq!(
        text,
        r#"{"Edit":{"scene":"00000000-0000-0000-0000-000000000001","changed":[{"id":"00000000-0000-0000-0000-000000000002","set":{"PointLight":{"intensity":0.5}}}]}}"#
    );
    let (mut editor, game) = connected();
    editor.send(&message).expect("sent");
    assert_eq!(next(&game), message);
}

#[test]
fn req_core_022_a_game_of_version_3_is_refused() {
    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    const { assert!(CHANNEL_VERSION > 3) };
    let old = ToEditor::Hello { version: 3, key };
    let refused = listener.check_hello(&old).expect_err("refused");
    assert!(refused.contains("version 3"), "{refused}");
    assert!(refused.contains("build the game"), "{refused}");
}
