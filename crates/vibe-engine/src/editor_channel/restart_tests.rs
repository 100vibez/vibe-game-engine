//! The game in the editor's Viewport restarts the scene of Play (REQ-CORE-025, ADR-0120).

use std::path::Path;
use std::time::Duration;

use glam::Vec3;
use uuid::Uuid;
use vibe_core::{App, Name, Transform};
use vibe_renderer::PointLight;
use vibe_scene::{EntityIdMap, SceneBuilderExt, SceneDocument, SceneSpawner};

use super::edit_tests::{component, playing, step, yard};
use super::play::Player;
use super::tests::{connected, next};
use super::*;
use crate::scenes::{SceneState, Scenes};

/// Restarts the game on `scene`, as the editor asks, and runs a frame.
fn restart(app: &mut App, player: &mut Player, scene: &SceneDocument) {
    let message = ToGame::Restart(Box::new(scene.clone()));
    player.apply(app.world_mut(), message);
    player.update(app);
}

/// The entities of the spawn of the scene of Play.
fn spawn_of_play(app: &App) -> usize {
    let scenes = app.world().resource::<Scenes>();
    let initial = scenes.initial().expect("the scene of Play");
    let SceneState::Loaded(handle) = scenes.state(initial) else {
        panic!("the scene of Play is loaded");
    };
    SceneSpawner::entities(app.world(), handle).map_or(0, |all| all.len())
}

/// Whether the world has an entity with this name.
fn named(app: &mut App, name: &str) -> bool {
    let mut names = app.world_mut().query::<&Name>();
    let found = names.iter(app.world()).any(|n| n.as_str() == name);
    found
}

#[test]
fn req_core_025_a_restart_puts_a_body_that_physics_moved_back_where_the_scene_has_it() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let body = scene.entities[1].id;
    for _ in 0..30 {
        step(&mut app, &mut player);
    }
    let fallen: Transform = component(&app, body);
    assert!(fallen.position.y < 4.0, "it fell: {:?}", fallen.position);

    restart(&mut app, &mut player, &scene);

    // At its place in the scene, less what it fell in the frame after the restart.
    let back: Transform = component(&app, body);
    assert!(back.position.y > 4.9, "back: {:?}", back.position);
    assert_eq!(spawn_of_play(&app), 2, "the lamp and the crate, once each");
    step(&mut app, &mut player);
    let falling: Transform = component(&app, body);
    assert!(falling.position.y < 5.0, "physics has the body again");
}

#[test]
fn req_core_025_an_entity_that_the_game_made_and_its_resources_stay() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    app.world_mut()
        .spawn((Name::new("Made by the game"), Transform::default()));
    app.world_mut().insert_resource(Score(7));

    restart(&mut app, &mut player, &scene);

    assert!(named(&mut app, "Made by the game"));
    assert_eq!(app.world().resource::<Score>().0, 7);
}

/// A resource of the game.
struct Score(u32);
vibe_core::resource!(Score);

#[test]
fn req_core_025_a_restart_spawns_the_scene_as_the_editor_has_it() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let mut edited = scene.clone();
    let lamp = edited
        .spawn("New lamp")
        .component("PointLight", &PointLight::new(Vec3::X, 6.0))
        .build();
    edited.entities.remove(0);

    restart(&mut app, &mut player, &edited);

    let light: PointLight = component(&app, lamp);
    assert_eq!(light.range, 6.0);
    let ids = app.world().resource::<EntityIdMap>();
    assert!(ids.get_entity(scene.entities[0].id).is_none(), "removed");
    assert_eq!(spawn_of_play(&app), 2);
}

#[test]
fn req_core_025_a_restart_before_the_first_frame_takes_the_place_of_the_edits_before_it() {
    let scene = yard();
    let mut app = crate::Game::new().scene_document(scene.clone()).into_app();
    let mut player = Player::default();
    let mut moved = scene.clone();
    moved.entities[0].transform.position = Vec3::new(4.0, 3.0, 0.0);

    let edit = vibe_scene::SceneEdit::between(&scene, &moved);
    player.apply(app.world_mut(), ToGame::Edit(edit));
    restart(&mut app, &mut player, &scene);

    let lamp: Transform = component(&app, scene.entities[0].id);
    assert_eq!(lamp.position, Vec3::new(0.0, 3.0, 0.0));
    assert_eq!(spawn_of_play(&app), 2);
}

#[test]
fn req_core_025_a_scene_that_cannot_be_spawned_leaves_the_world_as_it_was() {
    let scene = yard();
    let (mut app, mut player) = playing(&scene);
    let mut broken = scene.clone();
    broken.entities[1].parent = Some(Uuid::from_u128(404));

    restart(&mut app, &mut player, &broken);

    assert_eq!(spawn_of_play(&app), 2, "the scene of before stays");
    let place: Transform = component(&app, scene.entities[1].id);
    assert!(place.position.y <= 5.0);
}

/// The demo's Courtyard, from the repository.
fn courtyard() -> SceneDocument {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/project/Content/Scenes/Courtyard.vscene");
    SceneDocument::load(&file).expect("the Courtyard of the demo")
}

#[test]
fn req_core_025_the_time_of_a_restart_is_measured() {
    let scene = courtyard();
    let (mut app, mut player) = playing(&scene);
    let spawned = spawn_of_play(&app);

    let took = player.edits().restart(app.world_mut(), scene.clone());

    let took = took.expect("restarted");
    assert_eq!(spawn_of_play(&app), spawned);
    eprintln!(
        "Restarted the Courtyard, {spawned} entities, in {:.1} ms",
        took.as_secs_f64() * 1000.0
    );
    // A new Play takes a second or more to its first picture (ADR-0103).
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[test]
fn req_core_025_the_restart_is_a_line_of_json_and_a_game_of_version_5_is_refused() {
    let scene = yard();
    let message = ToGame::Restart(Box::new(scene.clone()));
    let text = serde_json::to_string(&message).expect("written");
    assert!(
        text.starts_with(r#"{"Restart":{"format_version":"#),
        "{text}"
    );
    let (mut editor, game) = connected();
    editor.send(&message).expect("sent");
    assert_eq!(next(&game), message);

    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    const { assert!(CHANNEL_VERSION > 5) };
    let old = ToEditor::Hello { version: 5, key };
    let refused = listener.check_hello(&old).expect_err("refused");
    assert!(refused.contains("version 5"), "{refused}");
}
