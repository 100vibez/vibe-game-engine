//! Which entities have a marker in the demo's Courtyard (REQ-EDITOR-149), how a marker
//! follows the distance (REQ-EDITOR-157), and the Gizmos menu (REQ-EDITOR-158). These tests
//! draw nothing: the markers that the pane drew are listed in `ViewportLink::markers`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use vibe_editor::preferences::{IconSize, MarkerGroup};
use vibe_editor::viewport::{AxisView, OrbitCamera};
use vibe_renderer::{Camera, PointLight};
use vibe_scene::SceneDocument;

use super::*;

/// The scene of the demo game with the most entities.
fn courtyard() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    root.join("Content/Scenes/Courtyard.vscene")
}

/// A shell with the Courtyard open, as File > Open opens it: seen from its camera.
fn courtyard_shell(dir: &TempDir) -> Shell {
    let preferences = dir.path().join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_scene(&courtyard());
    assert!(session.active_document().is_some(), "the Courtyard opens");
    harness(session)
}

/// The names of the entities whose marker the pane drew.
fn marked(harness: &Shell) -> BTreeSet<String> {
    let shell = harness.state();
    let document = shell.session.active_document().expect("a scene is open");
    let name = |id| document.get_entity(id).expect("an entity").name.clone();
    let drawn = shell.viewport.markers.drawn.iter();
    drawn.map(|marker| name(marker.entity)).collect()
}

/// The complete list also includes stacked and omitted markers.
fn candidates(shell: &mut Shell) -> BTreeSet<String> {
    shell.key_press(egui::Key::F8);
    shell.run();
    let names = shell
        .query_all_by_label_contains(" · #")
        .filter_map(|row| row.accesskit_node().label())
        .filter_map(|label| {
            label
                .split(" · ")
                .next()?
                .rsplit(" / ")
                .next()
                .map(str::to_owned)
        })
        .collect();
    shell.key_press(egui::Key::Escape);
    shell.run();
    names
}

/// The entities of `document` that draw a mesh or a sprite, or hold one that does.
fn drawing_subtrees(document: &SceneDocument) -> HashSet<Uuid> {
    let draws = |id: Uuid| {
        let entity = document.get_entity(id).expect("an entity");
        entity.components.contains_key("Mesh") || entity.components.contains_key("Sprite")
    };
    let parents: HashMap<Uuid, Uuid> = document
        .entities
        .iter()
        .filter_map(|entity| Some((entity.id, entity.parent?)))
        .collect();
    let mut found = HashSet::new();
    for entity in document.entities.iter().filter(|entity| draws(entity.id)) {
        let mut current = Some(entity.id);
        while let Some(id) = current {
            if !found.insert(id) {
                break;
            }
            current = parents.get(&id).copied();
        }
    }
    found
}

/// No marker sits on an entity that draws or holds what draws.
fn assert_no_marker_on_what_draws(harness: &Shell) {
    let shell = harness.state();
    let document = shell.session.active_document().expect("a scene is open");
    let drawing = drawing_subtrees(document);
    for marker in &shell.viewport.markers.drawn {
        let entity = document.get_entity(marker.entity).expect("an entity");
        assert!(!drawing.contains(&marker.entity), "{} draws", entity.name);
    }
}

#[test]
fn req_editor_149_the_courtyard_has_markers_only_where_nothing_draws() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = courtyard_shell(&dir);
    harness.run();
    assert_no_marker_on_what_draws(&harness);
    let lights = [
        "ArcadeLamp1Light",
        "ArcadeLamp2Light",
        "ArcadeLamp3Light",
        "PassageLamp1Light",
        "PassageLamp2Light",
    ];
    let mut expected: BTreeSet<String> = lights.map(str::to_owned).into();
    expected.insert("Exit".to_owned());
    // The first two lamps of the arcade are beside the camera, out of the picture.
    let default_view: BTreeSet<String> = expected
        .iter()
        .filter(|name| !name.starts_with("ArcadeLamp1") && !name.starts_with("ArcadeLamp2"))
        .cloned()
        .collect();
    assert_eq!(candidates(&mut harness), default_view, "the default view");

    // From above, the whole Courtyard: the sun, the sky, the player and its camera too.
    let camera = &mut harness.state_mut().session.camera;
    camera.target = Vec3::new(0.0, 0.0, -9.0);
    camera.distance = 45.0;
    camera.orthographic = true;
    camera.look_along(AxisView::Top);
    harness.run();
    assert_no_marker_on_what_draws(&harness);
    // The arcade's volume of probes draws nothing either.
    for name in ["Sun", "Sky", "Player", "Camera", "ArcadeProbes"] {
        expected.insert(name.to_owned());
    }
    assert_eq!(candidates(&mut harness), expected, "the Top view");
}

/// A shell with a lamp and a camera at the origin, seen from `distance`.
fn lamp_and_camera(dir: &TempDir, distance: f32) -> Shell {
    let mut session = session(dir, &[]);
    let document = session.active_document_mut().expect("a scene is open");
    let lamp = document.spawn("Lamp").position(0.0, 0.0, 0.0);
    lamp.component("PointLight", &PointLight::default()).build();
    let camera = document.spawn("Camera").position(1.0, 0.0, 0.0);
    camera.camera(Camera::default()).build();
    session.gizmo_mode = GizmoMode::Select;
    session.camera.distance = distance;
    harness(session)
}

/// Clicks the check box of a group of the Gizmos menu, the first of the two nodes with its name
/// (the box and the name beside it).
fn click_group(harness: &mut Shell, group: &str) {
    let node = harness.get_all_by_label(group).next();
    node.unwrap_or_else(|| panic!("the group {group}")).click();
    harness.run();
}

fn radius_of(harness: &Shell, name: &str) -> Option<f32> {
    let lamp = id(harness, name);
    let drawn = &harness.state().viewport.markers.drawn;
    let marker = drawn.iter().find(|marker| marker.entity == lamp);
    marker.map(|marker| marker.radius)
}

#[test]
fn req_editor_157_a_far_marker_is_smaller_and_a_very_far_one_is_not_drawn() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = lamp_and_camera(&dir, 3.0);
    let near = radius_of(&harness, "Lamp").expect("a near marker");
    assert_eq!(near, 11.0, "the full size");
    harness.state_mut().session.camera.distance = 30.0;
    harness.run();
    // At 30 m the lamp and camera now form one stack. Measure the same
    // lamp by itself, retaining the distance and fade checks below.
    harness.get_by_label("2 viewport markers");
    let camera = id(&harness, "Camera");
    harness.state_mut().session.set_hidden(camera, true);
    harness.run();
    let far = radius_of(&harness, "Lamp").expect("a far marker");
    assert!(far < near * 0.85 && far > near * 0.5, "{far}");
    harness.state_mut().session.camera.distance = 120.0;
    harness.run();
    assert_eq!(radius_of(&harness, "Lamp"), None, "faded out");
}

#[test]
fn req_editor_158_the_gizmos_menu_hides_a_group_and_the_choice_is_kept() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = lamp_and_camera(&dir, 3.0);
    click_button(&mut harness, "Gizmos");
    click_group(&mut harness, "Lights");
    assert_eq!(radius_of(&harness, "Lamp"), None, "no light");
    assert!(radius_of(&harness, "Camera").is_some(), "the camera stays");
    harness.get_by_label("Large").click();
    harness.run();
    let large = radius_of(&harness, "Camera").expect("a camera");
    assert!(large > 14.0, "{large}");

    // Kept in the preferences, which a new session reads.
    let path = harness.state().session.preferences_path().to_path_buf();
    let session = EditorSession::with_preferences_path(path);
    let markers = &session.preferences.markers;
    assert!(!markers.shows(MarkerGroup::Lights));
    assert!(markers.shows(MarkerGroup::Cameras));
    assert_eq!(markers.size, IconSize::Large);
}

#[test]
fn req_editor_158_the_gizmos_menu_is_in_the_view_menu_of_a_narrow_pane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = lamp_and_camera(&dir, 3.0);
    harness.set_size(egui::vec2(700.0, 600.0));
    harness.run();
    harness.run();
    click_button(&mut harness, "View");
    click_group(&mut harness, "Cameras");
    assert_eq!(radius_of(&harness, "Camera"), None, "no camera");
    assert!(radius_of(&harness, "Lamp").is_some(), "the lamp stays");
}

#[test]
fn req_editor_157_a_marker_on_the_gizmo_does_not_take_its_click() {
    let dir = TempDir::new().expect("temp dir");
    // From the default distance the X arrow is 1.5 long, over the camera's marker at 1.
    let mut harness = lamp_and_camera(&dir, OrbitCamera::default().distance);
    let (lamp, camera) = (id(&harness, "Lamp"), id(&harness, "Camera"));
    harness.state_mut().session.gizmo_mode = GizmoMode::Translate;
    harness.state_mut().session.set_selection(vec![lamp]);
    harness.run();
    // The X arrow of the gizmo runs over the camera's marker: dragging it moves the lamp.
    drag_in_scene(&mut harness, Vec3::X * 1.0, Vec3::X * 1.5);
    assert_eq!(selection(&harness), [lamp]);
    let moved = transform(&harness, "Lamp").position;
    assert!(moved.x > 0.2, "{moved}");
    assert_ne!(selection(&harness), [camera]);
}

/// How many pixels along the edges of letters and icons may differ between two GPUs.
const TEXT_EDGE_PIXELS: usize = 16;

#[test]
fn req_editor_158_the_gizmos_menu_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, &[]);
    // One group hidden, so that both states of a check box are seen.
    let markers = &mut session.preferences.markers;
    markers.set_shown(MarkerGroup::Audio, false);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 560.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness.get_by_label("Gizmos").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    let options = SnapshotOptions::new().max_failed_pixels(TEXT_EDGE_PIXELS);
    harness.snapshot_options("viewport_gizmos_menu", &options);
}

/// REQ-EDITOR-149 and REQ-EDITOR-110: an entity whose only collider is 2D is a collider, and
/// a character of 2D a character, as of 3D: the wall alone and the character have markers,
/// the shape of the crate, which draws, has none, and the Inspector names their kinds.
#[test]
fn req_editor_149_a_collider_of_2d_has_the_marker_of_one_of_3d() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, &[("Crate", Transform::default())]);
    let crate_id = id_in(&session, "Crate");
    let document = session.active_document_mut().expect("a scene is open");
    let wall = document.spawn("Wall").position(1.5, 0.0, 0.0);
    let collider = serde_json::json!({ "shape": { "Box": { "half_extents": [0.5, 1.0] } } });
    let wall = wall.component("Collider2d", &collider);
    let wall = wall.component("RigidBody2d", &"Fixed").build();
    let shape = document.spawn("Crate Shape").parent(crate_id);
    shape.component("Collider2d", &collider).build();
    let player = document.spawn("Player").position(-1.5, 0.0, 0.0);
    let player = player.component("Collider2d", &collider);
    let player = player.component("CharacterController2d", &serde_json::json!({}));
    let player = player.build();
    session.gizmo_mode = GizmoMode::Select;
    session.camera.distance = 8.0;
    let mut harness = harness(session);

    let expected: BTreeSet<String> = ["Player", "Wall"].map(str::to_owned).into();
    assert_eq!(marked(&harness), expected);
    for (entity, kind) in [(wall, "Kind Collider"), (player, "Kind Character")] {
        harness.state_mut().session.set_selection(vec![entity]);
        harness.run();
        harness.get_by_label(kind);
    }
}
