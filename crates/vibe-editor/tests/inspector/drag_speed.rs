//! REQ-EDITOR-272: a drag changes a number field by about a hundredth of its value per
//! point, ten times faster with Ctrl (⌘ on macOS) and ten times slower with Shift; a
//! number at zero by a hundredth of its unit, and the fields of a vector by their largest.

use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use serde_json::json;
use tempfile::TempDir;
use vibe_scene::ComponentData;

use super::{builder, entity, id, session, Shell};
use vibe_editor::shell::EditorShell;

/// The Crate of [`session`] at `position`, with a sun of 100 000 lux and a fog of density
/// 0.01, selected.
fn sky_shell(dir: &TempDir, position: Vec3) -> Shell {
    let mut session = session(dir);
    let crate_id = id(&session, "Crate");
    let entity = session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(crate_id))
        .expect("Crate exists");
    entity.transform.position = position;
    let sun = json!({ "intensity": 100_000.0 });
    let fog = json!({ "enabled": true, "density": 0.01 });
    for (name, data) in [("DirectionalLight", sun), ("FogSettings", fog)] {
        entity
            .components
            .insert(name.to_owned(), ComponentData(data));
    }
    session.set_selection(vec![crate_id]);
    let mut harness = builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// Drags `rect`'s centre sideways by `distance` points in four moves, with `modifiers` held.
fn drag(harness: &mut Shell, start: egui::Pos2, distance: f32, modifiers: Modifiers) {
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(distance * step as f32 / 4.0, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(distance, 0.0));
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
}

/// Drags the field `label` by `distance` points with `modifiers` held.
fn drag_field(harness: &mut Shell, label: &str, distance: f32, modifiers: Modifiers) {
    let start = harness.get_by_label(label).rect().center();
    drag(harness, start, distance, modifiers);
}

fn component_number(harness: &Shell, component: &str, key: &str) -> f64 {
    let data = &entity(harness, "Crate").components[component].0;
    data[key].as_f64().expect("a number")
}

fn sun(harness: &Shell) -> f64 {
    component_number(harness, "DirectionalLight", "intensity")
}

fn position(harness: &Shell) -> Vec3 {
    entity(harness, "Crate").transform.position
}

fn assert_between(value: f64, low: f64, high: f64, what: &str) {
    assert!(
        (low..=high).contains(&value),
        "{what}: {value} is not between {low} and {high}"
    );
}

#[test]
fn req_editor_272_a_small_value_drags_finely() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = sky_shell(&dir, Vec3::ZERO);

    // 50 points: about 1.6 times the density, where 0.1 per point made it 5.01.
    drag_field(&mut harness, "Fog Settings Density", 50.0, Modifiers::NONE);

    let density = component_number(&harness, "FogSettings", "density");
    assert_between(density, 0.014, 0.018, "the fog density");
}

#[test]
fn req_editor_272_a_large_value_drags_by_its_size() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = sky_shell(&dir, Vec3::ZERO);

    // 50 points: about 1.6 times the illuminance, where 0.1 per point added 5 lux.
    drag_field(
        &mut harness,
        "Directional Light Intensity",
        50.0,
        Modifiers::NONE,
    );
    assert_between(sun(&harness), 150_000.0, 170_000.0, "dragged right");

    let mut harness = sky_shell(&dir, Vec3::ZERO);
    drag_field(
        &mut harness,
        "Directional Light Intensity",
        -50.0,
        Modifiers::NONE,
    );
    assert_between(sun(&harness), 55_000.0, 65_000.0, "dragged left");
}

#[test]
fn req_editor_272_zero_and_negative_values() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = sky_shell(&dir, Vec3::ZERO);

    // At zero a position drags by a hundredth of a metre per point.
    drag_field(&mut harness, "Position X", 40.0, Modifiers::NONE);
    let x = f64::from(position(&harness).x);
    assert_between(x, 0.38, 0.42, "x from zero");

    // At -5 by 0.05 m, more away from zero and less towards it.
    let mut harness = sky_shell(&dir, Vec3::new(0.0, -5.0, 0.0));
    drag_field(&mut harness, "Position Y", -50.0, Modifiers::NONE);
    let y = f64::from(position(&harness).y);
    assert_between(y, -8.5, -7.5, "y away from zero");

    let mut harness = sky_shell(&dir, Vec3::new(0.0, -5.0, 0.0));
    drag_field(&mut harness, "Position Y", 50.0, Modifiers::NONE);
    let y = f64::from(position(&harness).y);
    assert_between(y, -3.3, -2.8, "y towards zero");
}

#[test]
fn req_editor_272_shift_is_slower_and_ctrl_faster() {
    let dir = TempDir::new().expect("temp dir");
    let field = "Directional Light Intensity";

    let mut harness = sky_shell(&dir, Vec3::ZERO);
    drag_field(&mut harness, field, 50.0, Modifiers::SHIFT);
    assert_between(sun(&harness), 104_000.0, 106_500.0, "with Shift");

    // Ctrl, which egui calls the command key: ⌘ on macOS.
    let mut harness = sky_shell(&dir, Vec3::ZERO);
    drag_field(&mut harness, field, 50.0, Modifiers::COMMAND);
    assert_between(sun(&harness), 2_000_000.0, 3_000_000.0, "with Ctrl");

    // Both together cancel.
    let mut harness = sky_shell(&dir, Vec3::ZERO);
    drag_field(
        &mut harness,
        field,
        50.0,
        Modifiers::SHIFT | Modifiers::COMMAND,
    );
    assert_between(sun(&harness), 150_000.0, 170_000.0, "with both");
}

#[test]
fn req_editor_272_the_fields_of_a_vector_drag_by_the_largest() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = sky_shell(&dir, Vec3::new(100.0, 0.0, 0.0));

    // Y is zero, but the row's largest is 100 m: a metre per point.
    drag_field(&mut harness, "Position Y", 30.0, Modifiers::NONE);
    let y = f64::from(position(&harness).y);
    assert_between(y, 29.0, 31.0, "y on its field");

    // The strip with the letter of an axis drags its number at the same rate, and the
    // modifiers work on it too.
    let field = harness.get_by_label("Position Z").rect();
    let strip = field.left_center() - egui::vec2(6.0, 0.0);
    drag(&mut harness, strip, 30.0, Modifiers::NONE);
    let z = f64::from(position(&harness).z);
    assert_between(z, 29.0, 31.0, "z on its strip");
    drag(&mut harness, strip, -30.0, Modifiers::SHIFT);
    let z = f64::from(position(&harness).z);
    assert_between(z, 25.5, 27.5, "z on its strip with Shift");
}

#[test]
fn req_editor_281_drags_start_at_the_stored_position() {
    let dir = TempDir::new().expect("temp dir");
    let drag_x = |x| {
        let mut h = sky_shell(&dir, Vec3::new(x, 0., 0.));
        assert_eq!(
            h.get_by_label("Position X").value().as_deref(),
            Some("0.12")
        );
        drag_field(&mut h, "Position X", 30., Modifiers::SHIFT);
        position(&h).x
    };
    let a = drag_x(0.121);
    let b = drag_x(0.124);
    assert!(a > 0.121 && b - a > 0.002, "{a} and {b}");
}
