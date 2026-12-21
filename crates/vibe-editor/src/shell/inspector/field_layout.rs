//! Exercise the real panes at fixed logical widths, independent of docking.
use super::*;
use crate::shell::install_theme;
use egui_kittest::{kittest::Queryable, Harness};
use tempfile::TempDir;

#[test]
fn req_editor_281_environment_units_align_at_three_widths() {
    for width in [250., 320., 480.] {
        let dir = TempDir::new().expect("temp dir");
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
        session.new_daylight_scene();
        // Only a sky with a picture has a Rotation field.
        let sky = session
            .scene_environment()
            .expect("environment")
            .sky
            .expect("sky");
        let scene = session.active_document_mut().expect("scene");
        let entity = scene.get_entity_mut(sky).expect("sky entity");
        entity.components.get_mut("Skybox").expect("skybox").0["picture"] =
            serde_json::json!(dir.path().join("sky.hdr"));
        let mut state = EnvironmentState::default();
        let mut h = Harness::builder()
            .with_context_setup(install_theme)
            .with_size(egui::vec2(width, 950.))
            .build_ui(|ui| {
                environment::show(ui, &mut session, &mut state);
            });
        h.run();
        let x = h.get_by_label("Directional Light Intensity").rect().right();
        h.get_by_label("Add Ambient Light").click();
        h.run();
        for name in [
            "Ambient Light Intensity",
            "Directional Light Intensity",
            "Skybox Intensity",
            "Skybox Rotation",
            "Camera Exposure EV100",
            "Sun Elevation",
        ] {
            let rect = h.get_by_label(name).rect();
            assert!(
                (rect.right() - x).abs() <= 1.,
                "{name} {width} {rect:?} {x}"
            );
        }
        let start = h.get_by_label("cd/m²").rect().left();
        assert!(start > x);
        for unit in ["lux", "cd/m²", "×", "°"] {
            let label = h.query_all_by_label(unit).next().expect("unit").rect();
            assert!(
                (label.left() - start).abs() <= 1. && label.right() <= width,
                "{unit} {label:?}"
            );
        }
    }
}

#[test]
fn req_editor_281_inspector_preserves_gate_and_unitless_vector_space() {
    for width in [250., 320., 480.] {
        let dir = TempDir::new().expect("temp dir");
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
        session.new_scene();
        session.create_entity("Gate");
        let gate = &mut session.active_document_mut().expect("scene").entities[0];
        gate.transform.position.z = -16.25;
        let id = gate.id;
        session.set_selection(vec![id]);
        assert!(session.add_component(id, NewComponent::PointLight));
        let mut state = InspectorState::default();
        let mut assets = crate::shell::assets::AssetsState::default();
        let mut h = Harness::builder()
            .with_context_setup(install_theme)
            .with_size(egui::vec2(width, 950.))
            .build_ui(|ui| {
                show(ui, &mut session, &mut state, &mut assets);
            });
        h.run();
        let right = |label: &str| h.get_by_label(label).rect().right();
        assert!((right("Point Light Intensity") - right("Point Light Range")).abs() <= 1.);
        assert!(right("Position Z") > right("Point Light Intensity"));
        if width >= 320. {
            assert_eq!(
                h.get_by_label("Position Z").value().as_deref(),
                Some("-16.25")
            );
        }
    }
}

#[test]
fn req_editor_281_long_unit_is_elided_and_the_column_stays_fixed() {
    let long = "metres per second squared";
    let mut h = Harness::builder()
        .with_context_setup(install_theme)
        .with_size(egui::vec2(320., 200.))
        .build_ui(|ui| {
            for unit in ["lux", "cd/m²", "N·s", long] {
                ui.horizontal(|ui| {
                    values::with_unit(ui, unit, fill);
                });
            }
        });
    h.run();
    for short in ["cd/m²", "N·s"] {
        assert!(h.output().shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == short && !t.galley.elided)
        }), "{short}");
    }
    let unit = h.get_by_label(long).rect();
    assert!((h.get_by_label("lux").rect().left() - unit.left()).abs() <= 1.);
    assert!(unit.width() <= 39.);
    assert!(h
        .output()
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.elided)));
}

fn fill(ui: &mut egui::Ui) {
    ui.allocate_space(egui::vec2(ui.available_width(), 20.));
}
