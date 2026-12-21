//! The picture of the 2D mode (REQ-EDITOR-148): a sprite is drawn in the rectangle that a
//! click hits and that marks it when it is selected, and the grid lies in the plane of X and
//! Y.

use egui_kittest::Harness;
use glam::{Quat, Vec2, Vec3};
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::shell::theme::tokens::VIEWPORT_SELECTION;
use vibe_editor::shell::{install_theme, EditorShell};
use vibe_renderer::Sprite;
use vibe_scene::{ComponentData, SceneBuilderExt, SceneDocument};

use super::shell;
use crate::support::viewport::{save, Viewport, SIZE};

/// A picture of 40 by 20 white pixels, as a file in `dir`, and a sprite that shows it 10
/// pixels to a unit, 4 by 2 units, standing on the middle of its lower edge.
fn sprite(dir: &TempDir) -> Sprite {
    let file = dir.path().join("block.png");
    RgbaImage::from_pixel(40, 20, image::Rgba([255; 4]))
        .save(&file)
        .expect("a picture");
    Sprite::new(file.to_string_lossy())
        .with_pixels_per_unit(10.0)
        .with_anchor([0.5, 1.0])
}

/// A scene with the sprite on an entity at (1, -1, 0), turned by `turn` about Z.
fn scene_with(sprite: &Sprite, turn: f32) -> SceneDocument {
    let mut scene = SceneDocument::new("Sprites");
    let mut entity = scene.spawn_empty("Block").into_entity();
    entity.transform.position = Vec3::new(1.0, -1.0, 0.0);
    entity.transform.rotation = Quat::from_rotation_z(turn);
    let data = ComponentData::from_value(sprite).expect("a sprite");
    entity.components.insert("Sprite".to_string(), data);
    scene.add_entity(entity);
    scene
}

/// A shell in the 2D mode with `scene`, the camera 10 units high around the origin.
fn shell_2d(dir: &TempDir, scene: SceneDocument) -> EditorShell {
    let mut shell = shell(dir, scene);
    assert!(shell.session.set_2d(true));
    shell.session.camera.show_in_plane(Vec2::ZERO, 10.0);
    shell
}

/// The pixel of the picture of [`SIZE`] that shows a point of the world.
fn pixel(shell: &EditorShell, point: Vec3) -> Vec2 {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let view = shell.session.camera.view(size);
    view.point_of(point).expect("in front")
}

/// The smallest and the largest x and y of the pixels in which `a` and `b` differ.
fn bounds_of_change(a: &RgbaImage, b: &RgbaImage) -> (Vec2, Vec2) {
    let changed = a.enumerate_pixels().filter(|(x, y, pixel)| {
        let other = b.get_pixel(*x, *y);
        pixel.0.iter().zip(other.0).any(|(p, q)| p.abs_diff(q) > 40)
    });
    let points: Vec<Vec2> = changed
        .map(|(x, y, _)| Vec2::new(x as f32, y as f32))
        .collect();
    assert!(!points.is_empty(), "the sprite is drawn");
    let min = points.iter().copied().reduce(Vec2::min).expect("a point");
    let max = points.iter().copied().reduce(Vec2::max).expect("a point");
    (min, max + Vec2::ONE)
}

/// Criterion 4: the sprite is drawn in the rectangle that a click hits: its corners, from
/// its anchor, size and turn, are those of its pixels in the picture.
#[test]
fn req_editor_148_a_sprite_is_drawn_in_the_rectangle_that_a_click_hits() {
    let dir = TempDir::new().expect("temp dir");
    let sprite = sprite(&dir);
    for (turn, corners) in [
        (0.0, [Vec3::new(-1.0, 1.0, 0.0), Vec3::new(3.0, -1.0, 0.0)]),
        (
            std::f32::consts::FRAC_PI_2,
            [Vec3::new(-1.0, -3.0, 0.0), Vec3::new(1.0, 1.0, 0.0)],
        ),
    ] {
        let mut shell = shell_2d(&dir, scene_with(&sprite, turn));
        shell.session.show_grid = false;
        let mut viewport = Viewport::new();
        let (drawn, _) = viewport.settle(&mut shell);
        shell
            .session
            .active_document_mut()
            .expect("scene")
            .entities
            .clear();
        let empty = viewport.render(&mut shell);
        save(&format!("two_d_sprite_{turn}"), &drawn);
        let (min, max) = bounds_of_change(&drawn, &empty);
        let (a, b) = (pixel(&shell, corners[0]), pixel(&shell, corners[1]));
        let (expected_min, expected_max) = (a.min(b), a.max(b));
        assert!(
            min.distance(expected_min) < 1.5,
            "{min} is not {expected_min}"
        );
        assert!(
            max.distance(expected_max) < 1.5,
            "{max} is not {expected_max}"
        );
    }
}

/// Criterion 4: a selected sprite is marked by its rectangle in the colour of the selection.
#[test]
fn req_editor_148_a_selected_sprite_is_marked_by_its_rectangle() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = crate::support::session(&dir);
    session.new_scene();
    *session.active_document_mut().expect("scene") = scene_with(&sprite(&dir), 0.0);
    session.set_2d(true);
    let id = session.active_document().expect("scene").entities[0].id;
    session.set_selection(vec![id]);
    // No gizmo over the lower edge.
    session.gizmo_mode = vibe_editor::session::GizmoMode::Select;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    let picture = harness.render().expect("a picture");
    let rect = harness.state().viewport.rect;
    let view = harness
        .state()
        .session
        .camera
        .view(Vec2::new(rect.width(), rect.height()));
    let on_screen = |point: Vec3| {
        let local = view.point_of(point).expect("in front");
        rect.min + egui::vec2(local.x, local.y)
    };
    let selected = [
        VIEWPORT_SELECTION.r(),
        VIEWPORT_SELECTION.g(),
        VIEWPORT_SELECTION.b(),
    ];
    let is_marked = |at: egui::Pos2| {
        let near = (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy)));
        near.into_iter().any(|(dx, dy)| {
            let pixel = picture.get_pixel((at.x as i32 + dx) as u32, (at.y as i32 + dy) as u32);
            pixel
                .0
                .iter()
                .zip(selected)
                .all(|(a, b)| a.abs_diff(b) <= 8)
        })
    };
    // The middle of each edge, and not the middle of the sprite.
    for edge in [(1.0, 0.0), (1.0, 2.0), (-1.0, 1.0), (3.0, 1.0)] {
        let point = Vec3::new(edge.0, edge.1 - 1.0, 0.0);
        assert!(is_marked(on_screen(point)), "the edge at {point}");
    }
    assert!(!is_marked(on_screen(Vec3::new(1.0, 0.0, 0.0))), "inside");
}

/// Criterion 2: the grid of the 2D mode lies in the plane of X and Y: the line of the X axis
/// is red and that of the Y axis green.
#[test]
fn req_editor_148_the_grid_lies_in_the_plane_of_x_and_y() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = shell_2d(&dir, SceneDocument::new("Plane"));
    let mut viewport = Viewport::new();
    shell.session.show_grid = true;
    let picture = viewport.render(&mut shell);
    save("two_d_grid", &picture);
    let colour = |point: Vec3| {
        let at = pixel(&shell, point);
        let around = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy)));
        let pixels = around.map(|(dx, dy)| {
            picture
                .get_pixel((at.x as i32 + dx) as u32, (at.y as i32 + dy) as u32)
                .0
        });
        pixels.max_by_key(|p| p[0].abs_diff(p[1])).expect("a pixel")
    };
    let (x_axis, y_axis) = (colour(Vec3::X * 2.5), colour(Vec3::Y * 2.5));
    assert!(x_axis[0] > x_axis[1] + 80, "{x_axis:?}");
    assert!(y_axis[1] > y_axis[0] + 40, "{y_axis:?}");
}

#[test]
fn req_editor_298_both_views_show_the_sprite_without_mesh_lines() {
    use vibe_editor::session::ViewMode;
    let dir = TempDir::new().expect("temp dir");
    let mut shell = shell_2d(&dir, scene_with(&sprite(&dir), 0.));
    let mut viewport = Viewport::new();
    shell.session.view_mode = ViewMode::Unlit;
    let plain = viewport.render(&mut shell);
    shell.session.view_mode = ViewMode::Wireframe;
    let wire = viewport.render(&mut shell);
    assert_eq!(plain.as_raw(), wire.as_raw());
    assert!(wire.pixels().filter(|p| p.0[0] > 245).count() > 100);
}
