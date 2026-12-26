//! The grid of the viewport reaches the horizon without shimmering (REQ-EDITOR-180).
//!
//! What the grid adds to a pixel is measured as the difference between the picture with the
//! grid and the same picture without it.

use glam::{Vec3, Vec4Swizzles};
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::shell::EditorShell;
use vibe_editor::viewport::AxisView;
use vibe_scene::{SceneBuilderExt, SceneDocument};

use super::{matte, shell, without_dithering};
use crate::support::viewport::{save, Viewport, SIZE};

/// The pitch of the view that the editor starts with (REQ-EDITOR-170): the horizon a
/// quarter of the picture's height below its top edge, the eye 2 metres above the ground.
pub(super) fn start_pitch(fov: f32) -> f32 {
    (0.5 * (fov / 2.0).tan()).atan()
}

/// An empty scene seen from the start view, with the grid on.
fn start_view(dir: &TempDir) -> EditorShell {
    let mut shell = shell(dir, SceneDocument::new("Scene"));
    let camera = &mut shell.session.camera;
    camera.pitch = start_pitch(camera.fov);
    camera.distance = 10.0;
    camera.target = Vec3::ZERO;
    shell.session.show_grid = true;
    shell
}

/// Makes the pane `scale` pixels to a point, as on a screen of that density.
fn set_scale(shell: &mut EditorShell, scale: f32) {
    let [width, height] = SIZE.map(|size| size as f32 / scale);
    shell.viewport.rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
}

/// What the grid adds to each pixel: the sum over the channels of the difference.
struct Added {
    width: u32,
    values: Vec<f32>,
}

impl Added {
    /// Draws the state of `shell` without and with the grid.
    fn measure(viewport: &mut Viewport, shell: &mut EditorShell, name: &str) -> Self {
        shell.session.show_grid = false;
        let plain = viewport.render(shell);
        shell.session.show_grid = true;
        let with_grid = viewport.render(shell);
        save(name, &with_grid);
        Self::between(&plain, &with_grid)
    }

    fn between(plain: &RgbaImage, with_grid: &RgbaImage) -> Self {
        let values = plain
            .pixels()
            .zip(with_grid.pixels())
            .map(|(a, b)| (0..3).map(|c| f32::from(a[c].abs_diff(b[c]))).sum())
            .collect();
        Self {
            width: plain.width(),
            values,
        }
    }

    fn row(&self, y: u32) -> &[f32] {
        let start = (y * self.width) as usize;
        &self.values[start..start + self.width as usize]
    }

    /// The largest change of a pixel from `before`, from the row `top` down, and where.
    fn most_change(&self, before: &Self, top: u32) -> (f32, (u32, u32)) {
        let start = (top * self.width) as usize;
        let pairs = self
            .values
            .iter()
            .zip(&before.values)
            .enumerate()
            .skip(start);
        let (index, change) = pairs
            .map(|(index, (now, then))| (index, (now - then).abs()))
            .fold(
                (0, 0.0),
                |best, next| if next.1 > best.1 { next } else { best },
            );
        let index = index as u32;
        (change, (index % self.width, index / self.width))
    }

    /// The mean of a row.
    fn mean(&self, y: u32) -> f32 {
        self.row(y).iter().sum::<f32>() / self.width as f32
    }

    /// How much a row alternates from pixel to pixel: the mean of the second difference.
    /// It is near 0 where the grid is even, and large where its lines are denser than the
    /// pixels.
    fn alternation(&self, y: u32) -> f32 {
        let row = self.row(y);
        let sum: f32 = row
            .windows(3)
            .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
            .sum();
        sum / (row.len() - 2) as f32
    }
}

/// The row of the picture where the horizon is.
fn horizon_row(shell: &EditorShell) -> u32 {
    let camera = &shell.session.camera;
    let up = camera.pitch.tan() / (camera.fov / 2.0).tan();
    ((0.5 - 0.5 * up) * SIZE[1] as f32).round() as u32
}

/// REQ-EDITOR-180, criterion 1: from the start view, every row below the horizon has the
/// grid, and no row above it.
#[test]
fn req_editor_180_the_grid_reaches_the_horizon() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = start_view(&dir);
    let mut viewport = Viewport::new();
    for scale in [1.0, 2.0] {
        set_scale(&mut shell, scale);
        let added = Added::measure(&mut viewport, &mut shell, &format!("grid_start_{scale}x"));
        let horizon = horizon_row(&shell);
        for y in 0..horizon - 1 {
            assert_eq!(added.mean(y), 0.0, "{scale}x: row {y} is above the horizon");
        }
        for y in horizon + 2..SIZE[1] {
            let mean = added.mean(y);
            assert!(
                mean > 1.0,
                "{scale}x: row {y}, {} below the horizon: {mean}",
                y - horizon
            );
        }
    }
}

/// REQ-EDITOR-180, criterion 2: the grid moves with the camera as a picture that is smooth
/// at the scale of a pixel. The camera turns in steps of a tenth of a pixel. A line that is
/// smoothed moves its colour by a tenth of a pixel too, which changes a pixel by a tenth of
/// the line's contrast at most; a line of whole pixels, or lines denser than the pixels,
/// change some pixels by all of it. And the last rows before the horizon are even. From the
/// start view, and from 17 centimetres above the ground, looking 1 degree down.
#[test]
fn req_editor_180_nothing_shimmers_near_the_horizon() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    for (view, pitch) in [("start", None), ("grazing", Some(1.0_f32.to_radians()))] {
        let mut shell = start_view(&dir);
        // A turn by a tenth of a pixel changes a colour by less than the noise of dithering.
        without_dithering(&mut shell);
        if let Some(pitch) = pitch {
            shell.session.camera.pitch = pitch;
        }
        for scale in [1.0, 2.0] {
            set_scale(&mut shell, scale);
            turn_in_tenths(&mut viewport, &mut shell, &format!("{view}_{scale}x"));
        }
    }
}

/// Turns the camera five times by a tenth of a pixel, and checks each picture against the
/// last.
fn turn_in_tenths(viewport: &mut Viewport, shell: &mut EditorShell, name: &str) {
    let horizon = horizon_row(shell);
    let scale = SIZE[1] as f32 / shell.viewport.rect.height();
    let tenth = shell.session.camera.fov / SIZE[1] as f32 / 10.0;
    let mut last: Option<Added> = None;
    for step in 0..5 {
        let added = Added::measure(viewport, shell, &format!("grid_turned_{name}_{step}"));
        for y in horizon + 1..horizon + 1 + 2 * scale as u32 {
            let alternation = added.alternation(y);
            assert!(
                alternation < 0.5,
                "{name}, step {step}, row {y}: {alternation}"
            );
        }
        if let Some(last) = &last {
            let (most, at) = added.most_change(last, horizon + 1);
            assert!(most < 24.0, "{name}, step {step}: {most} at {at:?}");
        }
        last = Some(added);
        shell.session.camera.look(1.0, 0.0, tenth);
    }
}

/// A shell with an empty scene seen along `view` in orthographic projection from
/// `distance`, with the grid on.
fn orthographic(dir: &TempDir, view: AxisView, distance: f32) -> EditorShell {
    let mut shell = shell(dir, SceneDocument::new("Scene"));
    let camera = &mut shell.session.camera;
    camera.orthographic = true;
    camera.look_along(view);
    camera.target = Vec3::ZERO;
    camera.distance = distance;
    shell
}

/// The pixel that shows a point of the world.
pub(super) fn pixel(shell: &EditorShell, point: Vec3) -> (u32, u32) {
    let [width, height] = SIZE.map(|size| size as f32);
    let matrix = shell.session.camera.view_projection_matrix(width / height);
    let clip = matrix * point.extend(1.0);
    let at = clip.xy() / clip.w;
    (
        ((at.x * 0.5 + 0.5) * width) as u32,
        ((0.5 - at.y * 0.5) * height) as u32,
    )
}

/// The most that the grid adds within 2 pixels of a point of the world.
fn near(added: &Added, shell: &EditorShell, point: Vec3) -> f32 {
    let (x, y) = pixel(shell, point);
    let around = (x - 2..=x + 2).flat_map(|x| (y - 2..=y + 2).map(move |y| (x, y)));
    around
        .map(|(x, y)| added.values[(y * added.width + x) as usize])
        .fold(0.0, f32::max)
}

/// REQ-EDITOR-180, criterion 3: seen from close, the lines of every metre are drawn; seen
/// from far, they have given way to those of every ten metres, and the picture between
/// those is even.
#[test]
fn req_editor_180_minor_lines_give_way_to_major_lines() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    let mut close = orthographic(&dir, AxisView::Top, 10.0);
    let added = Added::measure(&mut viewport, &mut close, "grid_top_close");
    let (minor, between) = (Vec3::new(2.0, 0.0, 1.5), Vec3::new(2.5, 0.0, 1.5));
    let (on, off) = (near(&added, &close, minor), near(&added, &close, between));
    assert!(on > off + 40.0, "a line of a metre: {on}, beside it {off}");

    let mut far = orthographic(&dir, AxisView::Top, 400.0);
    let added = Added::measure(&mut viewport, &mut far, "grid_top_far");
    let major = near(&added, &far, Vec3::new(30.0, 0.0, 15.0));
    let row = pixel(&far, Vec3::new(0.0, 0.0, 15.0)).1;
    // Between the lines of 20 and 30 metres, away from both.
    let (from, to) = (pixel(&far, Vec3::X * 21.5).0, pixel(&far, Vec3::X * 28.5).0);
    let between = &added.row(row)[from as usize..to as usize];
    let (least, most) = between
        .iter()
        .fold((f32::MAX, 0.0_f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(
        most - least < 6.0,
        "between the lines of ten metres: {least} to {most}"
    );
    assert!(
        major > most + 20.0,
        "a line of ten metres: {major}, between {most}"
    );
}

/// REQ-EDITOR-180, criteria 4 and 5: an orthographic view from the front has the grid of
/// X and Y, with the X axis red and the Y axis green.
#[test]
fn req_editor_180_a_view_from_the_front_has_the_grid_facing_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    let mut shell = orthographic(&dir, AxisView::Front, 10.0);
    let added = Added::measure(&mut viewport, &mut shell, "grid_front");
    let picture = viewport.render(&mut shell);
    let colour = |point: Vec3| {
        let (x, y) = pixel(&shell, point);
        let around = (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
        let pixels = around.map(|(x, y)| picture.get_pixel(x, y).0);
        pixels.max_by_key(|p| p[0].abs_diff(p[1])).expect("a pixel")
    };
    let (x_axis, y_axis) = (colour(Vec3::X * 2.5), colour(Vec3::Y * 1.5));
    assert!(x_axis[0] > x_axis[1] + 80, "{x_axis:?}");
    assert!(y_axis[1] > y_axis[0] + 40, "{y_axis:?}");
    let line = near(&added, &shell, Vec3::new(1.0, 1.5, 0.0));
    assert!(line > 40.0, "a line of a metre: {line}");
}

/// The two orthographic views of the tests of the grid's depth, each with the axis of the
/// world that points from the grid's plane to the camera.
const FACING: [(AxisView, Vec3); 2] = [(AxisView::Top, Vec3::Y), (AxisView::Front, Vec3::Z)];

/// The point in the plane of the grid that `up` crosses, below `point`.
fn in_plane(point: Vec3, up: Vec3) -> Vec3 {
    point - up * point.dot(up)
}

/// A box `size` metres wide, `thickness` thick across the plane of the grid that `up`
/// crosses, whose face towards the camera lies `height` metres above that plane.
fn slab(scene: &mut SceneDocument, up: Vec3, size: f32, thickness: f32, height: f32) {
    let centre = up * (height - thickness / 2.0);
    let scale = Vec3::splat(size) - up * (size - thickness);
    let cube = scene.spawn_cube().position(centre.x, centre.y, centre.z);
    let cube = cube.scale(scale.x, scale.y, scale.z);
    cube.material(matte(0.8, 0.4, 0.2)).build();
}

/// REQ-EDITOR-180, criterion 7: in the Top and Front views a box whose top is a centimetre
/// above the plane of the grid hides the grid, as a box above the ground does in
/// perspective (REQ-EDITOR-071). Before, the grid counted 20 centimetres nearer than it is
/// in orthographic projection, and was drawn over such a box.
#[test]
fn req_editor_180_a_box_above_the_plane_hides_the_grid_in_orthographic_views() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    for (view, up) in FACING {
        let mut shell = orthographic(&dir, view, 10.0);
        let document = shell.session.active_document_mut().expect("scene");
        slab(document, up, 4.0, 0.01, 0.01);
        shell.session.show_grid = false;
        let plain = viewport.render(&mut shell);
        let added = Added::measure(&mut viewport, &mut shell, &format!("grid_box_{view:?}"));

        let document = shell.session.active_document_mut().expect("scene");
        document.entities.clear();
        shell.session.show_grid = false;
        let empty = viewport.render(&mut shell);
        let mut of_box = 0;
        for (x, y, pixel) in plain.enumerate_pixels() {
            if pixel != empty.get_pixel(x, y) {
                of_box += 1;
                let index = (y * added.width + x) as usize;
                assert_eq!(added.values[index], 0.0, "{view:?}: the grid at ({x}, {y})");
            }
        }
        assert!(of_box > 10_000, "{view:?}: the box has {of_box} pixels");
        // Beside the box, on the line of X = 3 metres, the grid is there.
        let beside = in_plane(Vec3::new(3.0, 0.5, 0.5), up);
        let line = near(&added, &shell, beside);
        assert!(line > 40.0, "{view:?}: a line beside the box: {line}");
    }
}

/// REQ-EDITOR-180, criterion 7: where a floor's face lies in the plane of the grid, every
/// part of the lines is drawn over it, with no gaps where the two depths would fight, in
/// orthographic projection from close and from far and in perspective.
#[test]
fn req_editor_180_a_floor_in_the_plane_shows_the_whole_grid() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    // The name, the shell, the axis towards the camera and the spacing of the lines drawn.
    let mut views: Vec<(String, EditorShell, Vec3, f32)> = Vec::new();
    for (view, up) in FACING {
        for (distance, spacing) in [(10.0, 1.0), (65.0, 10.0)] {
            let shell = orthographic(&dir, view, distance);
            views.push((format!("{view:?}_{distance}"), shell, up, spacing));
        }
    }
    views.push(("perspective".into(), start_view(&dir), Vec3::Y, 1.0));
    for (name, mut shell, up, spacing) in views {
        let document = shell.session.active_document_mut().expect("scene");
        slab(document, up, 400.0, 1.0, 0.0);
        let added = Added::measure(&mut viewport, &mut shell, &format!("grid_floor_{name}"));
        // The axes of the plane: X, and the other one.
        let (u, v) = (Vec3::X, Vec3::ONE - Vec3::X - up);
        // Along a line of each direction, every few pixels.
        for step in 0..=40 {
            let along = spacing * (-2.0 + 0.1 * step as f32);
            for point in [u * spacing + v * along, u * along + v * spacing] {
                let line = near(&added, &shell, point);
                assert!(line > 10.0, "{name}: the line at {point}: {line}");
            }
        }
    }
}

#[test]
fn req_editor_289_the_grid_still_reaches_the_horizon_and_turns_smoothly() {
    let dir = TempDir::new().expect("dir");
    let mut viewport = Viewport::new();
    for scale in [1.0, 2.0] {
        for grazing in [false, true] {
            let mut shell = start_view(&dir);
            let scene = shell.session.active_document_mut().expect("scene");
            vibe_editor::scene::starter::add_daylight(scene);
            // A turn by a tenth of a pixel changes a colour by less than the noise of dithering.
            without_dithering(&mut shell);
            if grazing {
                shell.session.camera.pitch = 1.0_f32.to_radians();
            }
            set_scale(&mut shell, scale);
            let name = format!("ground_{scale}x_grazing_{grazing}");
            // REQ-EDITOR-180 c1 specifies row coverage from Start, c2 motion from both.
            if !grazing {
                let added = Added::measure(&mut viewport, &mut shell, &name);
                let horizon = horizon_row(&shell);
                assert!((0..horizon - 1).all(|y| added.mean(y) == 0.0));
                assert!((horizon + 2..SIZE[1]).all(|y| added.mean(y) > 1.0));
            }
            turn_in_tenths(&mut viewport, &mut shell, &name);
        }
    }
}
