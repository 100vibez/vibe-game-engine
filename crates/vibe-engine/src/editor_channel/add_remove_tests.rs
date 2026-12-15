//! The game in the editor's Viewport adds and removes the entities of the edits of the scene
//! (REQ-CORE-022, ADR-0120).

use glam::Vec3;
use uuid::Uuid;
use vibe_core::{App, Name, Parent, Transform};
use vibe_renderer::PointLight;
use vibe_scene::{
    derived_id, EntityData, EntityIdMap, InScene, SceneBuilderExt, SceneDocument, SceneEdit,
    SceneError, SceneSources,
};

use super::edit_tests::{component, playing, step, yard};
use super::play::Player;
use super::ToGame;
use crate::scenes::{SceneState, Scenes};

/// Sends the edit from `before` to `after` to the game, and runs a frame.
fn send(app: &mut App, player: &mut Player, before: &SceneDocument, after: &SceneDocument) {
    let edit = SceneEdit::between(before, after);
    player.apply(app.world_mut(), ToGame::Edit(edit));
    player.update(app);
}

/// Whether the game has the entity of the scene entity `id`.
fn has(app: &App, id: Uuid) -> bool {
    let ids = app.world().resource::<EntityIdMap>();
    let entity = ids.get_entity(id);
    entity.is_some_and(|entity| app.world().contains(entity))
}

/// The scene of Play with a lamp more, under no parent, and the lamp.
fn with_lamp(scene: &SceneDocument) -> (SceneDocument, Uuid) {
    let mut after = scene.clone();
    let lamp = after
        .spawn("New lamp")
        .position(2.0, 1.0, 0.0)
        .component("PointLight", &PointLight::new(Vec3::X, 6.0))
        .build();
    (after, lamp)
}

#[test]
fn req_core_022_an_added_entity_is_in_the_world_of_the_game_in_the_spawn_of_play() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let (after, lamp) = with_lamp(&scene);

    send(&mut app, &mut player, &scene, &after);

    let light: PointLight = component(&app, lamp);
    assert_eq!(light.range, 6.0);
    let place: Transform = component(&app, lamp);
    assert_eq!(place.position, Vec3::new(2.0, 1.0, 0.0));
    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("the scene of Play");
    let SceneState::Loaded(handle) = scenes.state(initial) else {
        panic!("the scene of Play is loaded");
    };
    let of: InScene = component(&app, lamp);
    assert_eq!(of, InScene(handle));
}

#[test]
fn req_core_022_a_deleted_entity_is_gone_and_undo_of_an_add_removes_it() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let crate_id = scene.entities[1].id;
    let mut deleted = scene.clone();
    deleted.entities.remove(1);

    send(&mut app, &mut player, &scene, &deleted);
    assert!(!has(&app, crate_id), "the crate is deleted");
    for _ in 0..5 {
        // Physics goes on without the body.
        step(&mut app, &mut player);
    }

    let (added, lamp) = with_lamp(&deleted);
    send(&mut app, &mut player, &deleted, &added);
    assert!(has(&app, lamp));
    // Undo sends the reverse of the add.
    send(&mut app, &mut player, &added, &deleted);
    assert!(!has(&app, lamp), "Undo of the add removes it");
}

#[test]
fn req_core_022_disabling_removes_and_enabling_adds_again() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let lamp = scene.entities[0].id;
    let mut disabled = scene.clone();
    disabled.entities[0].enabled = false;

    send(&mut app, &mut player, &scene, &disabled);
    assert!(!has(&app, lamp), "disabled");
    send(&mut app, &mut player, &disabled, &scene);
    let light: PointLight = component(&app, lamp);
    assert_eq!(light.range, 10.0, "enabled again, as the scene has it");
}

#[test]
fn req_core_022_a_child_of_a_removed_parent_goes_too() {
    let mut scene = yard();
    let lamp = scene.entities[0].id;
    let child = scene.create_child_entity(lamp, "Shade").expect("a child");
    let (mut app, mut player) = playing(&scene);
    // The game made a spark under the lamp.
    let lamp_entity = app.world().resource::<EntityIdMap>().get_entity(lamp);
    let lamp_entity = lamp_entity.expect("the lamp");
    let spark = app.world_mut().spawn(Name::new("Spark"));
    app.world_mut()
        .set_parent(spark, lamp_entity)
        .expect("under the lamp");
    let mut deleted = scene.clone();
    deleted.remove_entity_recursive(lamp);

    send(&mut app, &mut player, &scene, &deleted);

    assert!(!has(&app, lamp) && !has(&app, child));
    assert!(!app.world().contains(spark), "what the game made under it");
}

/// A tree of two parts, a trunk and a crown on it, in a file of its own.
fn tree() -> SceneDocument {
    let mut tree = SceneDocument::new("Tree");
    let trunk = EntityData::with_id(Uuid::from_u128(0x71), "Trunk");
    let crown = EntityData::with_id(Uuid::from_u128(0x72), "Crown").with_parent(trunk.id);
    tree.entities = vec![trunk, crown];
    tree
}

#[test]
fn req_core_022_an_added_instance_brings_its_parts_with_derived_ids() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let mut after = scene.clone();
    let oak = EntityData::new("Oak").with_instance("Tree.vscene");
    after.entities.push(oak.clone());
    // The editor puts the instance in from the project's files.
    let sources = SceneSources::new(|path| match path {
        "Tree.vscene" => Ok(tree()),
        _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    });
    let edit = SceneEdit::between_with_instances(&scene, &after, &sources).expect("put in");

    player.apply(app.world_mut(), ToGame::Edit(edit));
    player.update(&mut app);

    let crown = derived_id(oak.id, &[Uuid::from_u128(0x72)]);
    let trunk = derived_id(oak.id, &[Uuid::from_u128(0x71)]);
    let name: Name = component(&app, crown);
    assert_eq!(name.as_str(), "Crown");
    let parent: Parent = component(&app, crown);
    let ids = app.world().resource::<EntityIdMap>();
    assert_eq!(Some(parent.0), ids.get_entity(trunk));
}
