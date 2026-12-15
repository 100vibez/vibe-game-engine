//! Sorts lamps into blocks of the view, so that a pixel only looks at the lamps near it.
//!
//! The view is cut into columns, rows and slices. Slices get thicker with the distance. The
//! idea is that of *Clustered Deferred and Forward Shading* (Olsson, Billeter, Assarsson
//! 2012), and the thickness of the slices that of Sousa and Geffroy (2016). The lists
//! are made on the CPU, where a thousand lamps take less than a millisecond.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::light_uniform::LampUniform;

/// Blocks in each direction. Must match `surface/shared.wgsl`.
const COLUMNS: u32 = 16;
const ROWS: u32 = 9;
const SLICES: u32 = 24;
/// The first slice reaches from the camera to this distance.
const FIRST_SLICE: f32 = 0.5;
/// Part by which blocks overlap, because the shader rounds in another way.
const OVERLAP: f32 = 1e-3;

/// Where the slices are.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ClusterUniform {
    /// Distance at which the second slice begins.
    first: f32,
    /// Slices for each time that the distance grows by a factor of e.
    slices_per_log: f32,
    /// Distance behind which there is no lamp.
    far: f32,
    /// Distance from the camera that the others are counted from: 0 in perspective, and where
    /// the first lamp begins for an orthographic camera.
    start: f32,
}

/// The lamps of each block.
pub struct LightClusters {
    /// For the shader.
    pub uniform: ClusterUniform,
    /// For each block the place of its first entry in this list and their number, and then
    /// the entries: numbers of lamps.
    pub lists: Vec<u32>,
}

impl LightClusters {
    /// Sorts lamps into the blocks of a camera, whose picture begins at the distance `near`.
    #[must_use]
    pub fn new(lamps: &[LampUniform], view: &Mat4, projection: &Mat4, near: f32) -> Self {
        let mut balls: Vec<(Vec3, f32)> = lamps
            .iter()
            .map(|lamp| {
                let (middle, radius) = lamp.bounds();
                (view.transform_point3(middle), radius)
            })
            .collect();
        // An orthographic projection gives the same columns and rows at every distance.
        let start = start_of_slices(projection, &balls);
        for (middle, _) in &mut balls {
            middle.z += start;
        }
        // The camera looks along -Z.
        let farthest = balls
            .iter()
            .map(|(middle, radius)| radius - middle.z)
            .fold(0.0, f32::max);
        let far = farthest.max(FIRST_SLICE * 2.0) * (1.0 + OVERLAP);
        let uniform = ClusterUniform {
            first: FIRST_SLICE,
            slices_per_log: (SLICES - 1) as f32 / (far / FIRST_SLICE).ln(),
            far,
            start,
        };

        let mut entries = Vec::new();
        for (lamp, (middle, radius)) in (0_u32..).zip(&balls) {
            for slice in 0..SLICES {
                let depths = uniform.depths(slice, near - start);
                for_each_tile(projection, *middle, *radius, depths, |tile| {
                    entries.push((slice * COLUMNS * ROWS + tile, lamp));
                });
            }
        }
        Self {
            uniform,
            lists: to_lists(&entries),
        }
    }
}

/// The distance from the camera that the slices are counted from: the camera itself in
/// perspective. An orthographic camera sees as much at every distance, so its slices are
/// counted from where the first lamp begins. Lamps seen from far back are then sorted as those
/// seen from near them (REQ-RND-058).
fn start_of_slices(projection: &Mat4, balls: &[(Vec3, f32)]) -> f32 {
    if projection.w_axis.w == 0.0 {
        return 0.0;
    }
    let nearest = balls
        .iter()
        .map(|(middle, radius)| -middle.z - radius)
        .fold(f32::INFINITY, f32::min);
    if nearest.is_finite() {
        nearest
    } else {
        0.0
    }
}

impl ClusterUniform {
    /// Distances from the camera between which a slice is.
    fn depths(&self, slice: u32, near: f32) -> (f32, f32) {
        let start = |slice: u32| match slice {
            0 => near,
            _ => self.first * ((slice - 1) as f32 / self.slices_per_log).exp(),
        };
        let end = start(slice + 1).max(near);
        (start(slice) * (1.0 - OVERLAP), end * (1.0 + OVERLAP))
    }
}

/// Calls a function with each tile of the picture that a ball can touch between two distances.
fn for_each_tile(
    projection: &Mat4,
    middle: Vec3,
    radius: f32,
    (start, end): (f32, f32),
    mut tile: impl FnMut(u32),
) {
    let depth = -middle.z;
    let (start, end) = (start.max(depth - radius), end.min(depth + radius));
    if start > end {
        return;
    }
    // The ball is cut by the slice. What is left of it has this radius at its widest place.
    let away = (start - depth).max(depth - end).max(0.0);
    let wide = (radius * radius - away * away).max(0.0).sqrt();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for z in [-start, -end] {
        for side in [-wide, wide] {
            let corner = Vec3::new(middle.x + side, middle.y + side, z);
            let place = projection.project_point3(corner);
            for (axis, value) in [place.x, place.y].into_iter().enumerate() {
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
    }
    let range = |axis: usize, count: u32| {
        let at = |value: f32| ((value * 0.5 + 0.5) * count as f32).floor();
        if high[axis] < -1.0 - OVERLAP || low[axis] > 1.0 + OVERLAP {
            return 0..0;
        }
        let last = (count - 1) as f32;
        let first = at(low[axis] - OVERLAP).clamp(0.0, last) as u32;
        first..at(high[axis] + OVERLAP).clamp(0.0, last) as u32 + 1
    };
    let columns = range(0, COLUMNS);
    for row in range(1, ROWS) {
        for column in columns.clone() {
            tile(row * COLUMNS + column);
        }
    }
}

/// Orders pairs of a block and a lamp into one list for each block.
fn to_lists(entries: &[(u32, u32)]) -> Vec<u32> {
    let blocks = (COLUMNS * ROWS * SLICES) as usize;
    let mut lists = vec![0; 2 * blocks + entries.len()];
    for (block, _) in entries {
        lists[2 * *block as usize + 1] += 1;
    }
    let mut next = 2 * blocks as u32;
    for block in 0..blocks {
        lists[2 * block] = next;
        next += std::mem::take(&mut lists[2 * block + 1]);
    }
    for (block, lamp) in entries {
        let block = 2 * *block as usize;
        let place = lists[block] + lists[block + 1];
        lists[place as usize] = *lamp;
        lists[block + 1] += 1;
    }
    lists
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{PointLight, SpotLight};
    use glam::camera::rh::proj::directx;
    use glam::camera::rh::view::look_at_mat4;

    /// The lamps that the shader finds at a place in the world.
    fn lamps_at(clusters: &LightClusters, view: &Mat4, projection: &Mat4, place: Vec3) -> Vec<u32> {
        let in_view = view.transform_point3(place);
        let uniform = &clusters.uniform;
        let depth = -in_view.z - uniform.start;
        if depth > uniform.far {
            return Vec::new();
        }
        let screen = projection.project_point3(in_view) * 0.5 + 0.5;
        let tile = |value: f32, count: u32| (value.clamp(0.0, 0.9999) * count as f32) as u32;
        let slice = match depth / uniform.first {
            part if part > 1.0 => 1 + (part.ln() * uniform.slices_per_log) as u32,
            _ => 0,
        };
        let tile = tile(screen.y, ROWS) * COLUMNS + tile(screen.x, COLUMNS);
        let block = 2 * (slice.min(SLICES - 1) * COLUMNS * ROWS + tile) as usize;
        let (first, count) = (clusters.lists[block], clusters.lists[block + 1]);
        clusters.lists[first as usize..(first + count) as usize].to_vec()
    }

    /// Numbers that look random, between 0 and 1.
    fn scatter(i: u32, k: u32) -> f32 {
        ((i * 7919 + k * 104_729) as f32 * 0.618_034).fract()
    }

    fn lamps() -> Vec<LampUniform> {
        (0..300)
            .map(|i| {
                let place = Vec3::new(scatter(i, 1), scatter(i, 2), scatter(i, 3)) * 60.0 - 30.0;
                let range = 0.5 + 10.0 * scatter(i, 4);
                if i % 2 == 0 {
                    return LampUniform::from_point(&PointLight::new(Vec3::ONE, range), place);
                }
                let to = Vec3::new(scatter(i, 5), scatter(i, 6), scatter(i, 7)) - 0.5;
                let angle = 0.1 + scatter(i, 8) * 1.3;
                let spot = SpotLight::new(to, Vec3::ONE, range, angle).with_outer_angle(angle);
                LampUniform::from_spot(&spot, place)
            })
            .collect()
    }

    /// Whether the light of a lamp arrives at a place.
    fn reaches(lamp: &LampUniform, place: Vec3) -> bool {
        let away = place - Vec3::from_slice(&lamp.position[..3]);
        let angle = away
            .normalize_or_zero()
            .dot(Vec3::from_slice(&lamp.direction[..3]));
        away.length() < lamp.position[3] && angle > lamp.cone[1]
    }

    // REQ-RND-024
    #[test]
    fn every_place_finds_the_lamps_that_reach_it() {
        let lamps = lamps();
        let view = look_at_mat4(Vec3::new(10.0, 5.0, 25.0), Vec3::ZERO, Vec3::Y);
        let perspective = directx::perspective(1.2, 1.6, 0.1, 500.0);
        let orthographic = directx::orthographic(-20.0, 20.0, -12.0, 12.0, 0.1, 500.0);
        for projection in [perspective, orthographic] {
            let clusters = LightClusters::new(&lamps, &view, &projection, 0.1);
            let back = (projection * view).inverse();
            let (mut found, mut asked) = (0, 0);
            for i in 0..4000 {
                let screen = Vec3::new(scatter(i, 1) * 2.0 - 1.0, scatter(i, 2) * 2.0 - 1.0, 0.5);
                let (eye, far) = (
                    back.project_point3(screen.with_z(0.0)),
                    back.project_point3(screen.with_z(1.0)),
                );
                let place = eye + (far - eye).normalize() * (60.0 * scatter(i, 3).powi(2));
                let near = lamps_at(&clusters, &view, &projection, place);
                for (index, lamp) in (0_u32..).zip(&lamps) {
                    if reaches(lamp, place) {
                        assert!(near.contains(&index), "lamp {index} is missing at {place}");
                        found += 1;
                    }
                }
                asked += near.len();
            }
            assert!(found > 1000, "the test finds only {found} lamps");
            assert!(asked < 12 * found, "{asked} lamps are asked for {found}");
        }
    }

    // REQ-RND-058, criterion 9
    #[test]
    fn req_rnd_058_an_orthographic_camera_far_back_sorts_lamps_as_one_near() {
        let lamps = lamps();
        let projection = directx::orthographic(-40.0, 40.0, -24.0, 24.0, 0.1, 2000.0);
        let asked = |back: f32| {
            let eye = Vec3::new(0.3, 0.4, 1.0).normalize() * back;
            let view = look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
            let clusters = LightClusters::new(&lamps, &view, &projection, 0.1);
            let place = |i| Vec3::new(scatter(i, 1), scatter(i, 2), scatter(i, 3)) * 60.0 - 30.0;
            let places = (0..4000).map(place);
            places
                .map(|place| lamps_at(&clusters, &view, &projection, place).len())
                .sum::<usize>()
        };
        let (near, far) = (asked(60.0), asked(1000.0));
        let close = far.abs_diff(near) * 100 <= near;
        assert!(
            close,
            "{far} lamps are asked from far back, {near} from near"
        );
    }

    #[test]
    fn a_lamp_without_a_limit_reaches_everything() {
        let lamp = PointLight::new(Vec3::ONE, f32::INFINITY);
        let lamps = [LampUniform::from_point(&lamp, Vec3::ZERO)];
        let view = look_at_mat4(Vec3::Z * 5.0, Vec3::ZERO, Vec3::Y);
        let projection = directx::perspective(1.2, 1.6, 0.1, 500.0);
        let clusters = LightClusters::new(&lamps, &view, &projection, 0.1);
        for place in [Vec3::ZERO, Vec3::new(1.0, 1.0, -50.0), Vec3::Z * 4.5] {
            assert_eq!(
                lamps_at(&clusters, &view, &projection, place),
                [0],
                "{place}"
            );
        }
    }

    #[test]
    fn a_scene_without_lamps_has_empty_lists() {
        let clusters = LightClusters::new(&[], &Mat4::IDENTITY, &Mat4::IDENTITY, 0.1);
        let counts = clusters.lists.iter().skip(1).step_by(2);
        assert_eq!(counts.sum::<u32>(), 0);
    }
}
