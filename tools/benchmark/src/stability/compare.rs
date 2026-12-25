//! How much each part of a picture changed since the frame before, with the motion of the
//! camera taken out.

use vibe_engine::math::{Mat4, Vec4};

/// Pixels of a part of the picture, on each side.
pub const PART: usize = 24;
/// How far, as a share, the distance of a surface may be from the one that is expected, so
/// that it counts as the same surface.
const SAME_SURFACE: f32 = 0.02;
/// What the depth of one place differs by when it is calculated twice.
const ROUNDING: f32 = 5e-7;
/// The depth of a pixel that shows nothing solid.
const SKY: f32 = 1.0;

/// A picture with what is needed to find its surfaces in another one.
pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and alpha of each pixel, as the display gets them.
    pub pixels: Vec<u8>,
    /// From 0 at the near plane to 1 at the far plane, for a camera with perspective.
    pub depth: Vec<f32>,
    /// From the world into the picture.
    pub view_projection: Mat4,
}

/// How a part of the picture differs from the same places in the frame before, in steps of
/// 255.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Change {
    /// The mean difference of each colour. Light that comes at once shows here.
    pub step: [f32; 3],
    /// The mean size of the difference of its pixels. Noise shows here too.
    pub pixels: f32,
    /// Share of the pixels whose place was in the picture before.
    pub seen: f32,
}

impl Change {
    /// The difference of the colour that changed most.
    pub fn largest(&self) -> f32 {
        let larger = |a: f32, b: &f32| if b.abs() > a.abs() { *b } else { a };
        self.step.iter().fold(0.0, larger)
    }
}

/// Number of parts across and down.
pub fn parts(width: usize, height: usize) -> (usize, usize) {
    (width.div_ceil(PART), height.div_ceil(PART))
}

/// The change of each part of the picture `now` since `before`, row by row.
pub fn changes(before: &Frame, now: &Frame) -> Vec<Change> {
    let (across, down) = parts(now.width, now.height);
    let mut changes = vec![Change::default(); across * down];
    let earlier = Earlier {
        frame: before,
        from_now: before.view_projection * now.view_projection.inverse(),
        still: before.view_projection == now.view_projection,
    };
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get().min(8));
    let rows = down.div_ceil(threads);
    std::thread::scope(|scope| {
        for (band, changes) in changes.chunks_mut(rows * across).enumerate() {
            let earlier = &earlier;
            scope.spawn(move || earlier.fill(now, band * rows, changes));
        }
    });
    changes
}

/// The frame before, and how to find the places of this one in it.
struct Earlier<'a> {
    frame: &'a Frame,
    from_now: Mat4,
    /// Whether the camera stands still, so that each pixel has its place already.
    still: bool,
}

impl Earlier<'_> {
    /// The changes of the parts from a row on.
    fn fill(&self, now: &Frame, row: usize, changes: &mut [Change]) {
        let across = parts(now.width, now.height).0;
        for (i, change) in changes.iter_mut().enumerate() {
            *change = self.change_of(now, i % across, row + i / across);
        }
    }

    /// The change of one part.
    fn change_of(&self, now: &Frame, column: usize, row: usize) -> Change {
        let (left, top) = (column * PART, row * PART);
        let (right, bottom) = ((left + PART).min(now.width), (top + PART).min(now.height));
        let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        let seen =
            places.filter_map(|(x, y)| Some((y * now.width + x, self.colour_at(now, x, y)?)));
        let mut change = Change::default();
        for (pixel, old) in seen {
            let colour = colour(now, pixel);
            let differences: [f32; 3] = std::array::from_fn(|c| colour[c] - old[c]);
            change.pixels += differences.iter().fold(0.0, |a: f32, b| a.max(b.abs()));
            change.step = std::array::from_fn(|c| change.step[c] + differences[c]);
            change.seen += 1.0;
        }
        let found = change.seen.max(1.0);
        change.pixels /= found;
        change.step = change.step.map(|step| step / found);
        change.seen /= ((right - left) * (bottom - top)) as f32;
        change
    }

    /// The colour that the surface in a pixel of `now` had, if it was in the picture.
    fn colour_at(&self, now: &Frame, x: usize, y: usize) -> Option<[f32; 3]> {
        let (width, height) = (now.width, now.height);
        let depth = now.depth[y * width + x];
        if self.still {
            let i = y * width + x;
            return same_surface(self.frame.depth[i], depth).then(|| colour(self.frame, i));
        }
        let across = (x as f32 + 0.5) / width as f32 * 2.0 - 1.0;
        let up = 1.0 - (y as f32 + 0.5) / height as f32 * 2.0;
        let place = self.from_now * Vec4::new(across, up, depth, 1.0);
        if place.w <= 0.0 {
            return None;
        }
        let place = place.truncate() / place.w;
        let u = (place.x * 0.5 + 0.5) * width as f32 - 0.5;
        let v = (0.5 - place.y * 0.5) * height as f32 - 0.5;
        let (last_u, last_v) = ((width - 1) as f32, (height - 1) as f32);
        // The picture ends half a pixel beyond the middle of its last ones.
        if u < -0.5 || v < -0.5 || u > last_u + 0.5 || v > last_v + 0.5 {
            return None;
        }
        let (u, v) = (u.clamp(0.0, last_u), v.clamp(0.0, last_v));
        let (left, top) = (u as usize, v as usize);
        let (right, below) = ((left + 1).min(width - 1), (top + 1).min(height - 1) * width);
        let top = top * width;
        let around = [top + left, top + right, below + left, below + right];
        let mix = |values: [f32; 4]| {
            let [a, b, c, d] = values;
            let (above, under) = (a + (b - a) * u.fract(), c + (d - c) * u.fract());
            above + (under - above) * v.fract()
        };
        let depths = around.map(|i| self.frame.depth[i]);
        let same = if depth >= SKY {
            depths.iter().all(|depth| *depth >= SKY)
        } else {
            // The depth of a flat surface changes evenly over the picture, so that between
            // the pixels it is what is mixed from them, however steeply it is seen.
            same_surface(mix(depths), place.z)
        };
        let colours = around.map(|i| colour(self.frame, i));
        same.then(|| std::array::from_fn(|c| mix(colours.map(|colour| colour[c]))))
    }
}

/// Red, green and blue of a pixel.
fn colour(frame: &Frame, i: usize) -> [f32; 3] {
    std::array::from_fn(|c| f32::from(frame.pixels[i * 4 + c]))
}

/// Whether two depths are those of one surface. What is left to 1 goes with one over the
/// distance, when the far plane is far away.
fn same_surface(depth: f32, expected: f32) -> bool {
    let (left, wanted) = (1.0 - depth, 1.0 - expected);
    (left - wanted).abs() <= SAME_SURFACE * wanted + ROUNDING
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_engine::math::{Quat, Vec3};
    use vibe_engine::renderer::Camera;

    const SIZE: (usize, usize) = (192, 96);

    fn camera(x: f32) -> Mat4 {
        let place = Mat4::from_rotation_translation(Quat::IDENTITY, Vec3::new(x, 0.0, 0.0));
        Camera::perspective(60.0, 0.1, 100.0).projection_matrix(2.0) * place.inverse()
    }

    /// A wall 5 m before the camera, with `light` at each place in metres.
    fn wall(x: f32, light: impl Fn(f32, f32) -> f32) -> Frame {
        let view_projection = camera(x);
        let back = view_projection.inverse();
        let depth = view_projection.project_point3(Vec3::new(x, 0.0, -5.0)).z;
        let (width, height) = SIZE;
        let mut pixels = Vec::new();
        for i in 0..width * height {
            let across = ((i % width) as f32 + 0.5) / width as f32 * 2.0 - 1.0;
            let down = 1.0 - ((i / width) as f32 + 0.5) / height as f32 * 2.0;
            let place = back.project_point3(Vec3::new(across, down, depth));
            let value = light(place.x, place.y).round() as u8;
            pixels.extend([value, value, value, 255]);
        }
        Frame {
            width,
            height,
            pixels,
            depth: vec![depth; width * height],
            view_projection,
        }
    }

    /// Stays between 0 and 225, so that 30 can be added.
    fn slope(x: f32, y: f32) -> f32 {
        110.0 + 12.0 * x + 8.0 * y
    }

    #[test]
    fn the_motion_of_the_camera_is_no_change() {
        let changes = changes(&wall(0.0, slope), &wall(0.3, slope));
        let seen: Vec<_> = changes.iter().filter(|part| part.seen > 0.5).collect();
        assert!(seen.len() > 24, "{} parts were seen before", seen.len());
        for part in seen {
            assert!(part.largest().abs() < 0.3, "{part:?}");
            assert!(part.pixels < 1.0, "{part:?}");
        }
    }

    #[test]
    fn light_that_comes_is_found_where_it_is_while_the_camera_moves() {
        let lit = |x: f32, y: f32| slope(x, y) + if x > 1.0 { 30.0 } else { 0.0 };
        let now = wall(0.3, lit);
        let changes = changes(&wall(0.0, slope), &now);
        let (across, down) = parts(now.width, now.height);
        let edge = now
            .view_projection
            .project_point3(Vec3::new(1.0, 0.0, -5.0))
            .x;
        let edge = (edge * 0.5 + 0.5) * across as f32;
        for (i, part) in changes
            .iter()
            .enumerate()
            .filter(|(_, part)| part.seen > 0.9)
        {
            let left = (i % across) as f32;
            if left > edge {
                assert!((part.largest() - 30.0).abs() < 0.5, "{i}: {part:?}");
            } else if left + 1.0 < edge {
                assert!(part.largest().abs() < 0.5, "{i}: {part:?}");
            }
        }
        assert_eq!(changes.len(), across * down);
    }

    #[test]
    fn what_was_hidden_or_out_of_the_picture_is_not_compared() {
        let mut before = wall(0.0, slope);
        // Something stood before the wall.
        let nearer = before.depth[0] * 0.9;
        before.depth.fill(nearer);
        let hidden = changes(&before, &wall(0.0, slope));
        assert!(hidden.iter().all(|part| *part == Change::default()));
        let far = changes(&wall(0.0, slope), &wall(50.0, slope));
        assert!(far.iter().all(|part| part.seen == 0.0));
    }

    #[test]
    fn noise_changes_the_pixels_of_a_part_and_not_its_mean() {
        let now = wall(0.0, |_, _| 100.0);
        let mut noisy = wall(0.0, |_, _| 100.0);
        for (i, pixel) in noisy.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let up = (i + i / SIZE.0).is_multiple_of(2);
            pixel[..3].fill(if up { 104 } else { 96 });
        }
        for part in changes(&now, &noisy) {
            assert!(part.largest().abs() < 0.01, "{part:?}");
            assert!((part.pixels - 4.0).abs() < 0.01, "{part:?}");
        }
    }

    /// Flat ground 1.7 m below a camera that has walked `ahead` metres and is turned by
    /// `turned` degrees, below a sky.
    fn ground(ahead: f32, turned: f32, sky: u8) -> Frame {
        let eye = Vec3::new(0.0, 0.0, -ahead);
        let turn = Quat::from_rotation_y(turned.to_radians());
        let projection = Camera::perspective(60.0, 0.1, 1000.0).projection_matrix(2.0);
        let view_projection = projection * Mat4::from_rotation_translation(turn, eye).inverse();
        let back = view_projection.inverse();
        let (width, height) = SIZE;
        let (mut pixels, mut depth) = (Vec::new(), Vec::new());
        for i in 0..width * height {
            let across = ((i % width) as f32 + 0.5) / width as f32 * 2.0 - 1.0;
            let down = 1.0 - ((i / width) as f32 + 0.5) / height as f32 * 2.0;
            let ray = back.project_point3(Vec3::new(across, down, 0.5)) - eye;
            let below = ray.y < 0.0;
            let place = eye + ray * (-1.7 / ray.y);
            let value = [sky, 80][usize::from(below)];
            pixels.extend([value, value, value, 255]);
            depth.push([1.0, view_projection.project_point3(place).z][usize::from(below)]);
        }
        Frame {
            width,
            height,
            pixels,
            depth,
            view_projection,
        }
    }

    /// The parts of a picture with their column and row.
    fn placed(changes: &[Change]) -> impl Iterator<Item = (usize, usize, &Change)> {
        let across = parts(SIZE.0, SIZE.1).0;
        let place = move |(i, part)| (i % across, i / across, part);
        changes.iter().enumerate().map(place)
    }

    /// The sky gets brighter by 30 and the ground stays, while the camera moves.
    fn assert_compared(ahead: f32, turned: f32) {
        let changes = changes(&ground(0.0, 0.0, 20), &ground(ahead, turned, 50));
        // What comes in at the sides was not in the picture before.
        for (x, y, part) in placed(&changes).filter(|(x, ..)| (1..7).contains(x)) {
            let expected = [0.0, 30.0][usize::from(y < 2)];
            let off = (part.largest() - expected).abs();
            let right = part.seen > 0.8 && off < 0.1;
            assert!(right, "{ahead} {turned} {x} {y}: {part:?}");
        }
    }

    #[test]
    fn flat_ground_and_the_sky_are_compared_while_the_camera_walks_and_turns() {
        assert_compared(0.023, 0.0);
        assert_compared(0.023, 0.02);
        assert_compared(0.1, 0.5);
        assert_compared(0.0, 1.0);
    }

    #[test]
    fn what_was_hidden_is_not_compared_while_the_camera_moves() {
        let mut before = wall(0.0, slope);
        let nearer = before.depth[0] * 0.9;
        for row in before.depth.chunks_mut(SIZE.0) {
            row[..SIZE.0 / 2].fill(nearer);
        }
        let changes = changes(&before, &wall(0.3, slope));
        for (x, y, part) in placed(&changes).filter(|(x, ..)| *x != 3 && *x != 7) {
            assert_eq!(part.seen, [0.0, 1.0][usize::from(x > 3)], "{x} {y}");
        }
    }
}
