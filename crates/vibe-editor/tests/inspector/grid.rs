//! REQ-EDITOR-120 to REQ-EDITOR-123, REQ-EDITOR-125 and REQ-EDITOR-126: names as words, the
//! property grid, the sections with their menus, the search of properties, the header and
//! Add Component.

use egui_kittest::kittest::Queryable;
use serde_json::json;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::{EditorSession, NewComponent};
use vibe_editor::shell::EditorShell;
use vibe_renderer::PointLight;
use vibe_scene::ComponentData;

use super::{builder, drag_sideways, number, shell, undo_count, value, Shell};

/// A shell whose selected entity Lamp has a point light of intensity 40 and range 10.
fn lamp_shell(dir: &TempDir) -> (Shell, Uuid) {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    session.create_entity("Lamp");
    session.create_entity("Post");
    let lamp = super::id(&session, "Lamp");
    let post = super::id(&session, "Post");
    for entity in [lamp, post] {
        assert!(session.add_component(entity, NewComponent::PointLight));
    }
    let light = PointLight {
        intensity: 40.0,
        range: 10.0,
        ..PointLight::default()
    };
    let data = ComponentData::from_value(&light).expect("json");
    assert!(session.set_component(lamp, "PointLight", data, None));
    session.set_selection(vec![lamp]);
    let mut harness = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    (harness, lamp)
}

fn light_of(harness: &Shell, name: &str) -> serde_json::Value {
    super::entity(harness, name).components["PointLight"]
        .0
        .clone()
}

fn open_menu(harness: &mut Shell, section: &str) {
    harness.get_by_label(&format!("{section} menu")).click();
    harness.run();
}

#[test]
fn req_editor_120_names_are_words() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(&dir, &["Crate"]);
    for shown in ["Cast Shadows", "Intensity", "Max", "Light", "Health"] {
        harness.get_by_label(shown);
    }
    assert!(harness.query_by_label("cast_shadows").is_none());
    let (harness, _) = lamp_shell(&dir);
    harness.get_by_label("Point Light");
    assert!(harness.query_by_label("PointLight").is_none());
}

#[test]
fn req_editor_121_labels_are_one_column_and_vectors_one_row() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(&dir, &["Crate"]);
    let rect = |label: &str| harness.get_by_label(label).rect();

    // The fields of every section start at one place.
    let left = rect("Health Max").left();
    assert_eq!(rect("Light Intensity").left(), left);
    assert_eq!(rect("Light Kind").left(), left);
    // A vector is one row of three fields of one width, its axis letter at the left.
    let axes = ["Position X", "Position Y", "Position Z"].map(rect);
    for field in &axes[1..] {
        assert_eq!(field.top(), axes[0].top());
        assert!((field.width() - axes[0].width()).abs() < 1.0);
    }
    assert!(
        axes[0].left() > left,
        "the letter X is at the left of its field"
    );
    // Every field ends in the pane.
    let pane = rect("Name").right();
    assert!(
        axes[2].right() <= pane + 1.0,
        "{} > {pane}",
        axes[2].right()
    );
}

#[test]
fn req_editor_121_dragging_the_edge_of_the_names_moves_every_field() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let left = |harness: &Shell, label: &str| harness.get_by_label(label).rect().left();
    let (max, intensity) = (
        left(&harness, "Health Max"),
        left(&harness, "Light Intensity"),
    );

    // The edge is between the column of names and the fields.
    let edge = egui::pos2(
        max - 3.0,
        harness.get_by_label("Health Max").rect().center().y,
    );
    harness.hover_at(edge);
    harness.drag_at(edge);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(edge - egui::vec2(5.0 * step as f32, 0.0));
        harness.run();
    }
    harness.drop_at(edge - egui::vec2(20.0, 0.0));
    harness.run();

    let moved = left(&harness, "Health Max");
    assert!((max - moved - 20.0).abs() < 1.0, "{max} -> {moved}");
    assert_eq!(left(&harness, "Light Intensity"), moved, "every section");
    assert!(intensity > moved);
}

#[test]
fn req_editor_121_a_colour_is_one_row() {
    let dir = TempDir::new().expect("temp dir");
    let (harness, _) = lamp_shell(&dir);
    let rect = |label: &str| harness.get_by_label(label).rect();
    let picker = rect("Point Light Color picker");
    for part in ["R", "G", "B"] {
        let field = rect(&format!("Point Light Color {part}"));
        assert_eq!(field.center().y, picker.center().y, "{part}");
        assert!(field.left() > picker.right());
    }
    harness.get_by_label("cd");
}

#[test]
fn req_editor_121_dragging_the_name_drags_the_number() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    let steps = undo_count(&harness);

    drag_sideways(&mut harness, "Max", 40.0);

    let max = super::entity(&harness, "Crate").components["Health"].0["max"].clone();
    assert!(max.as_i64() > Some(100), "{max}");
    assert!(max.is_i64(), "a whole number stays whole: {max}");
    assert_eq!(undo_count(&harness), steps + 1);
}

#[test]
fn req_editor_122_a_value_is_reset_from_the_menu_of_its_name() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = lamp_shell(&dir);
    let default = serde_json::to_value(PointLight::default()).expect("json");

    harness.get_by_label("Range").click_secondary();
    harness.run();
    harness.get_by_label("Reset to Default").click();
    harness.run();

    let light = light_of(&harness, "Lamp");
    assert_eq!(light["range"], default["range"]);
    assert_eq!(light["intensity"], json!(40.0), "the others stay");
}

#[test]
fn req_editor_122_the_menu_of_a_section_resets_copies_pastes_and_removes() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, lamp) = lamp_shell(&dir);
    let post = super::id(&harness.state().session, "Post");
    let default = serde_json::to_value(PointLight::default()).expect("json");

    open_menu(&mut harness, "Point Light");
    harness.get_by_label("Copy Values").click();
    harness.run();
    harness.state_mut().session.set_selection(vec![post]);
    harness.run();
    open_menu(&mut harness, "Point Light");
    harness.get_by_label("Paste Values").click();
    harness.run();
    assert_eq!(light_of(&harness, "Post"), light_of(&harness, "Lamp"));

    harness.state_mut().session.set_selection(vec![lamp]);
    harness.run();
    open_menu(&mut harness, "Point Light");
    harness.get_by_label("Reset").click();
    harness.run();
    assert_eq!(light_of(&harness, "Lamp"), default);

    open_menu(&mut harness, "Point Light");
    harness.get_by_label("Remove Component").click();
    harness.run();
    let lamp_entity = super::entity(&harness, "Lamp");
    assert!(!lamp_entity.components.contains_key("PointLight"));
}

#[test]
fn req_editor_122_a_click_on_the_header_closes_the_section() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    harness.get_by_label("Health").click();
    harness.run();
    assert!(harness.query_by_label("Health Max").is_none());
    harness.get_by_label("Health").click();
    harness.run();
    harness.get_by_label("Health Max");
}

#[test]
fn req_editor_123_the_search_shows_the_rows_that_match() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);

    harness.get_by_label("Search properties").focus();
    harness.run();
    harness.get_by_label("Search properties").type_text("inten");
    harness.run();
    harness.run();

    harness.get_by_label("Light Intensity");
    assert!(harness.query_by_label("Light Kind").is_none());
    assert!(harness.query_by_label("Health Max").is_none());
    assert!(harness.query_by_label("Health").is_none(), "no row matches");

    // A section whose name matches shows all of its rows.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness
        .get_by_label("Search properties")
        .type_text("health");
    harness.run();
    harness.run();
    harness.get_by_label("Health Max");
    assert!(harness.query_by_label("Light Intensity").is_none());
}

#[test]
fn req_editor_125_the_header_has_the_kind_with_the_id_and_the_tags() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, lamp) = lamp_shell(&dir);
    harness.get_by_label("Kind Light").hover();
    harness.run();
    harness.get_by_label(&format!("Id {lamp}"));
    assert_eq!(value(&harness, "Name"), "Lamp");
    harness.get_by_label("New tag");
}

#[test]
fn req_editor_126_add_component_searches_its_list() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir, &["Crate"]);
    harness.get_by_label("Add Component").click();
    harness.run();
    harness.get_by_label("Engine");
    harness.get_by_label("Search components").focus();
    harness.run();
    harness.get_by_label("Search components").type_text("spot");
    harness.run();

    assert!(harness.query_by_label("Camera").is_none());
    harness.get_by_label("Spot Light").click();
    harness.run();
    let crate_entity = super::entity(&harness, "Crate");
    assert!(crate_entity.components.contains_key("SpotLight"));
    assert!(number(&harness, "Spot Light Range") > 0.0);
}

/// A shell with one entity named `name` with the components `components`, selected.
fn entity_shell(dir: &TempDir, name: &str, components: &[(&str, serde_json::Value)]) -> Shell {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    session.create_entity(name);
    let id = super::id(&session, name);
    let entity = session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(id))
        .expect("the entity exists");
    for (component, data) in components {
        let data = ComponentData(data.clone());
        entity.components.insert((*component).to_owned(), data);
    }
    session.set_selection(vec![id]);
    let mut harness = builder().build_ui_state(
        |ui, shell: &mut EditorShell| shell.ui(ui),
        EditorShell::new(session),
    );
    harness.run();
    harness
}

#[test]
fn req_editor_214_a_component_of_the_game_names_the_kind() {
    let collider = json!({ "shape": { "Box": { "half_extents": [1.0, 1.0, 0.25] } } });
    let cases = [
        // A collider of the game's door is a Door.
        (vec![("Collider", collider), ("Door", json!({}))], "Door"),
        // A character stays a character.
        (
            vec![("CharacterController", json!({})), ("Player", json!({}))],
            "Character",
        ),
        // The first component of the game by name.
        (vec![("Pickup", json!({})), ("Exit", json!({}))], "Exit"),
        // Without one, the engine's kind.
        (
            vec![("Mesh", json!({ "source": { "Primitive": "Cube" } }))],
            "Mesh",
        ),
    ];
    for (components, kind) in cases {
        let dir = TempDir::new().expect("temp dir");
        let harness = entity_shell(&dir, "Thing", &components);
        assert!(
            harness.query_by_label(&format!("Kind {kind}")).is_some(),
            "{components:?} is a {kind}"
        );
    }
}

// REQ-RND-085, criterion 2: the option is a check box, off at first, and one undo step.
#[test]
fn req_rnd_085_the_inspector_offers_to_hide_the_repeats_of_a_material() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = entity_shell(&dir, "Wall", &[("Material", json!({}))]);
    let hidden = |harness: &Shell| {
        let material = &super::entity(harness, "Wall").components["Material"].0;
        material.get("hide_repeats").cloned()
    };
    let label = "Material Hide Repeats";
    assert!(!super::is_checked(&harness, label));
    harness.get_by_label(label).click();
    harness.run();
    assert_eq!(hidden(&harness), Some(json!(true)));
    harness.state_mut().session.undo();
    harness.run();
    assert!(!super::is_checked(&harness, label));
}
