//! Tests of the Hierarchy pane with no window (REQ-EDITOR-006 to REQ-EDITOR-010).
//!
//! Rows are found by the entity's name, as a user reads them.

use egui_kittest::kittest::{AccessKitNode, NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};

type Shell = Harness<'static, EditorShell>;

/// A shell with the scene: Cube (parent of Wheel), Sphere, Light.
fn shell(dir: &TempDir) -> Shell {
    shell_with_step(dir, 0.25)
}

/// The session behind every test: Cube (parent of Wheel), Sphere, Light.
fn session(dir: &TempDir) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.new_scene();
    for name in ["Cube", "Wheel", "Sphere", "Light"] {
        session.create_entity(name);
    }
    let (cube, wheel) = (id(&session, "Cube"), id(&session, "Wheel"));
    session.reparent(&[wheel], Some(cube));
    session
}

/// The same shell, with `step_dt` seconds of simulated time for each frame.
fn shell_with_step(dir: &TempDir, step_dt: f32) -> Shell {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_step_dt(step_dt)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session(dir)),
        );
    harness.run();
    harness
}

fn is_shown_selected(harness: &Shell, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    toggled == Some(egui::accesskit::Toggled::True)
}

fn id(session: &EditorSession, name: &str) -> Uuid {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .unwrap_or_else(|| panic!("entity {name} exists"))
        .id
}

fn names(harness: &Shell) -> Vec<String> {
    let document = harness.state().session.active_document().expect("scene");
    document.entities.iter().map(|e| e.name.clone()).collect()
}

fn parent_name(harness: &Shell, name: &str) -> Option<String> {
    let document = harness.state().session.active_document().expect("scene");
    let entity = document.get_entity(id(&harness.state().session, name))?;
    let parent = document.get_entity(entity.parent?)?;
    Some(parent.name.clone())
}

fn selected_names(harness: &Shell) -> Vec<String> {
    let session = &harness.state().session;
    let document = session.active_document().expect("scene");
    session
        .selection()
        .iter()
        .filter_map(|&id| document.get_entity(id))
        .map(|entity| entity.name.clone())
        .collect()
}

fn click(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

fn right_click(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click_secondary();
    harness.run();
}

/// Drags the row `from` and drops it at `to`.
fn drag(harness: &mut Shell, from: &str, to: egui::Pos2) {
    let start = harness.get_by_label(from).rect().center();
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    harness.hover_at(start.lerp(to, 0.5));
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
}

// --- REQ-EDITOR-006: the tree -------------------------------------------------------------

#[test]
fn req_editor_006_children_are_listed_under_their_parent() {
    let dir = TempDir::new().expect("temp dir");
    let harness = shell(&dir);

    let x = |label: &str| harness.get_by_label(label).rect().left();
    let y = |label: &str| harness.get_by_label(label).rect().top();
    assert!(x("Wheel") > x("Cube"), "a child is indented");
    assert_eq!(x("Cube"), x("Sphere"));
    assert!(y("Cube") < y("Wheel") && y("Wheel") < y("Sphere") && y("Sphere") < y("Light"));
}

#[test]
fn req_editor_006_the_arrow_hides_and_shows_children() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    assert!(harness.query_by_label("Collapse Sphere").is_none());

    click(&mut harness, "Collapse Cube");
    assert!(harness.query_by_label("Wheel").is_none());

    click(&mut harness, "Expand Cube");
    harness.get_by_label("Wheel");
}

#[test]
fn req_editor_006_the_tree_follows_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    harness.state_mut().session.create_entity("Camera");
    harness.run();
    harness.get_by_label("Camera");

    harness.state_mut().session.undo();
    harness.run();
    assert!(harness.query_by_label("Camera").is_none());
}

#[test]
fn req_editor_006_without_a_scene_the_pane_says_so() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    assert_eq!(harness.query_all_by_label("No scene is open").count(), 2);
}

#[test]
fn req_editor_006_the_tree_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .wgpu()
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session(&dir)),
        );
    harness.run();
    harness.get_by_label("Sphere").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    harness.snapshot("hierarchy_tree");
}

// --- REQ-EDITOR-007: selecting ------------------------------------------------------------

#[test]
fn req_editor_007_a_click_selects_one_entity() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    click(&mut harness, "Sphere");
    assert_eq!(selected_names(&harness), ["Sphere"]);
    assert!(is_shown_selected(&harness, "Sphere"));
    assert!(!is_shown_selected(&harness, "Light"));

    click(&mut harness, "Light");
    assert_eq!(selected_names(&harness), ["Light"]);
    assert!(!is_shown_selected(&harness, "Sphere"));
}

#[test]
fn req_editor_007_ctrl_click_adds_and_removes() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");

    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();
    assert_eq!(selected_names(&harness), ["Cube", "Light"]);

    harness
        .get_by_label("Cube")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();
    assert_eq!(selected_names(&harness), ["Light"]);
}

#[test]
fn req_editor_007_shift_click_selects_the_rows_between() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Wheel");

    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(selected_names(&harness), ["Wheel", "Sphere", "Light"]);

    // The range starts at the last plain click, also when going up.
    harness
        .get_by_label("Cube")
        .click_modifiers(egui::Modifiers::SHIFT);
    harness.run();
    assert_eq!(selected_names(&harness), ["Cube", "Wheel"]);
}

#[test]
fn req_editor_007_a_click_under_the_rows_clears_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");

    let below = harness.get_by_label("Light").rect().center() + egui::vec2(0.0, 200.0);
    harness.hover_at(below);
    harness.drag_at(below);
    harness.drop_at(below);
    harness.run();

    assert!(selected_names(&harness).is_empty());
}

// --- REQ-EDITOR-008: renaming -------------------------------------------------------------

/// Whether `node` is the rename field of the Hierarchy. The Inspector's field is "Name".
fn is_rename_field(node: &AccessKitNode<'_>) -> bool {
    node.role() == egui::accesskit::Role::TextInput
        && node.label().as_deref() == Some("Entity name")
}

/// Opens the rename field of `name` from the context menu and replaces its text.
fn rename_to(harness: &mut Shell, name: &str, text: &str) {
    right_click(harness, name);
    click(harness, "Rename");
    harness.get_by(is_rename_field).focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by(is_rename_field).type_text(text);
    harness.run();
}

#[test]
fn req_editor_008_enter_commits_a_rename_that_can_be_undone() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    rename_to(&mut harness, "Sphere", "Planet");
    harness.key_press(egui::Key::Enter);
    harness.run();

    assert_eq!(names(&harness), ["Cube", "Wheel", "Planet", "Light"]);
    harness.get_by_label("Planet");
    assert!(harness.query_by(is_rename_field).is_none());

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(names(&harness), ["Cube", "Wheel", "Sphere", "Light"]);
}

#[test]
fn req_editor_008_a_click_elsewhere_commits_a_rename() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    rename_to(&mut harness, "Sphere", "Planet");
    click(&mut harness, "Light");

    assert_eq!(names(&harness), ["Cube", "Wheel", "Planet", "Light"]);
}

#[test]
fn req_editor_008_escape_cancels_a_rename() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    rename_to(&mut harness, "Sphere", "Planet");
    harness.key_press(egui::Key::Escape);
    harness.run();

    assert_eq!(names(&harness), ["Cube", "Wheel", "Sphere", "Light"]);
    assert!(!harness.state().session.can_redo());
    harness.get_by_label("Sphere");
}

#[test]
fn req_editor_008_an_empty_name_is_refused() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    rename_to(&mut harness, "Sphere", "   ");
    harness.key_press(egui::Key::Enter);
    harness.run();

    assert_eq!(names(&harness), ["Cube", "Wheel", "Sphere", "Light"]);
}

#[test]
fn req_editor_008_a_double_click_starts_a_rename() {
    let dir = TempDir::new().expect("temp dir");
    // Two clicks 0.05 s apart: within the double-click time.
    let mut harness = shell_with_step(&dir, 0.05);

    harness.get_by_label("Light").click();
    harness.step();
    harness.get_by_label("Light").click();
    harness.run();

    harness.get_by(is_rename_field);
}

// --- REQ-EDITOR-009: moving under another parent --------------------------------------------

#[test]
fn req_editor_009_a_drop_on_a_row_makes_it_the_parent() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    assert_eq!(parent_name(&harness, "Light"), None);

    let target = harness.get_by_label("Sphere").rect().center();
    drag(&mut harness, "Light", target);
    assert_eq!(parent_name(&harness, "Light").as_deref(), Some("Sphere"));
    let x = |label: &str| harness.get_by_label(label).rect().left();
    assert!(
        x("Light") > x("Sphere"),
        "the moved row is shown as a child"
    );

    harness.state_mut().session.undo();
    harness.run();
    assert_eq!(parent_name(&harness, "Light"), None);
}

#[test]
fn req_editor_009_a_drop_under_the_rows_makes_a_root() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    assert_eq!(parent_name(&harness, "Wheel").as_deref(), Some("Cube"));

    let below = harness.get_by_label("Light").rect().center() + egui::vec2(0.0, 200.0);
    drag(&mut harness, "Wheel", below);

    assert_eq!(parent_name(&harness, "Wheel"), None);
}

#[test]
fn req_editor_009_an_entity_cannot_go_under_its_own_child() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    let target = harness.get_by_label("Wheel").rect().center();
    drag(&mut harness, "Cube", target);

    assert_eq!(parent_name(&harness, "Cube"), None);
    assert_eq!(parent_name(&harness, "Wheel").as_deref(), Some("Cube"));
    // No undo step was added: one undo takes back the last step of the set-up.
    harness.state_mut().session.undo();
    assert_eq!(parent_name(&harness, "Wheel"), None);
}

#[test]
fn req_editor_009_a_drag_of_a_selected_row_moves_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Sphere");
    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();

    let target = harness.get_by_label("Cube").rect().center();
    drag(&mut harness, "Light", target);

    assert_eq!(parent_name(&harness, "Sphere").as_deref(), Some("Cube"));
    assert_eq!(parent_name(&harness, "Light").as_deref(), Some("Cube"));
}

// --- REQ-EDITOR-010: the context menu -------------------------------------------------------

#[test]
fn req_editor_010_the_menu_acts_on_the_row_under_the_pointer() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Cube");

    right_click(&mut harness, "Sphere");
    assert_eq!(selected_names(&harness), ["Sphere"]);
    click(&mut harness, "Delete");

    assert_eq!(names(&harness), ["Cube", "Wheel", "Light"]);
    assert!(selected_names(&harness).is_empty());
}

#[test]
fn req_editor_010_a_right_click_on_a_selected_row_keeps_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);
    click(&mut harness, "Sphere");
    harness
        .get_by_label("Light")
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();

    right_click(&mut harness, "Light");
    assert_eq!(selected_names(&harness), ["Sphere", "Light"]);
    click(&mut harness, "Delete");

    assert_eq!(names(&harness), ["Cube", "Wheel"]);
}

#[test]
fn req_editor_010_copy_paste_and_duplicate() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    assert!(harness.get_by_label("Paste").accesskit_node().is_disabled());
    click(&mut harness, "Copy");

    right_click(&mut harness, "Light");
    click(&mut harness, "Paste");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("Sphere (Copy)")
    );
    assert_eq!(selected_names(&harness), ["Sphere (Copy)"]);

    right_click(&mut harness, "Light");
    click(&mut harness, "Duplicate");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("Light (Copy)")
    );
}

#[test]
fn req_scene_013_create_plane_from_the_menu_adds_a_mesh_and_a_material() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    click(&mut harness, "Create");
    click(&mut harness, "Plane");

    let document = harness
        .state()
        .session
        .active_document()
        .expect("a scene is active");
    let created = document.entities.last().expect("an entity was created");
    assert_eq!(created.name, "Plane");
    assert!(created.components.contains_key("Mesh"));
    assert!(created.components.contains_key("Material"));
}

#[test]
fn req_editor_010_create_from_the_menu_of_a_row_and_of_the_empty_area() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell(&dir);

    right_click(&mut harness, "Sphere");
    click(&mut harness, "Create");
    click(&mut harness, "Plane");
    assert_eq!(names(&harness).last().map(String::as_str), Some("Plane"));
    assert_eq!(parent_name(&harness, "Plane"), None);

    let below = harness.get_by_label("Plane").rect().center() + egui::vec2(0.0, 200.0);
    harness.hover_at(below);
    harness.event(egui::Event::PointerButton {
        pos: below,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: below,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness.query_by_label("Delete").is_none());
    assert!(harness.query_by_label("Rename").is_none());
    click(&mut harness, "Create");
    click(&mut harness, "Empty Entity");
    assert_eq!(
        names(&harness).last().map(String::as_str),
        Some("New Entity")
    );
}
