//! REQ-EDITOR-110 and REQ-EDITOR-111: what a row shows.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::theme::tokens;
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_scene::ComponentData;

use super::{click, click_viewport, id, level, shell, Shell};

/// Spread the markers so that seven translucent discs do not blend at the same pixels.
/// Floor and the selected Exit still coincide under the gizmo. Camera is local to Player.
fn marker_x(name: &str) -> f32 {
    match name {
        "Sun" => -3.0,
        "Player" => -2.0,
        "Camera" => 1.0,
        "Crate" => 2.0,
        "Group" => 3.0,
        _ => 0.0,
    }
}

/// A scene with an entity of each kind, a disabled one, one hidden and one locked.
fn kinds(dir: &TempDir) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    let entities: [(&str, &[(&str, serde_json::Value)]); 9] = [
        ("Sun", &[("DirectionalLight", json!({}))]),
        ("Sky", &[("Skybox", json!({}))]),
        ("Floor", &[("Mesh", json!({})), ("Collider", json!({}))]),
        ("Player", &[("CharacterController", json!({}))]),
        ("Camera", &[("Camera", json!({}))]),
        ("Exit", &[("Collider", json!({ "sensor": true }))]),
        ("Crate", &[("Collider", json!({})), ("Pickup", json!({}))]),
        (
            "Disabled wall with a long name that does not fit",
            &[("Mesh", json!({}))],
        ),
        ("Group", &[]),
    ];
    for (name, components) in entities {
        session.create_entity(name);
        let id = id(&session, name);
        let document = session.active_document_mut().expect("scene");
        let entity = document.get_entity_mut(id).expect("entity");
        entity.transform.position.x = marker_x(name);
        for (component, value) in components {
            entity
                .components
                .insert((*component).to_string(), ComponentData(value.clone()));
        }
    }
    let (player, camera) = (id(&session, "Player"), id(&session, "Camera"));
    session.reparent(&[camera], Some(player));
    let wall = id(&session, "Disabled wall with a long name that does not fit");
    let document = session.active_document_mut().expect("scene");
    document.get_entity_mut(wall).expect("wall").enabled = false;
    session.set_hidden(id(&session, "Sky"), true);
    session.set_locked(id(&session, "Floor"), true);
    session
}

/// Check the first two pixels and the fill beside them at one pixel per point.
/// The final snapshot shows the inactive selection, after these other states have gone.
fn check_player(harness: &mut Shell, edge: egui::Color32, fill: egui::Color32) {
    let row = harness.get_by_label("Player").rect();
    assert_eq!(row.height(), 24.0);
    let picture = harness.render().expect("picture of the editor");
    let (x, y) = (row.left() as u32, row.center().y as u32);
    for (offset, colour) in [edge, edge, fill].into_iter().enumerate() {
        assert_eq!(picture.get_pixel(x + offset as u32, y).0, colour.to_array());
    }
}

#[test]
fn req_editor_110_the_rows_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(kinds(&dir)),
        );
    harness.run();
    // Player selected with the focus, then Exit selected from elsewhere: without it.
    harness.get_by_label("Player").hover();
    harness.run();
    check_player(&mut harness, tokens::BG_HOVER, tokens::BG_HOVER);
    click(&mut harness, "Player");
    check_player(&mut harness, tokens::ACCENT, tokens::SELECTION);
    click_viewport(&mut harness);
    let exit = id(&harness.state().session, "Exit");
    harness.state_mut().session.set_selection(vec![exit]);
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("hierarchy_states");
}

#[test]
fn req_editor_111_a_child_is_one_level_deeper_than_its_parent() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(&dir);
    assert_eq!(level(&harness, "Cube"), Some(0));
    assert_eq!(level(&harness, "Wheel"), Some(1));
    assert_eq!(level(&harness, "Light"), Some(0));
}

#[test]
fn req_editor_111_a_selection_made_elsewhere_is_shown() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Collapse Cube");
    assert!(harness.query_by_label("Wheel").is_none());

    click_viewport(&mut harness);
    let wheel = id(&harness.state().session, "Wheel");
    harness.state_mut().session.set_selection(vec![wheel]);
    harness.run();

    harness.get_by_label("Wheel");
    harness.get_by_label("Collapse Cube");
}

#[test]
fn req_editor_111_a_row_chosen_elsewhere_shows_with_room_around_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    for index in 0..60 {
        session.create_entity(&format!("Entity {index:02}"));
    }
    session.create_entity("Its child");
    let (parent, child) = (id(&session, "Entity 50"), id(&session, "Its child"));
    session.reparent(&[child], Some(parent));
    session.clear_selection();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    assert!(harness.query_by_label("Entity 50").is_none(), "out of view");

    click_viewport(&mut harness);
    harness.state_mut().session.set_selection(vec![parent]);
    harness.run();
    harness.run();

    // The row is in the middle of the pane, its child and the row above it show too.
    let row = harness.get_by_label("Entity 50").rect();
    assert!(
        row.center().y > 720.0 * 0.3 && row.center().y < 720.0 * 0.7,
        "{row:?}"
    );
    harness.get_by_label("Its child");
    harness.get_by_label("Entity 49");
}
