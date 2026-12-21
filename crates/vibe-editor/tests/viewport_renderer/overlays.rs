//! What the viewport draws over the picture of the scene (REQ-EDITOR-071, REQ-EDITOR-221).

use glam::{Vec3, Vec4Swizzles};
use image::{Rgba, RgbaImage};
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_scene::{SceneBuilderExt, SceneDocument};

use super::{assert_same_picture, matte, picture_of_a_game, shell};
use crate::support::demo;
use crate::support::viewport::{differing, save, shell_with, Viewport, SIZE};

/// The colour of the selection.
const SELECTED: Rgba<u8> = Rgba([255, 160, 40, 255]);

/// The pixel that shows a point of the world.
fn pixel(session: &EditorSession, point: Vec3) -> (u32, u32) {
    let [width, height] = SIZE.map(|size| size as f32);
    let clip = session.camera.view_projection_matrix(width / height) * point.extend(1.0);
    let at = clip.xy() / clip.w;
    (
        ((at.x * 0.5 + 0.5) * width) as u32,
        ((0.5 - at.y * 0.5) * height) as u32,
    )
}

/// Whether a pixel near a point of the world is another one in the second picture. A line of
/// the grid is one pixel wide.
fn differs_near(session: &EditorSession, point: Vec3, (a, b): (&RgbaImage, &RgbaImage)) -> bool {
    let (x, y) = pixel(session, point);
    let near = (x - 2..=x + 2).flat_map(|x| (y - 2..=y + 2).map(move |y| (x, y)));
    near.into_iter()
        .any(|(x, y)| a.get_pixel(x, y) != b.get_pixel(x, y))
}

#[test]
fn req_editor_071_a_mesh_hides_the_grid_behind_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let cube = scene.spawn_cube().position(0.0, 1.0, 0.0);
    cube.material(matte(0.8, 0.4, 0.2)).build();
    let mut shell = shell(&dir, scene.clone());
    let mut viewport = Viewport::new();
    let plain = viewport.render(&mut shell);
    shell.session.show_grid = true;
    let with_grid = viewport.render(&mut shell);
    let pictures = (&plain, &with_grid);

    // The pixels of the cube, found by taking it away.
    let document = shell.session.active_document_mut().expect("scene");
    document.entities.clear();
    shell.session.show_grid = false;
    let empty = viewport.render(&mut shell);
    let mut of_cube = 0;
    for (x, y, pixel) in plain.enumerate_pixels() {
        if pixel != empty.get_pixel(x, y) {
            of_cube += 1;
            assert_eq!(pixel, with_grid.get_pixel(x, y), "({x}, {y})");
        }
    }
    assert!(of_cube > 1000, "the cube has {of_cube} pixels");
    for line in [Vec3::new(3.0, 0.0, 0.5), Vec3::new(0.5, 0.0, 3.0)] {
        assert!(differs_near(&shell.session, line, pictures), "{line}");
    }

    // A floor in the plane of the grid does not hide it.
    let document = shell.session.active_document_mut().expect("scene");
    document.spawn_plane().scale(20.0, 1.0, 20.0).build();
    let floor = viewport.render(&mut shell);
    shell.session.show_grid = true;
    let floor_with_grid = viewport.render(&mut shell);
    for line in [Vec3::new(3.0, 0.0, 0.5), Vec3::new(-2.0, 0.0, -1.5)] {
        let pictures = (&floor, &floor_with_grid);
        assert!(differs_near(&shell.session, line, pictures), "{line}");
    }
}

#[test]
fn req_editor_071_the_grid_has_the_same_colour_in_any_light() {
    let dir = TempDir::new().expect("temp dir");
    // The sky follows the luminance of the sun (REQ-RND-048), and the grid is drawn over it
    // with some transparency. So the second sun is red and much stronger, with the same
    // luminance: the sky stays the same, and a grid that took light would turn red.
    let white = vibe_renderer::DirectionalLight {
        intensity: 1.0,
        ..Default::default()
    };
    let red = vibe_renderer::DirectionalLight {
        color: Vec3::new(1.0, 0.0, 0.0),
        intensity: 1.0 / 0.2126,
        ..Default::default()
    };
    let mut scene = SceneDocument::new("Scene");
    scene
        .spawn("Sun")
        .component("DirectionalLight", &white)
        .build();
    let mut shell = shell(&dir, scene);
    shell.session.show_grid = true;
    let mut viewport = Viewport::new();
    let dark = viewport.render(&mut shell);
    let document = shell.session.active_document_mut().expect("scene");
    let sun = document.entities.first_mut().expect("the sun");
    let red = vibe_scene::ComponentData::from_value(&red).expect("data");
    sun.components.insert("DirectionalLight".to_string(), red);
    let bright = viewport.render(&mut shell);
    assert_eq!(differing(&dark, &bright), 0);

    // The red and the blue axis have their own colours.
    let near = |point| {
        let (x, y) = pixel(&shell.session, point);
        let lines = (y - 2..=y + 2).map(|y| bright.get_pixel(x, y).0);
        lines.max_by_key(|p| p[0].abs_diff(p[2])).expect("a pixel")
    };
    let (x_axis, z_axis) = (near(Vec3::X * 2.5), near(Vec3::Z * 2.5));
    assert!(x_axis[0] > x_axis[2] + 80, "{x_axis:?}");
    assert!(z_axis[2] > z_axis[0] + 80, "{z_axis:?}");
}

/// The pixels that changed from `plain` to `marked`. Each one is the colour of the selection,
/// or a mix of it with what was there: at the line's smoothed outer edge, and fainter where
/// the selection is hidden (REQ-EDITOR-240).
fn changed_to_the_selection(plain: &RgbaImage, marked: &RgbaImage) -> Vec<(u32, u32, Rgba<u8>)> {
    let between = |(a, b, c): (u8, u8, u8)| {
        a.min(c) <= b.saturating_add(1) && b <= a.max(c).saturating_add(1)
    };
    let mut changed = Vec::new();
    for ((x, y, before), after) in plain.enumerate_pixels().zip(marked.pixels()) {
        if before == after {
            continue;
        }
        let mixed = (0..3).all(|i| between((before[i], after[i], SELECTED[i])));
        assert!(mixed, "({x}, {y}): {before:?} to {after:?}");
        changed.push((x, y, *after));
    }
    changed
}

#[test]
fn req_editor_071_the_selection_has_an_outline() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let ball = scene.spawn_sphere().uniform_scale(2.0);
    let ball = ball.material(matte(0.3, 0.5, 0.8)).build();
    // A wall between the camera and the left half of the ball.
    let towards = Vec3::new(1.0, 0.8, 1.0) * 1.8;
    let wall = scene.spawn_cube().scale(1.2, 1.2, 1.2);
    let wall = wall.position_vec(towards + Vec3::new(-0.6, 0.0, 0.6));
    wall.material(matte(0.7, 0.7, 0.7)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let plain = viewport.render(&mut shell);
    shell.session.set_selection(vec![ball]);
    let marked = viewport.render(&mut shell);
    save("after_outline", &marked);

    let changed = changed_to_the_selection(&plain, &marked);
    // The line goes all the way around the ball: in each direction from its middle there is
    // one, at the distance of its edge. A part of it is over the wall.
    let (x, y) = pixel(&shell.session, Vec3::ZERO);
    let directions = 72;
    let mut found = vec![None; directions];
    for (px, py, _) in &changed {
        let (dx, dy) = (*px as f32 - x as f32, *py as f32 - y as f32);
        let turn = dy.atan2(dx) / std::f32::consts::TAU + 0.5;
        let index = (turn * directions as f32) as usize % directions;
        found[index] = Some(dx.hypot(dy));
    }
    let radii: Vec<f32> = found.into_iter().flatten().collect();
    assert_eq!(radii.len(), directions, "the line has a gap");
    let (least, most) = radii
        .iter()
        .fold((f32::MAX, 0.0_f32), |(a, b), r| (a.min(*r), b.max(*r)));
    assert!(least > 20.0 && most < least * 1.2, "{least} to {most}");
    let over_wall = |x: u32, y: u32| plain.get_pixel(x, y).0[0] > 140;
    assert!(changed.iter().any(|(x, y, _)| over_wall(*x, *y)));

    // In play mode it stays.
    assert!(shell.session.play());
    assert_eq!(differing(&marked, &viewport.render(&mut shell)), 0);
}

/// REQ-EDITOR-221: a parent without a mesh is outlined with the ball under it, as the `Gate`
/// of the demo's courtyard with its model; a hidden child is not.
#[test]
fn req_editor_221_a_parent_is_outlined_with_the_meshes_under_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let gate = scene.spawn("Gate").position(0.0, 0.0, 0.0).build();
    let model = scene.spawn_sphere().parent(gate).uniform_scale(2.0);
    let model = model.material(matte(0.3, 0.5, 0.8)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let plain = viewport.render(&mut shell);
    shell.session.set_selection(vec![gate]);
    let marked = viewport.render(&mut shell);
    save("after_parent_outline", &marked);

    // Every pixel that changed is of the line of the selection, around the ball. The marker
    // of the gate is drawn over this picture by the interface, not into it.
    let changed = changed_to_the_selection(&plain, &marked);
    assert!(changed.len() > 200, "an outline: {} pixels", changed.len());
    let (x, y) = pixel(&shell.session, Vec3::ZERO);
    let radii = changed
        .iter()
        .map(|(px, py, _)| (*px as f32 - x as f32).hypot(*py as f32 - y as f32));
    let (least, most) = radii.fold((f32::MAX, 0.0_f32), |(a, b), r| (a.min(r), b.max(r)));
    assert!(
        least > 20.0 && most < least * 1.2,
        "around the ball: {least} to {most}"
    );

    shell.session.set_hidden(model, true);
    let hidden = viewport.render(&mut shell);
    shell.session.set_hidden(model, false);
    let close = |a: Rgba<u8>| a.0.iter().zip(SELECTED.0).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(
        hidden.pixels().all(|pixel| !close(*pixel)),
        "a hidden child is not outlined"
    );
}

#[test]
fn req_editor_071_the_overlays_put_nothing_into_the_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.camera.distance = 8.0;
    let mut shell = shell_with(session, demo::scene());
    let before = shell.session.active_document().expect("scene").to_json();
    let game = picture_of_a_game(&shell.session, 1);

    let mut viewport = Viewport::new();
    let sphere = super::id_of(&shell.session, "Sphere");
    shell.session.set_selection(vec![sphere]);
    let picture = viewport.render(&mut shell);
    save("after_demo", &picture);
    assert!(differing(&picture, &game) > 500, "the overlays are drawn");

    let document = shell.session.active_document().expect("scene");
    assert_eq!(
        document.to_json().expect("text"),
        before.expect("text"),
        "the scene is another one"
    );
    let file = dir.path().join("demo.vscene");
    shell
        .session
        .save_active_scene_as(&file, std::time::Instant::now());
    let saved = SceneDocument::load(&file).expect("the saved scene");
    *shell.session.active_document_mut().expect("scene") = saved;
    assert_same_picture(&picture_of_a_game(&shell.session, 1), &game);
}

/// A lamp behind a wall, a lamp in front of it and a lamp beside it: the depth of the picture
/// says that the scene hides the first marker, and none of the others (REQ-EDITOR-157).
#[test]
fn req_editor_157_the_marker_behind_a_wall_is_found_hidden() {
    use vibe_editor::shell::{install_theme, EditorShell};
    use vibe_renderer::PointLight;

    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Wall");
    let wall = scene
        .spawn_cube()
        .position(0.0, 1.0, 0.0)
        .scale(3.0, 3.0, 0.2);
    wall.material(matte(0.7, 0.7, 0.7)).build();
    let mut lamp = |name: &str, at: Vec3| {
        let lamp = scene.spawn(name).position_vec(at);
        lamp.component("PointLight", &PointLight::default()).build()
    };
    let behind = lamp("Behind", Vec3::new(0.0, 1.0, -2.0));
    let before = lamp("Before", Vec3::new(0.3, 1.2, 2.0));
    let beside = lamp("Beside", Vec3::new(3.5, 1.0, -2.0));
    let mut session = super::session(&dir);
    session.show_grid = false;
    let mut shell = shell_with(session, scene);
    let camera = &mut shell.session.camera;
    camera.look_from(Vec3::new(0.0, 1.0, 7.0), Vec3::NEG_Z);

    // The pane draws the markers and lays itself out; then the window draws the picture.
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    harness.run();
    let mut shell = harness.into_state();
    assert_eq!(shell.viewport.markers.drawn.len(), 3, "three markers");
    let mut viewport = Viewport::new();
    viewport.settle(&mut shell);

    let lit = shell.viewport.markers.hidden(behind);
    use vibe_editor::session::ViewMode;
    for mode in [ViewMode::Lit, ViewMode::Unlit, ViewMode::Wireframe] {
        shell.session.view_mode = mode;
        viewport.settle(&mut shell);
        let markers = &shell.viewport.markers;
        assert_eq!(lit, markers.hidden(behind));
        assert!(markers.hidden(behind) > 0.99, "{:?}", markers.hidden);
        assert_eq!(markers.hidden(before), 0.0, "in front of the wall");
        assert_eq!(markers.hidden(beside), 0.0, "beside the wall");
    }
}

#[test]
fn req_editor_298_grid_and_selection_are_over_both_material_views() {
    use vibe_editor::session::ViewMode;
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Material");
    let cube = scene.spawn_cube().material(matte(0.3, 0.5, 0.8)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    for mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        shell.session.view_mode = mode;
        shell.session.show_grid = false;
        shell.session.set_selection(vec![]);
        let plain = viewport.render(&mut shell);
        shell.session.show_grid = true;
        let grid = viewport.render(&mut shell);
        assert!(differing(&plain, &grid) > 100);
        shell.session.set_selection(vec![cube]);
        let marked = viewport.render(&mut shell);
        assert!(changed_to_the_selection(&grid, &marked).len() > 50);
    }
}
