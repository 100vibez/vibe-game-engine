//! What is drawn over the picture of the scene, and the hit test that follows the meshes and
//! the markers (REQ-EDITOR-071, criteria 4 to 8, REQ-EDITOR-070, criteria 3 and 4,
//! REQ-EDITOR-147, REQ-EDITOR-220 and REQ-EDITOR-286).

use image::RgbaImage;
use vibe_editor::session::{PictureReport, UnreadableFile};
use vibe_editor::shell::theme::tokens::{
    KIND_CAMERA, KIND_GAMEPLAY, KIND_LIGHT, KIND_OTHER, KIND_PHYSICS, KIND_SKY, TEXT_ON_KIND,
    VIEWPORT_SELECTION,
};
use vibe_editor::viewport::OrbitCamera;
use vibe_renderer::{Camera, PointLight};
use vibe_scene::{ComponentType, ComponentTypes, SceneDocument};

use super::*;

/// The colours of the overlays: the selection, and the discs of the markers of a light, a
/// camera and another entity, with their icon and their outline.
const SELECTED: [u8; 3] = rgb(VIEWPORT_SELECTION);
const LIGHT: [u8; 3] = rgb(KIND_LIGHT);
const CAMERA: [u8; 3] = rgb(KIND_CAMERA);
const OTHER: [u8; 3] = rgb(KIND_OTHER);
const DARK: [u8; 3] = rgb(TEXT_ON_KIND);

const fn rgb(colour: egui::Color32) -> [u8; 3] {
    [colour.r(), colour.g(), colour.b()]
}

/// A shell with `scene` open and the Select tool, so that no handle takes a click.
fn shell_with(dir: &TempDir, scene: SceneDocument) -> Shell {
    let mut session = session(dir, &[]);
    *session.active_document_mut().expect("a scene is open") = scene;
    session.gizmo_mode = GizmoMode::Select;
    harness(session)
}

fn click_selects(harness: &mut Shell, point: Vec3, expected: &[Uuid], what: &str) {
    harness.state_mut().session.clear_selection();
    harness.run();
    click_in_scene(harness, point, egui::Modifiers::NONE);
    assert_eq!(selection(harness), expected, "{what}");
}

/// A lamp, a camera and an empty entity in a row.
fn three_without_a_mesh() -> (SceneDocument, [(Vec3, Uuid); 3]) {
    let mut scene = SceneDocument::new("Markers");
    let at = [-2.0, 0.0, 2.0].map(|x| Vec3::new(x, 0.0, 0.0));
    let lamp = scene.spawn("Lamp").position_vec(at[0]);
    let lamp = lamp.component("PointLight", &PointLight::default()).build();
    let camera = scene.spawn("Camera").position_vec(at[1]);
    let camera = camera.camera(Camera::default()).build();
    let empty = scene.spawn_empty("Empty").position_vec(at[2]).build();
    (scene, [(at[0], lamp), (at[1], camera), (at[2], empty)])
}

/// The picture that the window shows, drawn with the editor's painter. The viewport has a
/// dark area in place of the scene.
fn window_picture(session: EditorSession) -> (RgbaImage, egui::Rect, Shell) {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let picture = harness.render().expect("a picture");
    let rect = harness.state().viewport.rect;
    (picture, rect, harness)
}

/// The pixels of one colour within 16 points of `centre`, relative to it.
fn pixels_of(picture: &RgbaImage, centre: egui::Pos2, colour: [u8; 3]) -> Vec<(i32, i32)> {
    let centre = (centre.x.round() as i32, centre.y.round() as i32);
    let near = (-16..=16).flat_map(|x| (-16..=16).map(move |y| (x, y)));
    let has_colour = |(x, y): &(i32, i32)| {
        let pixel = picture.get_pixel((centre.0 + x) as u32, (centre.1 + y) as u32);
        pixel.0.iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 8)
    };
    near.filter(has_colour).collect()
}

#[test]
fn req_editor_071_an_entity_without_a_mesh_has_a_marker() {
    let dir = TempDir::new().expect("temp dir");
    let (scene, entities) = three_without_a_mesh();
    let mut session = session(&dir, &[]);
    session.gizmo_mode = GizmoMode::Select;
    *session.active_document_mut().expect("scene") = scene;
    session.set_selection(vec![entities[1].1]);
    let (picture, _, mut harness) = window_picture(session);

    // Each has the colour of its kind, and the selected one a ring of the selection.
    let centres = entities.map(|(point, _)| screen(&harness, point));
    let discs = [
        pixels_of(&picture, centres[0], LIGHT),
        pixels_of(&picture, centres[1], CAMERA),
        pixels_of(&picture, centres[2], OTHER),
    ];
    assert!(discs.iter().all(|disc| disc.len() > 100), "{discs:?}");
    assert!(pixels_of(&picture, centres[1], SELECTED).len() > 50);
    assert!(pixels_of(&picture, centres[0], SELECTED).is_empty());
    assert!(pixels_of(&picture, centres[2], SELECTED).is_empty());

    // A far marker is smaller (REQ-EDITOR-157).
    harness.state_mut().session.camera.distance = 30.0;
    harness.run();
    let far = harness.render().expect("a picture");
    let centre = screen(&harness, entities[0].0);
    let (near, far) = (discs[0].len(), pixels_of(&far, centre, LIGHT).len());
    assert!(far * 4 < near * 3 && far > 0, "{near} and {far} pixels");
}

/// The disc of a marker has an icon on it in the dark colour of text on a kind, and a ring of
/// the same dark colour that keeps it apart from a bright picture.
#[test]
fn req_editor_147_a_marker_is_an_icon_on_a_disc_with_an_outline() {
    assert_eq!(TEXT_ON_KIND, vibe_editor::shell::theme::tokens::BG_BASE);
    let dir = TempDir::new().expect("temp dir");
    let (scene, entities) = three_without_a_mesh();
    let mut session = session(&dir, &[]);
    session.gizmo_mode = GizmoMode::Select;
    *session.active_document_mut().expect("scene") = scene;
    let (picture, _, harness) = window_picture(session);
    for (point, _) in entities {
        let centre = screen(&harness, point);
        let dark = pixels_of(&picture, centre, DARK);
        let squared = |(x, y): &(i32, i32)| x * x + y * y;
        let icon = dark.iter().filter(|pixel| squared(pixel) <= 8 * 8).count();
        let ring = dark
            .iter()
            .filter(|pixel| squared(pixel) >= 11 * 11)
            .count();
        assert!(icon > 10, "an icon at {centre:?}: {icon} pixels");
        assert!(ring > 30, "a ring at {centre:?}: {ring} pixels");
    }
}

/// A door whose game names its kind, a pressure plate whose game names none, and a collider
/// alone, with the colour each disc has.
#[test]
fn req_editor_220_a_marker_has_the_kind_that_the_game_names() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Game");
    let collider = serde_json::json!({ "shape": { "Box": { "half_extents": [0.5, 0.5, 0.5] } } });
    let at = [-2.0, 0.0, 2.0].map(|x| Vec3::new(x, 0.0, 0.0));
    let parts = [
        (Some("Door"), at[0]),
        (Some("PressurePlate"), at[1]),
        (None, at[2]),
    ];
    for (game, place) in parts {
        let entity = scene.spawn(game.unwrap_or("Wall")).position_vec(place);
        let mut entity = entity.component("Collider", &collider);
        if let Some(game) = game {
            entity = entity.component(game, &serde_json::json!({}));
        }
        entity.build();
    }
    let mut session = session(&dir, &[]);
    session.gizmo_mode = GizmoMode::Select;
    let door = ComponentType::new("Door", serde_json::json!({})).shown_as("door-open", "sky");
    session.set_game_component_types(&ComponentTypes::new([door]));
    *session.active_document_mut().expect("scene") = scene;
    let (picture, _, harness) = window_picture(session);
    let expected = [rgb(KIND_SKY), rgb(KIND_GAMEPLAY), rgb(KIND_PHYSICS)];
    for (point, colour) in at.into_iter().zip(expected) {
        let disc = pixels_of(&picture, screen(&harness, point), colour);
        assert!(
            disc.len() > 100,
            "{colour:?} at {point}: {} pixels",
            disc.len()
        );
    }
}

#[test]
fn req_editor_071_a_click_selects_the_nearest_mesh_or_marker() {
    let dir = TempDir::new().expect("temp dir");
    let (mut scene, entities) = three_without_a_mesh();
    // A ball in front of the empty entity, as the camera sees it, and one behind it.
    let camera = OrbitCamera::default();
    let towards = (camera.eye() - camera.target).normalize();
    let empty = entities[2].0;
    let behind = scene.spawn("Behind").mesh_sphere();
    let behind = behind.position_vec(empty - towards * 2.0).color([1.0; 4]);
    behind.build();
    let mut harness = shell_with(&dir, scene);
    for (point, id) in entities {
        click_selects(&mut harness, point, &[id], "a marker");
    }
    let document = harness.state_mut().session.active_document_mut();
    let document = document.expect("scene");
    let front = document.spawn("Front").mesh_sphere();
    let front = front.position_vec(empty + towards * 2.0).color([1.0; 4]);
    let front = front.build();
    harness.run();
    click_selects(&mut harness, empty, &[front], "the ball in front");
}

#[test]
fn req_editor_071_a_click_follows_the_triangles_of_a_mesh() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Shapes");
    let plane = scene.spawn_plane().scale(3.0, 1.0, 3.0).build();
    let sphere = scene.spawn_sphere().position(0.0, 3.0, 0.0);
    let sphere = sphere.uniform_scale(2.0).build();
    let no_material = scene.spawn("Plain").position(0.0, 0.0, 4.0);
    let no_material = no_material.mesh_cube().build();
    let mut harness = shell_with(&dir, scene);

    click_selects(&mut harness, Vec3::new(1.2, 0.0, 1.2), &[plane], "plane");
    let beside = Vec3::new(2.5, 0.4, -1.3);
    click_selects(&mut harness, beside, &[], "above the plane is nothing");
    // Not at its top, which is under the controls of the pane.
    click_selects(&mut harness, Vec3::new(0.0, 3.2, 0.0), &[sphere], "sphere");
    // The corner of the box around the ball, at the edge that the camera sees.
    let corner = Vec3::new(0.95, 3.95, -0.95);
    click_selects(&mut harness, corner, &[], "the box of a ball is empty");
    // A game does not draw a primitive without a material: it has a marker.
    let at = Vec3::new(0.0, 0.0, 4.0);
    click_selects(&mut harness, at, &[no_material], "its marker");
    let edge = at + Vec3::new(0.4, 0.5, 0.4);
    click_selects(&mut harness, edge, &[], "its cube");
}

#[test]
fn req_editor_071_a_model_is_hit_where_its_file_has_triangles() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = crate::support::demo::session(&dir);
    session.new_scene();
    session.gizmo_mode = GizmoMode::Select;
    let document = session.active_document_mut().expect("scene");
    // A square that is two units wide and stands upright.
    let panel = document.spawn("Panel").position(0.0, 1.0, 0.0);
    let panel = panel.mesh_asset(crate::support::demo::MODEL).build();
    let missing = document.spawn("Missing").position(4.0, 0.0, 0.0);
    let missing = missing.mesh_asset("models/missing.glb").build();
    let mut harness = harness(session);

    let corner = Vec3::new(0.9, 1.9, 0.0);
    click_selects(&mut harness, corner, &[panel], "the corner of the model");
    let outside = Vec3::new(1.4, 1.9, 0.0);
    click_selects(&mut harness, outside, &[], "beside the model");
    // Its file shows both sides.
    harness.state_mut().session.camera.yaw += std::f32::consts::PI;
    click_selects(&mut harness, corner, &[panel], "from behind");
    harness.state_mut().session.camera.yaw -= std::f32::consts::PI;

    // Focus fits the model in the view, not a cube of one unit.
    harness.state_mut().session.set_selection(vec![panel]);
    assert!(harness.state_mut().session.focus_on_selection());
    let camera = harness.state().session.camera.clone();
    assert_near(camera.target, Vec3::Y, 1e-4);
    let radius = 2.0_f32.sqrt();
    assert!(camera.distance > radius / (camera.fov / 2.0).sin());

    // The renderer says that a file cannot be read: the entity gets a marker.
    harness.state_mut().session.camera.reset();
    let at = Vec3::X * 4.0;
    click_selects(&mut harness, at, &[], "nothing is drawn yet");
    let unreadable = UnreadableFile {
        name: "models/missing.glb".to_string(),
        reason: "no such file".to_string(),
    };
    let report = PictureReport {
        unreadable: vec![unreadable],
        ..Default::default()
    };
    assert!(harness.state_mut().session.report_picture(report));
    click_selects(&mut harness, at, &[missing], "its marker");
}

#[test]
fn req_editor_071_the_gizmo_is_over_the_mesh_and_the_marker() {
    use vibe_editor::session::ViewMode;
    for mode in [ViewMode::Lit, ViewMode::Unlit, ViewMode::Wireframe] {
        gizmo_over_marker(mode);
    }
}
fn gizmo_over_marker(mode: vibe_editor::session::ViewMode) {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let lamp = scene.spawn("Lamp");
    let lamp = lamp.component("PointLight", &PointLight::default()).build();
    // A marker under the arrow of the X axis, and a cube that hides it from the camera.
    let other = scene.spawn_empty("Other").position(0.9, 0.0, 0.0);
    other.build();
    let towards = Vec3::new(1.0, 0.8, 1.0).normalize();
    let cube = scene.spawn_cube().position_vec(towards * 4.0);
    cube.uniform_scale(1.5).build();
    let mut session = session(&dir, &[]);
    *session.active_document_mut().expect("scene") = scene;
    session.set_selection(vec![lamp]);
    session.view_mode = mode;
    let (picture, _, mut harness) = window_picture(session);

    let on_arrow = Vec3::X * 0.9;
    let at = screen(&harness, on_arrow);
    let pixel = picture
        .get_pixel(at.x.round() as u32, at.y.round() as u32)
        .0;
    assert!(pixel[0] > 150 && pixel[1] < 100, "{pixel:?} is not red");
    click_in_scene(&mut harness, on_arrow, egui::Modifiers::NONE);
    assert_eq!(selection(&harness), [lamp], "a click on a handle");
}

#[test]
fn req_editor_071_play_mode_has_no_markers() {
    let dir = TempDir::new().expect("temp dir");
    let (scene, entities) = three_without_a_mesh();
    let mut session = session(&dir, &[]);
    *session.active_document_mut().expect("scene") = scene;
    assert!(session.play());
    let (picture, _, mut harness) = window_picture(session);
    for (point, _) in entities {
        let at = screen(&harness, point);
        for colour in [LIGHT, CAMERA, OTHER] {
            assert!(pixels_of(&picture, at, colour).is_empty());
        }
        click_selects(&mut harness, point, &[], "a marker in play mode");
    }
    assert!(harness.state_mut().session.stop());
    click_selects(&mut harness, entities[2].0, &[entities[2].1], "after it");
}

#[test]
fn req_editor_071_the_grid_button_turns_the_grid_on_and_off() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    assert!(harness.state().session.show_grid);
    assert!(is_shown_selected(&harness, "Show grid"));
    click_button(&mut harness, "Show grid");
    assert!(!harness.state().session.show_grid);
    assert!(!is_shown_selected(&harness, "Show grid"));
    click_button(&mut harness, "Show grid");
    assert!(harness.state().session.show_grid);
}

#[test]
fn req_editor_070_what_is_left_out_is_said_in_the_viewport_and_cannot_be_hit() {
    let dir = TempDir::new().expect("temp dir");
    let entities = [
        ("One", Transform::IDENTITY),
        ("Two", Transform::from_xyz(2.0, 0.0, 0.0)),
        ("Three", Transform::from_xyz(-2.0, 0.0, 0.0)),
    ];
    let mut session = session(&dir, &entities);
    session.gizmo_mode = GizmoMode::Select;
    let mut harness = harness(session);
    let ids = entities.map(|(name, _)| id(&harness, name));
    let text = "2 entities are not drawn";
    assert!(harness.query_by_label(text).is_none());

    // The viewport is drawn with room for one entity.
    let mut viewport = crate::support::viewport::Viewport::new();
    viewport.target.set_room(Some(1));
    assert!(viewport.draw(harness.state_mut()));
    harness.run();
    assert!(harness.query_by_label(text).is_some());
    for (index, (_, place)) in entities.iter().enumerate() {
        let expected = if index == 0 { &ids[..1] } else { &[] };
        click_selects(&mut harness, place.position, expected, "with no room");
    }
    let warning = "2 entities are not drawn. The GPU has no room";
    assert!(crate::support::console_has(&mut harness, warning));

    viewport.target.set_room(None);
    assert!(viewport.draw(harness.state_mut()));
    harness.run();
    assert!(harness.query_by_label(text).is_none());
    click_selects(&mut harness, Vec3::X * 2.0, &ids[1..2], "with room");
}

/// The window shows the colours of the engine's picture as they are.
#[test]
fn req_editor_068_the_pane_shows_the_picture_unchanged() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir, &[("Cube", Transform::IDENTITY)]);
    session.show_grid = false;
    let builder = || {
        Harness::builder()
            .with_size(SIZE)
            .with_context_setup(install_theme)
    };
    let ui = |ui: &mut egui::Ui, shell: &mut EditorShell| shell.ui(ui);
    let mut harness = builder().build_ui_state(ui, EditorShell::new(session));
    harness.run();
    let mut shell = harness.into_state();
    let mut renderer = crate::support::painter::renderer();
    let picture = renderer.draw_viewport(&mut shell);
    let mut harness = builder().renderer(renderer).build_ui_state(ui, shell);
    harness.run();
    let window = harness.render().expect("a picture");
    let corner = harness.state().viewport.rect.min;
    // Away from the edges of the cube, where the pane can be a part of a pixel off, and from
    // the controls over the picture (REQ-EDITOR-140).
    let (width, height) = picture.dimensions();
    for (x, y) in [
        (30, height - 30),
        (width / 2, height - 20),
        (width / 2, height / 2),
    ] {
        let shown = window.get_pixel(corner.x.round() as u32 + x, corner.y.round() as u32 + y);
        let drawn = picture.get_pixel(x, y);
        let same = shown.0.iter().zip(drawn.0).all(|(a, b)| a.abs_diff(b) <= 3);
        assert!(same, "({x}, {y}) is {shown:?} and not {drawn:?}");
    }
}

#[test]
fn req_editor_286_badge_count_and_ring_are_inside_the_painted_bounds() {
    let dir = TempDir::new().expect("dir");
    let mut scene = session(&dir, &[]);
    let doc = scene.active_document_mut().expect("scene");
    for i in 0..100 {
        doc.spawn(format!("Item {i}")).build();
    }
    scene.gizmo_mode = GizmoMode::Select;
    scene.set_selection(vec![id_in(&scene, "Item 1")]);
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(scene),
        );
    h.run();
    let bounds = h.get_by_label("100 viewport markers").rect();
    let img = h.render().expect("offscreen picture");
    let p = bounds.center();
    let pixel = |x: i32, y: i32| {
        img.get_pixel((p.x as i32 + x) as u32, (p.y as i32 + y) as u32)
            .0
    };
    let orange = |p: [u8; 4]| p[0] > 220 && p[1] > 130 && p[1] < 190 && p[2] < 80;
    assert!(orange(pixel(0, -11)) && orange(pixel(0, 10)));
    assert!(orange(pixel(-17, 0)) && orange(pixel(16, 0)));
    assert!(!orange(pixel(-20, 0)) && !orange(pixel(19, 0)));
    assert!(h.output().shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t)
        if t.galley.text()=="99+" && bounds.contains_rect(egui::Rect::from_min_size(t.pos,t.galley.size())))));
    let fill = pixel(-12, -7);
    assert!(fill[0] < 30 && fill[1] < 30 && fill[2] < 30 && fill[3] == 255);
}
