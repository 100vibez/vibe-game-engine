//! The game in the editor's Viewport takes the settings of the scene of the edits, and the
//! render settings of the project (REQ-CORE-023, ADR-0120, step 3).

use std::collections::BTreeMap;

use glam::Vec3;
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::App;
use vibe_renderer::fog::FogSettings;
use vibe_renderer::{AmbientLight, Bloom, ContactShadows, RenderChoices, RenderConfig, Surface};
use vibe_scene::{ComponentData, SceneDocument, SceneEdit};

use super::edit_tests::{playing, yard};
use super::play::{put_render_choices, Player};
use super::tests::{connected, next};
use super::*;
use crate::render::RenderConfigResource;

/// The yard, with an "Environment" that carries a dim ambient light and a thin fog.
fn lit_yard() -> SceneDocument {
    let mut scene = yard();
    let id = scene.create_entity("Environment");
    let environment = scene.get_entity_mut(id).expect("the entity was created");
    let ambient = json!({ "color": [1.0, 1.0, 1.0], "intensity": 0.1 });
    let fog = json!({ "enabled": true, "density": 0.01 });
    environment
        .components
        .insert("AmbientLight".into(), ComponentData::from(ambient));
    environment
        .components
        .insert("FogSettings".into(), ComponentData::from(fog));
    scene
}

/// The scene with the setting `name` of its environment, the last entity, set to `value`.
fn with_setting(scene: &SceneDocument, name: &str, value: Value) -> SceneDocument {
    let mut after = scene.clone();
    let environment = after.entities.last_mut().expect("the environment");
    environment
        .components
        .insert(name.into(), ComponentData::from(value));
    after
}

/// Puts the edit on the game as the loop does between two frames, and gives its warnings.
fn receive(app: &mut App, player: &mut Player, edit: SceneEdit) -> Vec<String> {
    let told = player.edits().receive(app.world_mut(), edit);
    player.update(app);
    told
}

#[test]
fn req_core_023_a_change_of_the_fog_and_the_ambient_light_reaches_the_world_of_the_game() {
    let scene = lit_yard();
    let (mut app, mut player) = playing(&scene);
    assert_eq!(app.world().resource::<FogSettings>().density, 0.01);

    let foggy = with_setting(
        &scene,
        "FogSettings",
        json!({ "enabled": true, "density": 0.08 }),
    );
    let after = with_setting(
        &foggy,
        "AmbientLight",
        json!({ "color": [1.0, 0.5, 0.25], "intensity": 0.6 }),
    );
    let edit = SceneEdit::between(&scene, &after);
    assert!(
        edit.changed.is_empty(),
        "settings are not components: {edit:?}"
    );
    player.apply(app.world_mut(), ToGame::Edit(edit));
    player.update(&mut app);

    let fog = app.world().resource::<FogSettings>();
    assert!(fog.enabled);
    assert_eq!(fog.density, 0.08);
    assert_eq!(
        fog.mode,
        FogSettings::default().mode,
        "a field left out has its default"
    );
    let ambient = app.world().resource::<AmbientLight>();
    assert_eq!(
        (ambient.color, ambient.intensity),
        (Vec3::new(1.0, 0.5, 0.25), 0.6)
    );
}

#[test]
fn req_core_023_a_scene_without_the_setting_takes_its_resource_away() {
    let scene = lit_yard();
    let (mut app, mut player) = playing(&scene);
    let mut after = scene.clone();
    after.entities.pop();

    let told = receive(&mut app, &mut player, SceneEdit::between(&scene, &after));

    assert_eq!(told, Vec::<String>::new());
    assert!(app.world().get_resource::<FogSettings>().is_none());
    assert!(app.world().get_resource::<AmbientLight>().is_none());
    let told = receive(&mut app, &mut player, SceneEdit::between(&after, &scene));
    assert_eq!(told, Vec::<String>::new(), "Undo puts them back");
    assert_eq!(app.world().resource::<AmbientLight>().intensity, 0.1);
}

#[test]
fn req_core_023_an_unknown_setting_or_unreadable_data_is_a_warning_and_the_rest_applies() {
    let scene = lit_yard();
    let (mut app, mut player) = playing(&scene);
    let edit = SceneEdit {
        scene: scene.id,
        settings: BTreeMap::from([
            ("Wind".into(), json!({ "speed": 3.0 })),
            ("FogSettings".into(), json!({ "density": "thick" })),
            (
                "AmbientLight".into(),
                json!({ "intensity": 0.4, "colour": 1 }),
            ),
        ]),
        ..SceneEdit::default()
    };

    let told = receive(&mut app, &mut player, edit);

    assert_eq!(told.len(), 3, "{told:#?}");
    assert!(
        told[0].contains("AmbientLight") && told[0].contains("'colour'"),
        "{told:?}"
    );
    assert!(
        told[1].contains("FogSettings") && told[1].contains("left as it was"),
        "{told:?}"
    );
    assert!(told[2].contains("no setting of the scene Wind"), "{told:?}");
    assert!(told
        .iter()
        .all(|line| line.starts_with("An edit of the scene")));
    assert_eq!(
        app.world().resource::<FogSettings>().density,
        0.01,
        "as it was"
    );
    assert_eq!(
        app.world().resource::<AmbientLight>().intensity,
        0.4,
        "applied"
    );
}

#[test]
fn req_core_023_a_setting_that_waits_for_the_first_frame_is_over_the_scene() {
    let scene = lit_yard();
    let mut app = crate::Game::new().scene_document(scene.clone()).into_app();
    let mut player = Player::default();
    let after = with_setting(
        &scene,
        "FogSettings",
        json!({ "enabled": true, "density": 0.2 }),
    );

    player.apply(
        app.world_mut(),
        ToGame::Edit(SceneEdit::between(&scene, &after)),
    );
    player.update(&mut app);

    assert_eq!(app.world().resource::<FogSettings>().density, 0.2);
}

/// The configuration that the game draws with.
fn config(app: &App) -> RenderConfig {
    app.world().resource::<RenderConfigResource>().0.clone()
}

#[test]
fn req_core_023_a_render_choice_reaches_the_configuration_of_the_game() {
    let scene = yard();
    let mut own = RenderChoices::for_new_project().config();
    own.output.exposure = 1.5;
    let game = crate::Game::new()
        .scene_document(scene)
        .render_pipeline_config(own);
    let mut app = game.into_app();
    let mut player = Player::default();
    player.update(&mut app);
    assert!(matches!(config(&app).bloom, Bloom::Glow(_)));

    let choices = RenderChoices {
        bloom: false,
        contact_shadows: false,
        ..RenderChoices::for_new_project()
    };
    player.apply(app.world_mut(), ToGame::RenderChoices(choices.clone()));
    player.update(&mut app);

    let now = config(&app);
    assert_eq!(
        (now.bloom, now.contact_shadows),
        (Bloom::None, ContactShadows::None)
    );
    assert_eq!(now.output.exposure, 1.5, "the game's own output stays");
    let on = RenderChoices::for_new_project();
    player.apply(app.world_mut(), ToGame::RenderChoices(on));
    assert!(matches!(config(&app).bloom, Bloom::Glow(_)), "and back");
}

#[test]
fn req_core_023_render_choices_that_the_renderer_refuses_are_a_warning() {
    let scene = yard();
    let mut app = crate::Game::new().scene_document(scene).into_app();
    let before = config(&app);
    let refused = RenderChoices {
        surface: Surface::None,
        ..RenderChoices::for_new_project()
    };

    let told = put_render_choices(app.world_mut(), &refused).expect("a warning");

    assert!(told.contains("render settings"), "{told}");
    assert_eq!(config(&app), before, "the game draws as before");
}

#[test]
fn req_core_023_the_messages_are_lines_of_json_and_a_game_of_version_4_is_refused() {
    let edit = SceneEdit {
        scene: Uuid::from_u128(1),
        settings: BTreeMap::from([("FogSettings".into(), Value::Null)]),
        ..SceneEdit::default()
    };
    let text = serde_json::to_string(&ToGame::Edit(edit)).expect("written");
    assert_eq!(
        text,
        r#"{"Edit":{"scene":"00000000-0000-0000-0000-000000000001","settings":{"FogSettings":null}}}"#
    );
    let choices = ToGame::RenderChoices(RenderChoices::default());
    let text = serde_json::to_string(&choices).expect("written");
    assert!(
        text.starts_with(r#"{"RenderChoices":{"surface":"Deferred""#),
        "{text}"
    );
    let (mut editor, game) = connected();
    editor.send(&choices).expect("sent");
    assert_eq!(next(&game), choices);

    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let key = variable.split_once(' ').expect("a key").1.to_owned();
    const { assert!(CHANNEL_VERSION > 4) };
    let old = ToEditor::Hello { version: 4, key };
    let refused = listener.check_hello(&old).expect_err("refused");
    assert!(refused.contains("version 4"), "{refused}");
}
