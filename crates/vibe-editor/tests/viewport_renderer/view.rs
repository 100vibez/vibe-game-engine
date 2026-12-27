//! The projection (REQ-EDITOR-144), the view mode (REQ-EDITOR-145) and the counts of the
//! picture (REQ-EDITOR-146).

use glam::Vec3;
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::scene::starter::SUN_DIRECTION;
use vibe_editor::session::ViewMode;
use vibe_editor::shell::EditorShell;
use vibe_editor::viewport::AxisView;
use vibe_engine::renderer::Material;
use vibe_scene::SceneBuilderExt;

use super::{assert_same_picture, follow_camera, game_of};
use crate::support::demo;
use crate::support::viewport::{differing, save, shell_with, Viewport, SIZE};

/// The viewport and the game go on drawing while the camera changes, as a game does whose
/// camera changes: each settles once, in perspective, and then needs only the pictures of
/// temporal smoothing for each other projection, since the probes keep what they measured.
#[test]
fn req_editor_144_an_orthographic_picture_is_the_one_that_a_game_draws() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    session.camera.distance = 8.0;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    let (perspective, pictures) = viewport.settle(&mut shell);
    let mut game = game_of(&shell.session);
    assert_same_picture(&perspective, &game.render(pictures).expect("a picture"));

    shell.session.camera.orthographic = true;
    let (orthographic, pictures) = viewport.settle(&mut shell);
    assert!(differing(&perspective, &orthographic) > 500);
    follow_camera(&mut game, &shell.session);
    assert_same_picture(&orthographic, &game.render(pictures).expect("a picture"));

    shell.session.camera.look_along(AxisView::Top);
    let (top, pictures) = viewport.settle(&mut shell);
    follow_camera(&mut game, &shell.session);
    assert_same_picture(&top, &game.render(pictures).expect("a picture"));
}

#[test]
fn req_editor_145_a_view_mode_draws_its_view_and_lit_draws_the_scene_again() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    let (lit, _) = viewport.settle(&mut shell);
    let scene = shell.session.active_document().cloned();
    let choices = shell.session.render_choices().clone();
    let game = choices.config();

    for mode in [
        ViewMode::Depth,
        ViewMode::Overdraw,
        ViewMode::Unlit,
        ViewMode::Wireframe,
    ] {
        shell.session.view_mode = mode;
        let (view, _) = viewport.settle(&mut shell);
        assert!(differing(&lit, &view) > 5000, "{mode:?}");
        assert_eq!(shell.session.active_document(), scene.as_ref());
        assert_eq!(shell.session.render_choices(), &choices);
        assert_eq!(shell.session.render_choices().config(), game);
    }
    shell.session.view_mode = ViewMode::Lit;
    let (again, _) = viewport.settle(&mut shell);
    assert_same_picture(&again, &lit);
}

#[test]
fn req_editor_146_the_counts_are_those_of_the_last_picture() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    viewport.render(&mut shell);
    let stats = shell.viewport.stats.clone();
    assert!(stats.draw_calls > 0 && stats.triangles > 0, "{stats:?}");
    assert!(stats.adapter.contains(" · "), "{}", stats.adapter);

    let document = shell.session.active_document_mut().expect("a scene");
    document.entities.retain(|entity| entity.name != "Panel");
    viewport.render(&mut shell);
    assert!(shell.viewport.stats.triangles < stats.triangles);
}

/// A new scene of a new project, with its floor and a box 6 m high at the origin.
fn daylight_floor(dir: &TempDir) -> EditorShell {
    let root = crate::support::project(dir, "game", "Game");
    let mut session = crate::support::session(dir);
    session.open_project(&root).expect("the project opens");
    session.new_daylight_scene();
    session.show_grid = false;
    let scene = session.active_document_mut().expect("a scene");
    let matt = |albedo| Material {
        roughness: 1.0,
        ..demo::matte(albedo, albedo, albedo)
    };
    let pillar = scene
        .spawn_cube()
        .position(0.0, 3.0, 0.0)
        .scale(4.0, 6.0, 4.0);
    pillar.material(matt(0.6)).build();
    let mut shell = EditorShell::new(session);
    shell.viewport.size_px = SIZE;
    shell
}

/// The side of the square of floor whose light is measured, in metres. Every view measures
/// the same square, whatever the size of a pixel: one pixel is 3.5 cm of the floor in
/// perspective from 15 m and 35 cm in the Top view from 150 m, and the light in the shade
/// changes by up to a tenth in a metre (issue #835).
const PATCH: f32 = 1.0;

/// The mean luminance, in linear light, of the square of floor of side [`PATCH`] around
/// `point`, as the picture shows it. Each pixel counts by the part of it that the square
/// covers, so that the mean is that of the square and not of the pixels around it.
fn luminance_at(picture: &RgbaImage, shell: &EditorShell, point: Vec3) -> f64 {
    let [width, height] = SIZE.map(|size| size as f32);
    let view_projection = shell.session.camera.view_projection_matrix(width / height);
    let pixel_of = |corner: Vec3| {
        let ndc = view_projection.project_point3(point + corner * (PATCH / 2.0));
        [(ndc.x * 0.5 + 0.5) * width, (0.5 - ndc.y * 0.5) * height]
    };
    let [a, b] = [
        pixel_of(Vec3::new(-1.0, 0.0, -1.0)),
        pixel_of(Vec3::new(1.0, 0.0, 1.0)),
    ];
    let ([x0, y0], [x1, y1]) = (
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    );
    // The part of the pixel from `start` to `start + 1` that lies between `low` and `high`.
    let covered = |start: u32, low: f32, high: f32| {
        f64::from((high.min(start as f32 + 1.0) - low.max(start as f32)).max(0.0))
    };
    let (mut sum, mut area) = (0.0, 0.0);
    for y in y0.floor() as u32..y1.ceil() as u32 {
        for x in x0.floor() as u32..x1.ceil() as u32 {
            let part = covered(x, x0, x1) * covered(y, y0, y1);
            sum += part * linear_luminance(picture.get_pixel(x, y).0);
            area += part;
        }
    }
    sum / area
}

/// The luminance of an sRGB pixel, in linear light.
fn linear_luminance([r, g, b, _]: [u8; 4]) -> f64 {
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// Pictures after which the light of the floor has arrived: in a new scene, and after another
/// view of a scene whose light was measured. The picture settles only after about 1,740, when
/// no probe is measured any more, and five views that settle do not fit into a run on the
/// software driver (issue #1583). From these on, the light in the shade stayed within 0.6 %
/// and 0.3 % of that of the settled picture, and in the sun within 0.1 %, on an Apple M5.
const ARRIVES_IN_A_NEW_SCENE: u32 = 500;
const ARRIVES_IN_ANOTHER_VIEW: u32 = 100;

/// The light of the floor in the sun and in the shadow of the box, seen from above from
/// `distance`, in perspective or not, after `pictures`.
fn top_light(
    viewport: &mut Viewport,
    shell: &mut EditorShell,
    (orthographic, distance): (bool, f32),
    pictures: u32,
) -> [f64; 2] {
    // The shadow of a place inside the box, beside the box in every view and 1.5 m inside the
    // edges of the shadow, so that the square of [`PATCH`] lies in the shade, and a place in
    // the sun on the other side.
    let shade = Vec3::new(-1.0, 5.0, 1.0) + SUN_DIRECTION * (5.0 / -SUN_DIRECTION.y);
    let sunny = Vec3::new(4.0, 0.0, -3.0);
    let camera = &mut shell.session.camera;
    (camera.target, camera.distance) = (Vec3::ZERO, distance);
    camera.orthographic = orthographic;
    camera.look_along(AxisView::Top);
    for _ in 1..pictures {
        viewport.draw(shell);
    }
    let picture = viewport.render(shell);
    let air = shell.session.render_choices().aerial_perspective;
    save(&format!("top_{orthographic}_{distance}_{air}"), &picture);
    [sunny, shade].map(|point| luminance_at(&picture, shell, point))
}

/// Fails unless `top` is the light of `perspective` within 2 % in the sun and 5 % in the shade.
fn assert_same_light(top: [f64; 2], perspective: [f64; 2], what: &str) {
    let [sun, shadow] = perspective;
    let [top_sun, top_shadow] = top;
    let seen = format!("{what}: {top_sun:.4} and {top_shadow:.4}, not {sun:.4} and {shadow:.4}");
    assert!((top_sun / sun - 1.0).abs() < 0.02, "in the sun, {seen}");
    assert!(
        (top_shadow / shadow - 1.0).abs() < 0.05,
        "in the shade, {seen}"
    );
}

/// REQ-EDITOR-144, criterion 6: the Top view of a floor in the sun has the light of the same
/// floor seen straight down in perspective from the same distance, in the sun and in the
/// shadow of a box. Without the air of the sky, which lies between the floor and the plane of
/// the camera (REQ-RND-055), and without bloom, which works on the screen, it has that light
/// from any distance (issue #791).
#[test]
fn req_editor_144_an_orthographic_view_has_the_light_of_perspective() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = daylight_floor(&dir);
    let mut viewport = Viewport::new();
    let new_scene = ARRIVES_IN_A_NEW_SCENE;
    let perspective = top_light(&mut viewport, &mut shell, (false, 15.0), new_scene);
    assert!(
        perspective[1] < 0.5 * perspective[0],
        "no shadow: {perspective:?}"
    );
    let another = ARRIVES_IN_ANOTHER_VIEW;
    let top = top_light(&mut viewport, &mut shell, (true, 15.0), another);
    assert_same_light(top, perspective, "15 m");

    // Bloom spreads a part of the light over a distance on the screen (ADR-0126): from
    // 150 m the shade is a tenth of its size from 15 m, and the sun around it fills more of it.
    let mut choices = shell.session.render_choices().clone();
    choices.aerial_perspective = false;
    choices.bloom = false;
    assert!(shell.session.set_render_choices(choices));
    let perspective = top_light(&mut viewport, &mut shell, (false, 15.0), another);
    for distance in [15.0, 150.0] {
        let top = top_light(&mut viewport, &mut shell, (true, distance), another);
        assert_same_light(top, perspective, &format!("{distance} m without the air"));
    }
}
