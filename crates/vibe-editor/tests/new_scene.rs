//! A new scene starts with a sun, a sky and a camera exposed for them (REQ-EDITOR-097), and
//! an empty scene stays a choice (REQ-EDITOR-098). It starts with the view of the viewport's
//! camera that has the horizon in the upper part of the picture (REQ-EDITOR-170).
//!
//! The limits of the light come from the clear-sky model of the European Solar Radiation
//! Atlas (Rigollier et al. 2000), which the daylight tests of the engine use
//! (`crates/vibe-engine/tests/render_features/daylight.rs`). With the sun of a new scene,
//! 47.9 degrees above the horizon, and a Linke turbidity from 2.5 to 4.5, the model gives a
//! horizontal surface 0.117 to 0.295 of the irradiance of the sun on it as the light of the
//! sky; with 1.1 times the luminous efficacy for the light of the sky (Kinghorn and Muneer,
//! in the annex to CIBSE Guide A, 2015), that is 0.13 to 0.33 in illuminance.

use std::f32::consts::PI;
use std::time::Instant;

use glam::camera::rh::proj::directx::perspective;
use glam::camera::rh::view::look_at_mat4;
use glam::Vec3;
use image::{Rgba32FImage, RgbaImage};
use tempfile::TempDir;
use vibe_editor::scene::starter::{
    CAMERA_FOV_DEGREES, CAMERA_POSITION, CAMERA_TARGET, FLOOR_ALBEDO, SUN_DIRECTION, SUN_LUX,
};
use vibe_editor::session::{EditorSession, SaveOutcome};
use vibe_editor::shell::EditorShell;
use vibe_editor::viewport::OrbitCamera;
use vibe_engine::core::{Clock, FixedTime, Transform};
use vibe_engine::physics::CharacterState;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{CameraExposure, Material};
use vibe_engine::Game;
use vibe_scene::{EntityIdMap, RigidBodyType, SceneBuilderExt, SceneDocument};

use crate::support::demo::matte;
use crate::support::viewport::{save, shell_with, Viewport, SIZE};
use crate::support::{click_menu, harness_of, session, Shell};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

/// The part of the light of the sun on a horizontal surface that the sky adds, with the sun
/// of a new scene: from a Linke turbidity of 2.5 to one of 4.5.
const SKY_PART: [f32; 2] = [0.13, 0.33];

/// The albedo of the floor of a new scene.
const ALBEDO: f32 = FLOOR_ALBEDO;
/// The albedo of the box.
const BOX_ALBEDO: f32 = 0.6;

/// The scene that File > New Scene makes.
fn new_scene(session: &mut EditorSession) -> SceneDocument {
    session.new_daylight_scene();
    session.active_document().expect("a scene is open").clone()
}

/// A new scene with what a user places first: a box of one metre on its floor.
fn with_a_box(mut scene: SceneDocument) -> SceneDocument {
    let cube = scene.spawn_cube().position(0.0, 0.5, 0.0);
    let grey = Material {
        roughness: 1.0,
        ..matte(BOX_ALBEDO, BOX_ALBEDO, BOX_ALBEDO)
    };
    cube.material(grey).build();
    scene
}

/// The light and the picture that the scene's camera draws, with the configuration of the
/// editor's viewport.
fn pictures_of(scene: SceneDocument) -> (Rgba32FImage, RgbaImage) {
    crate::support::gpu_driver::keep_driver_loaded();
    let config = vibe_editor::window::viewport_config();
    let mut renderer = HeadlessRenderer::new(scene, config, WIDTH, HEIGHT).expect("a renderer");
    let picture = renderer.render(2).expect("a picture");
    save("new_scene", &picture);
    (renderer.render_hdr(1).expect("the light"), picture)
}

/// The pixel that shows a point of the world to the scene's camera.
fn pixel(point: Vec3) -> (u32, u32) {
    let view = look_at_mat4(CAMERA_POSITION, CAMERA_TARGET, Vec3::Y);
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let fov = CAMERA_FOV_DEGREES.to_radians();
    let projection = perspective(fov, aspect, 0.1, 1000.0);
    let at = (projection * view).project_point3(point);
    (
        ((at.x * 0.5 + 0.5) * WIDTH as f32) as u32,
        ((0.5 - at.y * 0.5) * HEIGHT as f32) as u32,
    )
}

/// The luminance at a point of the world, in cd/m²: the average of a block of 5 by 5 pixels,
/// divided by the exposure of a sunny day.
fn luminance(light: &Rgba32FImage, point: Vec3) -> f32 {
    luminance_at(light, pixel(point))
}

/// The luminance around a pixel, in cd/m².
fn luminance_at(light: &Rgba32FImage, (x, y): (u32, u32)) -> f32 {
    let mut sum = 0.0;
    for py in y - 2..=y + 2 {
        for px in x - 2..=x + 2 {
            let [r, g, b, _] = light.get_pixel(px, py).0;
            sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        }
    }
    sum / 25.0 / CameraExposure::new(CameraExposure::SUNNY).exposure()
}

/// REQ-EDITOR-097: the floor of a new scene and a box placed on it are lit by its sun and its
/// sky within the limits of a clear day, seen from the scene's camera.
#[test]
fn req_editor_097_a_new_scene_is_lit_by_a_clear_day() {
    let dir = TempDir::new().expect("temp dir");
    let scene = with_a_box(new_scene(&mut session(&dir)));
    let (light, picture) = pictures_of(scene);
    let lit_floor = luminance(&light, Vec3::new(1.5, 0.0, 1.5));
    let shaded_floor = luminance(&light, Vec3::new(-0.9, 0.0, 0.75));
    let top = luminance(&light, Vec3::new(0.0, 1.0, 0.0));
    let sunlit_side = luminance(&light, Vec3::new(0.5, 0.5, 0.0));
    let shaded_side = luminance(&light, Vec3::new(0.0, 0.5, 0.5));
    let sky = luminance_at(&light, (WIDTH / 2, 10));

    // The sun gives the floor the luminance of its illuminance, a E / pi (REQ-RND-047).
    let from_sun = (lit_floor - shaded_floor) * PI / ALBEDO;
    let expected = SUN_LUX * -SUN_DIRECTION.normalize().y;
    let error = (from_sun / expected - 1.0).abs();
    assert!(
        error < 0.1,
        "the sun gives {from_sun} lux, {expected} expected"
    );
    // The shadow of the box has the light of the sky, with at least half of the sky open.
    let part = shaded_floor / (lit_floor - shaded_floor);
    let limits = [0.5 * SKY_PART[0], SKY_PART[1]];
    assert!(
        (limits[0]..=limits[1]).contains(&part),
        "the sky adds {part} of the light of the sun, {limits:?} expected"
    );
    // The faces of the box: those in the sun are brighter than the one in the shade, as in
    // the courtyard of the daylight tests; the face in the shade still has a quarter of the
    // least light of the sky, that of the half of the sky it faces.
    for (face, value) in [("top", top), ("side in the sun", sunlit_side)] {
        assert!(
            value > 1.5 * shaded_side,
            "{face} {value}, shade {shaded_side}"
        );
    }
    let shade_lux = shaded_side * PI / BOX_ALBEDO;
    let least = 0.25 * SKY_PART[0] * expected;
    assert!(
        shade_lux > least,
        "the shade has {shade_lux} lux, {least} at least"
    );
    assert!(lit_floor > sky, "floor in the sun {lit_floor}, sky {sky}");
    assert_not_white(&picture, Vec3::new(0.0, 1.0, 0.0));
    assert_not_white(&picture, Vec3::new(1.5, 0.0, 1.5));
}

/// REQ-EDITOR-097, criterion 6: a box and a character dropped into a new scene land on its
/// floor when a game runs the scene, and stay on it.
#[test]
fn req_editor_097_what_falls_in_a_new_scene_lands_on_its_floor() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = new_scene(&mut session(&dir));
    let box_ = scene.spawn_cube().position(3.0, 3.0, 0.0);
    let box_ = box_
        .rigid_body(RigidBodyType::Dynamic)
        .collider_box(0.5, 0.5, 0.5);
    let box_ = box_.build();
    let player = scene.spawn("Player").position(-3.0, 2.0, 0.0);
    let player = player.rigid_body(RigidBodyType::KinematicPositionBased);
    let player = player.collider_capsule(0.3, 0.6);
    let player = player.component("CharacterController", &serde_json::json!({}));
    let player = player.build();
    let mut app = Game::new().scene_document(scene).into_app();
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..240 {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }

    let ids = app.world().resource::<EntityIdMap>().clone();
    let height = |id| {
        let entity = ids.get_entity(id).expect("spawned");
        app.world().get::<Transform>(entity).map(|t| t.position.y)
    };
    let box_height = height(box_).expect("a place");
    assert!(
        (box_height - 0.5).abs() < 0.05,
        "the box is at {box_height}"
    );
    let entity = ids.get_entity(player).expect("spawned");
    let state = app.world().get::<CharacterState>(entity).copied();
    assert!(state.is_some_and(|state| state.grounded), "{state:?}");
    let standing = 0.6 + 0.3;
    let player_height = height(player).expect("a place");
    assert!(
        (player_height - standing).abs() < 0.1,
        "the player is at {player_height}"
    );
}

/// Fails when the picture is white at a point: a sun of 100,000 lux without the exposure of
/// the camera gives a white picture.
fn assert_not_white(picture: &RgbaImage, point: Vec3) {
    let (x, y) = pixel(point);
    let [r, g, b, _] = picture.get_pixel(x, y).0;
    assert!(r.max(g).max(b) < 245, "white at {point}: {r} {g} {b}");
}

/// REQ-EDITOR-097, criterion 5: the viewport draws a new scene with the exposure of its
/// camera, so a box in the sun is not white there either.
#[test]
fn req_editor_097_the_viewport_draws_a_new_scene_exposed_for_its_sun() {
    let dir = TempDir::new().expect("temp dir");
    let scene = with_a_box(new_scene(&mut session(&dir)));
    let mut shell = shell_with(session(&dir), scene);
    shell.session.show_grid = false;
    let picture = Viewport::new().render(&mut shell);
    save("new_scene_viewport", &picture);
    let [width, height] = SIZE.map(|size| size as f32);
    let view_projection = shell.session.camera.view_projection_matrix(width / height);
    let colour = |point: Vec3| {
        let at = view_projection.project_point3(point);
        let x = ((at.x * 0.5 + 0.5) * width) as u32;
        let y = ((0.5 - at.y * 0.5) * height) as u32;
        let [r, g, b, _] = picture.get_pixel(x, y).0;
        [r, g, b]
    };
    let top = colour(Vec3::new(0.0, 1.0, 0.0));
    let shade = colour(Vec3::new(0.0, 0.5, 0.5));
    assert!(
        top.iter().all(|&c| c < 245),
        "the top of the box is white: {top:?}"
    );
    let luma = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    assert!(luma(top) > luma(shade) + 60, "top {top:?}, shade {shade:?}");
    assert!(
        shade.iter().all(|&c| c > 20),
        "the shade is black: {shade:?}"
    );
}

/// REQ-EDITOR-098: File > New Empty Scene makes a scene without entities, and File > New
/// Scene one with a sun, a sky and a camera.
#[test]
fn req_editor_098_the_file_menu_offers_an_empty_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session(&dir)));
    let names = |harness: &Shell| {
        let document = harness.state().session.active_document().expect("a scene");
        let names = document.entities.iter().map(|e| e.name.clone());
        names.collect::<Vec<_>>()
    };
    click_menu(&mut harness, "File", "New Empty Scene");
    assert!(names(&harness).is_empty());
    click_menu(&mut harness, "File", "New Scene");
    assert_eq!(names(&harness), ["Sun", "Sky", "Camera", "Floor"]);
    assert_eq!(harness.state().session.scenes.len(), 2);
}

/// REQ-EDITOR-097, criterion 1: a new project opens with a scene in daylight.
#[test]
fn req_editor_097_a_new_project_has_a_scene_in_daylight() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.create_project(dir.path(), "Game").expect("created");
    let document = session.active_document().expect("a scene");
    let names: Vec<&str> = document.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Sun", "Sky", "Camera", "Floor"]);
    assert!(session.unsaved_scenes().is_empty(), "as it was made");
}

/// REQ-EDITOR-170, criterion 2: a new scene starts with the view the camera starts with.
#[test]
fn req_editor_170_a_new_scene_starts_with_the_start_view() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session(&dir)));
    let start = OrbitCamera::default();
    for item in ["New Scene", "New Empty Scene"] {
        let camera = &mut harness.state_mut().session.camera;
        camera.orbit(40.0, 30.0, 0.01);
        camera.zoom(2.0, 0.1);
        camera.set_speed(9.0);
        click_menu(&mut harness, "File", item);
        let camera = &harness.state().session.camera;
        assert!(
            camera.position().abs_diff_eq(start.position(), 1e-5),
            "{item}"
        );
        assert_eq!(camera.target, start.target, "{item}");
        assert!((camera.speed - 9.0).abs() < 1e-6, "{item}: the speed stays");
    }
}

/// Saves the active scene of `session` to `file` and closes it.
fn save_and_close(session: &mut EditorSession, file: &std::path::Path) {
    let tab = session.scenes.active_scene().expect("a scene").tab_id();
    let saved = session.save_active_scene_as(file, Instant::now());
    assert_eq!(saved, SaveOutcome::Saved);
    assert!(session.close_scene(tab));
}

/// REQ-EDITOR-170, criterion 3: a scene opened from a file is seen from its active camera;
/// a first visit without a camera starts at home and open tabs keep their own view.
#[test]
fn req_editor_170_an_opened_scene_is_seen_from_its_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let (day, empty) = (
        dir.path().join("Day.vscene"),
        dir.path().join("Empty.vscene"),
    );
    session.new_daylight_scene();
    save_and_close(&mut session, &day);
    session.new_scene();
    save_and_close(&mut session, &empty);
    session.new_scene();

    session.camera.orbit(-20.0, 10.0, 0.01);
    let original = session.camera.position();
    assert!(session.open_scene(&day));
    let forward = (CAMERA_TARGET - CAMERA_POSITION).normalize();
    assert!(session.camera.eye().abs_diff_eq(CAMERA_POSITION, 1e-4));
    assert!(session.camera.forward().abs_diff_eq(forward, 1e-4));

    session.camera.orbit(-20.0, 10.0, 0.01);
    let moved = session.camera.position();
    assert!(session.open_scene(&empty));
    assert_eq!(
        session.camera.position(),
        OrbitCamera::default().position(),
        "a scene without a camera"
    );
    assert!(session.open_scene(&day));
    assert_eq!(session.camera.position(), moved, "a scene already open");
    let other = session.scenes.iter().next().expect("a scene").tab_id();
    assert!(session.activate_scene(other));
    assert_eq!(session.camera.position(), original, "a switch of scene");
}

/// REQ-EDITOR-170, criterion 4: the viewport shows a new scene with its sky above the horizon,
/// in the upper part of the picture, and the ground with the grid below it.
#[test]
fn req_editor_170_the_viewport_shows_the_sky_of_a_new_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let scene = new_scene(&mut session);
    let mut shell = shell_with(session, scene);
    let picture = Viewport::new().render(&mut shell);
    save("new_scene_start_view", &picture);
    let [width, height] = SIZE;
    let row = |part: f32| -> Vec<[u8; 4]> {
        let y = (part * height as f32) as u32;
        let xs = (8..width - 8).step_by(16);
        xs.map(|x| picture.get_pixel(x, y).0).collect()
    };
    let blue = |[r, g, b, _]: [u8; 4]| b > r.saturating_add(20) && b >= g;
    for part in [0.02, 0.1, 0.19] {
        let pixels = row(part);
        assert!(pixels.iter().all(|&p| blue(p)), "row {part}: {pixels:?}");
    }
    // Below the horizon a row is the ground: a sample may fall on the grid's blue axis of Z,
    // which crosses a row once, but not on sky.
    for part in [0.3, 0.6, 0.95] {
        let pixels = row(part);
        let blues = pixels.iter().filter(|&&p| blue(p)).count();
        assert!(blues <= 2, "row {part}: {pixels:?}");
    }
}

/// The pictures within which the viewport settles on a new scene. The probes measure at most
/// 11,616 probes 140 times, 1024 in a picture, so for at most 1,680 pictures after the last new
/// probe. New ones come while the scene is looked at for its surfaces: 48 times, 5 pictures each
/// (ADR-0191). The shown light goes to the measured one in small steps (ADR-0184), arrives before
/// the last measurement here, and rests eight pictures after it at most. Then come the 32 of
/// temporal smoothing, and room for the scene of the probes' rays, which is prepared on another
/// thread.
const SETTLES_WITHIN: u32 = 2000;

/// The size of the pictures that only have to settle. Nobody looks at them, and the software driver
/// draws small ones faster; the probes measure the same at any size.
const SMALL: [u32; 2] = [160, 90];

/// The viewport of a scene with surfaces, whose probes still measure it.
fn while_the_probes_measure(dir: &TempDir) -> (Viewport, EditorShell) {
    let root = crate::support::project(dir, "game", "Game");
    let mut session = session(dir);
    session.open_project(&root).expect("the project opens");
    let floor_and_box = with_a_box(new_scene(&mut session));
    *session.active_document_mut().expect("a scene") = floor_and_box;
    let mut shell = EditorShell::new(session);
    shell.viewport.size_px = SMALL;
    let mut viewport = Viewport::new();
    for _ in 0..5 {
        assert!(viewport.draw(&mut shell), "the probes measure");
    }
    (viewport, shell)
}

/// REQ-EDITOR-095, criterion 3: File > New Scene while the probes of the scene before still
/// measure gives a picture that settles within [`SETTLES_WITHIN`] pictures and stays settled,
/// so that an idle editor draws nothing (issue #791). Its probes measure its floor.
#[test]
fn req_editor_095_a_new_scene_settles_while_the_probes_measured() {
    let dir = TempDir::new().expect("temp dir");
    let (mut viewport, mut shell) = while_the_probes_measure(&dir);
    shell.session.new_daylight_scene();
    let scene = shell.session.active_document().expect("a scene");
    assert!(scene.find_entity_by_name("Floor").is_some(), "a floor");
    assert_settles(&mut viewport, &mut shell);
}

/// The same for a new scene without its floor, which has nothing for the probes to measure.
#[test]
fn req_editor_095_a_scene_without_surfaces_settles_while_the_probes_measured() {
    let dir = TempDir::new().expect("temp dir");
    let (mut viewport, mut shell) = while_the_probes_measure(&dir);
    shell.session.new_daylight_scene();
    let scene = shell.session.active_document_mut().expect("a scene");
    scene.entities.retain(|entity| entity.name != "Floor");
    assert_settles(&mut viewport, &mut shell);
}

/// Fails unless the viewport settles within [`SETTLES_WITHIN`] pictures and then stays settled.
fn assert_settles(viewport: &mut Viewport, shell: &mut EditorShell) {
    let mut pictures = 1;
    while viewport.draw(shell) {
        pictures += 1;
        assert!(
            pictures <= SETTLES_WITHIN,
            "not settled after {pictures} pictures"
        );
    }
    println!("settled after {pictures} pictures");
    for picture in 0..100 {
        assert!(!viewport.draw(shell), "unsettled again at {picture}");
    }
}

#[test]
fn req_editor_289_ground_is_part_of_each_daylight_route() {
    fn check(editor: &EditorSession) {
        let doc = editor.active_document().expect("daylight");
        let floor = doc.find_entity_by_name("Floor").expect("floor");
        let mat: Material = floor.components["Material"].to_value().expect("material");
        assert_eq!(mat.texture_mapping, vibe_renderer::TextureMapping::Ground);
    }
    let dir = TempDir::new().expect("dir");
    let mut h = harness_of(EditorShell::new(session(&dir)));
    click_menu(&mut h, "File", "New Scene");
    check(&h.state().session);
    click_menu(&mut h, "File", "New Empty Scene");
    assert!(h
        .state()
        .session
        .active_document()
        .expect("empty")
        .entities
        .is_empty());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    h.run();
    check(&h.state().session);

    let mut editor = session(&dir);
    let bare = crate::support::project(&dir, "bare", "Bare");
    editor.switch_project(&bare).expect("no scenes");
    check(&editor);
    editor
        .create_project(dir.path(), "Day")
        .expect("new project");
    check(&editor);
}
