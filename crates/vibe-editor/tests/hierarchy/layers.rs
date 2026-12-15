//! REQ-EDITOR-110 and REQ-EDITOR-125: the layers of tiles and the sprites of a level of 2D
//! have kinds of their own, in the Hierarchy and in the header of the Inspector (issue #918).

use std::path::Path;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_scene::ComponentData;

use super::id;

/// The platformer's level, copied into `dir` so that nothing is written beside the original,
/// with what the game spawns in code or could hold: a sprite, a character with its sprite,
/// and colliders of tiles without their layer.
fn level(dir: &TempDir) -> EditorSession {
    let original =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platformer/assets/level.vscene");
    let file = dir.path().join("level.vscene");
    std::fs::copy(original, &file).expect("the platformer's level is copied");
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    assert!(session.open_scene(&file));
    let sprite = json!({ "picture": "sprites/hero.png", "pixels_per_unit": 16.0 });
    let added: [(&str, &[(&str, serde_json::Value)]); 3] = [
        ("Coin", &[("Sprite", sprite.clone())]),
        (
            "Hero",
            &[
                ("Sprite", sprite),
                ("CharacterController2d", json!({})),
                ("Collider2d", json!({})),
            ],
        ),
        ("Bounds", &[("TileColliders", json!({}))]),
    ];
    for (name, components) in added {
        session.create_entity(name);
        let id = id(&session, name);
        let document = session.active_document_mut().expect("scene");
        let entity = document.get_entity_mut(id).expect("entity");
        for (component, value) in components {
            let data = ComponentData(value.clone());
            entity.components.insert((*component).to_owned(), data);
        }
    }
    // The notices name the folder of the test, which differs from run to run.
    session.take_notices();
    session
}

fn harness(dir: &TempDir) -> Harness<'static, EditorShell> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(level(dir)),
        );
    harness.run();
    harness
}

#[test]
fn req_editor_110_the_layers_and_the_sprites_of_a_level_have_kinds_of_their_own() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(&dir);
    let kinds = [
        ("Clouds", "Kind Tile Layer"),
        ("Plants", "Kind Tile Layer"),
        ("Planks", "Kind Tile Layer"),
        ("Coin", "Kind Sprite"),
        ("Hero", "Kind Character"),
        ("Bounds", "Kind Collider"),
        ("Ground", "Kind Tile Layer"),
    ];
    for (name, kind) in kinds {
        let entity = id(&harness.state().session, name);
        harness.state_mut().session.set_selection(vec![entity]);
        harness.run();
        assert!(
            harness.query_by_label(kind).is_some(),
            "{name} is of the kind {kind}"
        );
    }
    harness.remove_cursor();
    harness.run();
    harness.snapshot("hierarchy_layers");
}
