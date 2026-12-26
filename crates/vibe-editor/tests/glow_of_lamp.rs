//! The editor shows whose light a glowing entity is, and why (REQ-RND-102).

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::{EditorSession, PictureReport};
use vibe_editor::shell::EditorShell;
use vibe_engine::render::{GlowingEntity, Why};
use vibe_renderer::Material;
use vibe_scene::SceneBuilderExt;

use crate::support::{harness_of, Shell};

/// A scene with a lamp and four glowing balls, and what a renderer says about them.
fn shell(dir: &TempDir) -> (Shell, [Uuid; 4]) {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    let scene = session.active_document_mut().expect("scene");
    let lamp = scene.spawn("Porch Lamp").build();
    let bodies = ["Bulb", "Glass", "Named", "Button"].map(|name| {
        let ball = scene.spawn_sphere().material(Material::default()).build();
        scene.get_entity_mut(ball).expect("ball").name = name.into();
        ball
    });
    let lamps = [
        Some(Why::Tree),
        Some(Why::Nearness),
        Some(Why::Author),
        None,
    ];
    let glowing = bodies.iter().zip(lamps).map(|(entity, why)| GlowingEntity {
        entity: *entity,
        lamp: why.map(|why| (lamp, why)),
    });
    let glowing = glowing.collect();
    session.report_picture(PictureReport {
        glowing,
        ..PictureReport::default()
    });
    (harness_of(EditorShell::new(session)), bodies)
}

#[test]
fn req_rnd_102_the_inspector_says_whose_light_a_glow_is_and_why() {
    let dir = TempDir::new().expect("folder");
    let (mut harness, bodies) = shell(&dir);
    let texts = [
        "Its light counts as Porch Lamp: they are together in the scene tree.",
        "Its light counts as Porch Lamp: it is small and the lamp is at most 0.3 m away.",
        "Its light counts as Porch Lamp, as Glow Of Lamp says.",
        "Its glow is a light of its own.",
    ];
    for (body, text) in bodies.into_iter().zip(texts) {
        harness.state_mut().session.set_selection(vec![body]);
        harness.run();
        harness.get_by_label(text);
    }
}

#[test]
fn req_rnd_102_the_environment_lists_the_bodies_that_the_engine_found() {
    let dir = TempDir::new().expect("folder");
    let (mut harness, [bulb, ..]) = shell(&dir);
    harness.get_by_label("Environment").click();
    harness.run();
    harness
        .get_by_label("Glass is part of Porch Lamp")
        .scroll_to_me();
    harness.run();
    assert!(harness
        .query_by_label("Named is part of Porch Lamp")
        .is_none());
    assert!(harness
        .query_by_label("Button is part of Porch Lamp")
        .is_none());
    harness.get_by_label("Bulb is part of Porch Lamp").click();
    harness.run();
    assert_eq!(harness.state().session.selection(), [bulb]);
}
