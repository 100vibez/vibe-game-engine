//! A drop from the Assets pane on a field of the Inspector (REQ-EDITOR-299, criterion 2).

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_renderer::Sprite;
use vibe_scene::ComponentData;

use super::moving::drag;
use super::{harness_for, session, tile, Shell};

/// The picture of the sprite in the scene.
fn picture(harness: &Shell) -> Option<String> {
    let document = harness.state().session.active_document()?;
    let data = document.entities[0].components["Sprite"].0["picture"].as_str();
    data.map(str::to_owned)
}

/// A field takes an asset with its ending, whatever kind of asset it is, and no other.
#[test]
fn req_editor_299_a_picture_can_be_dropped_on_a_field_that_takes_pictures() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, content) = session(&dir);
    std::fs::copy(content.join("Textures/brick.png"), content.join("sign.png")).expect("copied");
    session.new_scene();
    session.create_entity("Sign");
    let document = session.active_document_mut().expect("a scene");
    let sprite = serde_json::to_value(Sprite::default()).expect("a sprite");
    let sign = &mut document.entities[0];
    let entity = sign.id;
    sign.components
        .insert("Sprite".to_owned(), ComponentData(sprite));
    session.set_selection(vec![entity]);
    let mut harness = harness_for(session, 0.25);
    let to = harness.get_by_label("Sprite Picture").rect().center();

    let from = tile(&harness, "notes.txt").rect().center();
    drag(&mut harness, from, to);
    assert_eq!(picture(&harness), None, "a text is no picture");
    let from = tile(&harness, "sign.png").rect().center();
    drag(&mut harness, from, to);
    let name = harness.state().session.name_of_asset("Content/sign.png");
    assert_eq!(picture(&harness), Some(name));
    assert!(harness.state_mut().session.undo());
    assert_eq!(picture(&harness), None);
}
