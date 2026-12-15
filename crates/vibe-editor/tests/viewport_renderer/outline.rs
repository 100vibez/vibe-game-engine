//! One line of constant width around the silhouette of the selection (REQ-EDITOR-240).
//!
//! The scenes are seen from the front in orthographic projection, so that a box's edges are
//! rows and columns of pixels.

use glam::{Vec3, Vec4Swizzles};
use image::{Rgba, RgbaImage};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::shell::EditorShell;
use vibe_editor::viewport::AxisView;
use vibe_scene::{SceneBuilderExt, SceneDocument};

use super::{matte, shell};
use crate::support::viewport::{differing, save, Viewport, SIZE};

/// The colour of the selection.
const SELECTED: Rgba<u8> = Rgba([255, 160, 40, 255]);

/// A box of `size` at `centre`, in a grey that the line stands out from.
fn add_box(scene: &mut SceneDocument, centre: Vec3, size: Vec3) -> Uuid {
    let cube = scene.spawn_cube().position_vec(centre);
    let cube = cube.scale(size.x, size.y, size.z);
    cube.material(matte(0.3, 0.3, 0.3)).build()
}

/// `scene` seen from the front, 10 metres away, at `scale` pixels to a point.
fn front_view(dir: &TempDir, scene: SceneDocument, scale: f32) -> EditorShell {
    let mut shell = shell(dir, scene);
    let camera = &mut shell.session.camera;
    camera.orthographic = true;
    camera.look_along(AxisView::Front);
    camera.target = Vec3::ZERO;
    camera.distance = 10.0;
    let [width, height] = SIZE.map(|size| size as f32 / scale);
    shell.viewport.rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    shell
}

/// Where a point of the world is in the picture, in pixels.
fn at(shell: &EditorShell, point: Vec3) -> (f32, f32) {
    let [width, height] = SIZE.map(|size| size as f32);
    let matrix = shell.session.camera.view_projection_matrix(width / height);
    let clip = matrix * point.extend(1.0);
    let ndc = clip.xy() / clip.w;
    ((ndc.x * 0.5 + 0.5) * width, (0.5 - ndc.y * 0.5) * height)
}

/// How many metres a pixel is in the front view.
fn metres_per_pixel(shell: &EditorShell) -> f32 {
    shell.session.camera.orthographic_height() / SIZE[1] as f32
}

/// The pictures of `shell` without and with `selection`.
fn pictures(shell: &mut EditorShell, selection: Vec<Uuid>, name: &str) -> (RgbaImage, RgbaImage) {
    let mut viewport = Viewport::new();
    shell.session.set_selection(Vec::new());
    let plain = viewport.render(shell);
    shell.session.set_selection(selection);
    let marked = viewport.render(shell);
    save(name, &marked);
    (plain, marked)
}

/// Whether a pixel has the colour of the selection.
fn is_line(pixel: Rgba<u8>) -> bool {
    pixel
        .0
        .iter()
        .zip(SELECTED.0)
        .all(|(a, b)| a.abs_diff(b) <= 2)
}

/// The columns of a row from `from` on, in the direction `step`, while `test` holds.
fn run_of(
    picture: &RgbaImage,
    row: u32,
    from: u32,
    step: i32,
    test: impl Fn(Rgba<u8>) -> bool,
) -> u32 {
    let mut count = 0;
    let mut x = from as i32;
    while (0..picture.width() as i32).contains(&x) && test(*picture.get_pixel(x as u32, row)) {
        count += 1;
        x += step;
    }
    count
}

/// REQ-EDITOR-240, criterion 1: across a straight edge the line is 2 points wide: 2 pixels
/// at 1 pixel to a point, and 4 at 2.
#[test]
fn req_editor_240_the_line_is_two_points_wide() {
    let dir = TempDir::new().expect("temp dir");
    for scale in [1.0, 2.0] {
        let mut scene = SceneDocument::new("Scene");
        let cube = add_box(&mut scene, Vec3::ZERO, Vec3::splat(2.0));
        let mut shell = front_view(&dir, scene, scale);
        let (_, marked) = pictures(&mut shell, vec![cube], &format!("outline_width_{scale}x"));
        let (right, middle) = at(&shell, Vec3::X);
        let (left, _) = at(&shell, Vec3::NEG_X);
        let row = middle as u32;
        // From the first pixel whose centre is outside the box, on each side.
        let right = run_of(&marked, row, right.round() as u32, 1, is_line);
        let left = run_of(&marked, row, left.round() as u32 - 1, -1, is_line);
        let wanted = (2.0 * scale) as u32;
        assert_eq!((left, right), (wanted, wanted), "{scale}x");
    }
}

/// A colour of 8 bits in linear light.
fn linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// How much of a pixel the line covers: how far its colour went from the picture without a
/// selection to the colour of the selection, in linear light, in the channel that differs
/// most.
fn line_coverage(plain: Rgba<u8>, marked: Rgba<u8>) -> f32 {
    let channel = (0..3)
        .max_by(|a, b| {
            let span = |c: usize| (linear(SELECTED[c]) - linear(plain[c])).abs();
            span(*a).total_cmp(&span(*b))
        })
        .expect("a channel");
    let span = linear(SELECTED[channel]) - linear(plain[channel]);
    ((linear(marked[channel]) - linear(plain[channel])) / span).clamp(0.0, 1.0)
}

/// REQ-EDITOR-240, criterion 1: across an edge at 20 degrees the line is 2 points wide too,
/// within a third of a pixel, measured across the line from what it covers of each pixel.
#[test]
fn req_editor_240_the_line_is_two_points_wide_on_a_slanted_edge() {
    let dir = TempDir::new().expect("temp dir");
    let angle = 20.0_f32;
    for scale in [1.0, 2.0] {
        let mut scene = SceneDocument::new("Scene");
        let bar = scene.spawn_cube().scale(6.0, 1.0, 0.5);
        let bar = bar.rotation_degrees(0.0, 0.0, angle);
        let bar = bar.material(matte(0.3, 0.3, 0.3)).build();
        let mut shell = front_view(&dir, scene, scale);
        let (plain, marked) = pictures(&mut shell, vec![bar], &format!("outline_slanted_{scale}x"));
        // Down each column above the bar's middle, from x = -1.5 to 1.5 metres: the line
        // along its top edge.
        let (from, _) = at(&shell, Vec3::NEG_X * 1.5);
        let (to, _) = at(&shell, Vec3::X * 1.5);
        let mut widths = Vec::new();
        for x in (from as u32..to as u32).step_by(3) {
            let world_x = (x as f32 + 0.5 - SIZE[0] as f32 / 2.0) * metres_per_pixel(&shell);
            let middle = at(
                &shell,
                Vec3::new(world_x, world_x * angle.to_radians().tan(), 0.0),
            )
            .1;
            let covered: f32 = (0..middle as u32)
                .map(|y| line_coverage(*plain.get_pixel(x, y), *marked.get_pixel(x, y)))
                .sum();
            widths.push(covered * angle.to_radians().cos());
        }
        let mean = widths.iter().sum::<f32>() / widths.len() as f32;
        let wanted = 2.0 * scale;
        assert!(
            (mean - wanted).abs() < 0.34,
            "{scale}x: {mean} pixels, not {wanted}"
        );
    }
}

/// REQ-EDITOR-240, criterion 2: a bar 2 pixels wide keeps its pixels, with the line beside
/// it on each side.
#[test]
fn req_editor_240_a_thin_bar_is_not_filled() {
    let dir = TempDir::new().expect("temp dir");
    let probe = front_view(&dir, SceneDocument::new("Scene"), 1.0);
    let pixel = metres_per_pixel(&probe);
    let mut scene = SceneDocument::new("Scene");
    // Centred on the boundary between two columns: the centres of both are inside.
    let bar = add_box(&mut scene, Vec3::ZERO, Vec3::new(2.0 * pixel, 3.0, 0.1));
    let mut shell = front_view(&dir, scene, 1.0);
    let (plain, marked) = pictures(&mut shell, vec![bar], "outline_thin_bar");
    let (x, y) = at(&shell, Vec3::ZERO);
    let (x, y) = (x.round() as u32, y as u32);
    for row in [y - 20, y, y + 20] {
        for column in [x - 1, x] {
            let (before, after) = (plain.get_pixel(column, row), marked.get_pixel(column, row));
            assert_eq!(before, after, "the bar at ({column}, {row})");
        }
        assert!(
            is_line(*marked.get_pixel(x + 1, row)),
            "right of the bar, row {row}"
        );
        assert!(
            is_line(*marked.get_pixel(x - 2, row)),
            "left of the bar, row {row}"
        );
    }
}

/// REQ-EDITOR-240, criterion 3: two selected boxes 10 points apart have no line between
/// them; 30 points apart, a line along each.
#[test]
fn req_editor_240_a_narrow_gap_has_no_line() {
    let dir = TempDir::new().expect("temp dir");
    let probe = front_view(&dir, SceneDocument::new("Scene"), 1.0);
    let pixel = metres_per_pixel(&probe);
    for (gap, lined) in [(10.0, false), (30.0, true)] {
        let mut scene = SceneDocument::new("Scene");
        let half = gap * pixel / 2.0;
        let size = Vec3::new(1.0, 3.0, 0.5);
        let left = add_box(&mut scene, Vec3::NEG_X * (half + 0.5), size);
        let right = add_box(&mut scene, Vec3::X * (half + 0.5), size);
        let mut shell = front_view(&dir, scene, 1.0);
        let name = format!("outline_gap_{gap}");
        let (plain, marked) = pictures(&mut shell, vec![left, right], &name);
        let (x, y) = at(&shell, Vec3::ZERO);
        let (x, y) = (x as u32, y as u32);
        assert_eq!(
            plain.get_pixel(x, y),
            marked.get_pixel(x, y),
            "{gap}: the middle"
        );
        let lines = (x - gap as u32 / 2..=x + gap as u32 / 2)
            .filter(|column| is_line(*marked.get_pixel(*column, y)))
            .count();
        let wanted = if lined { 4 } else { 0 };
        assert_eq!(lines, wanted, "{gap} points apart");
    }
}

/// REQ-EDITOR-240, criterion 4: where the selected box is hidden behind another one, the
/// line beside it is fainter; where it is seen, the line has the colour of the selection.
#[test]
fn req_editor_240_a_hidden_part_has_a_fainter_line() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let selected = add_box(&mut scene, Vec3::ZERO, Vec3::new(2.0, 2.0, 0.5));
    // A wall in front of the right half, reaching beyond the box.
    add_box(
        &mut scene,
        Vec3::new(2.0, 0.0, 1.0),
        Vec3::new(4.0, 4.0, 0.5),
    );
    let mut shell = front_view(&dir, scene, 1.0);
    let (plain, marked) = pictures(&mut shell, vec![selected], "outline_hidden");
    let (right, row) = at(&shell, Vec3::X);
    let (left, _) = at(&shell, Vec3::NEG_X);
    let row = row as u32;
    let seen = *marked.get_pixel(left.round() as u32 - 1, row);
    assert!(is_line(seen), "beside the seen part: {seen:?}");
    let (x, y) = (right.round() as u32, row);
    let (before, hidden) = (plain.get_pixel(x, y).0, marked.get_pixel(x, y).0);
    // In linear light the line covers 35 % of the wall; in the picture's sRGB, about 60 %
    // of the way from the wall to the colour of the selection in red.
    let red = |value: u8| f32::from(value) - f32::from(before[0]);
    let share = red(hidden[0]) / red(SELECTED[0]);
    assert!(
        (0.4..0.8).contains(&share),
        "{before:?} to {hidden:?}: {share}"
    );
}

/// REQ-EDITOR-240, criterion 6: while nothing changes the line is drawn again as it was, and
/// when the selected box moves after the picture has settled, the line moves with it.
#[test]
fn req_editor_240_a_still_view_keeps_the_line_and_a_move_redraws_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let cube = add_box(&mut scene, Vec3::ZERO, Vec3::splat(2.0));
    let mut shell = front_view(&dir, scene, 1.0);
    shell.session.set_selection(vec![cube]);
    let mut viewport = Viewport::new();
    let (settled, _) = viewport.settle(&mut shell);
    let again = viewport.render(&mut shell);
    assert_eq!(differing(&settled, &again), 0, "the still picture changed");
    let (right, row) = at(&shell, Vec3::X);
    let (right, row) = (right.round() as u32, row as u32);
    assert!(is_line(*again.get_pixel(right, row)), "the line before");

    let document = shell.session.active_document_mut().expect("scene");
    let entity = document.entities.iter_mut().find(|e| e.id == cube);
    entity.expect("the box").transform.position = Vec3::X;
    let moved = viewport.render(&mut shell);
    save("outline_moved", &moved);
    let (new_right, _) = at(&shell, Vec3::X * 2.0);
    assert!(
        is_line(*moved.get_pixel(new_right.round() as u32, row)),
        "the line after"
    );
    assert!(
        !is_line(*moved.get_pixel(right, row)),
        "the line where the box was"
    );
}
