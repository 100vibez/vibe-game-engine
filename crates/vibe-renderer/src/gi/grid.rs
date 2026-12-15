//! Where the probes are.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3};

/// Probes that are measured in one frame.
pub const PROBES_PER_FRAME: u32 = 1024;
/// Rays of a probe in one frame.
pub const RAYS_PER_PROBE: u32 = 96;
/// Number of probes that a grid has at most.
pub const MAX_PROBES: u32 = 4096;
/// How often each probe is measured before the grid rests.
const ROUNDS: u32 = 100;
/// Largest distance between probes. Scenes that would need a larger one get a grid around
/// the camera.
const MAX_SPACING: f32 = 2.5;
const MIN_SPACING: f32 = 0.5;

/// The grid as shaders read it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ProbeGridUniform {
    pub first_cell: [i32; 3],
    pub spacing: f32,
    pub count: [i32; 3],
    pub _padding: u32,
    pub first_probe: u32,
    pub update_count: u32,
    pub rays: u32,
    pub epoch: u32,
    pub rotation: [[f32; 4]; 4],
}

/// Size and place of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeGrid {
    pub first_cell: IVec3,
    pub count: IVec3,
    pub spacing: f32,
    /// Whether the grid moves with the camera, because the scene is too large.
    follows: bool,
}

impl ProbeGrid {
    /// A grid for a scene between two corners.
    #[must_use]
    pub fn for_scene(min: Vec3, max: Vec3, eye: Vec3) -> Self {
        let size = (max - min).max(Vec3::splat(0.1));
        let mut spacing = (size.element_product() / MAX_PROBES as f32).cbrt();
        // One more probe than cells, and one on each side outside of the scene.
        let count_for = |spacing: f32| {
            // More cells than this are too many in any case, and would not fit into the number.
            let cells = (size / spacing).ceil().min(Vec3::splat(MAX_PROBES as f32));
            cells.as_ivec3() + IVec3::splat(3)
        };
        let fits = |count: IVec3| count.as_i64vec3().element_product() <= i64::from(MAX_PROBES);
        spacing = spacing.clamp(MIN_SPACING, MAX_SPACING);
        while spacing < MAX_SPACING && !fits(count_for(spacing)) {
            spacing = (spacing * 1.05).min(MAX_SPACING);
        }
        let count = count_for(spacing);
        if fits(count) {
            // The same space on both sides.
            let rest = (count - 1).as_vec3() * spacing - size;
            let first_cell = ((min - rest * 0.5) / spacing).round().as_ivec3();
            return Self {
                first_cell,
                count,
                spacing,
                follows: false,
            };
        }
        let mut grid = Self {
            first_cell: IVec3::ZERO,
            count: IVec3::new(22, 8, 22),
            spacing,
            follows: true,
        };
        grid.follow(eye);
        grid
    }

    /// Moves the grid to the camera. Returns whether it changed.
    pub fn follow(&mut self, eye: Vec3) -> bool {
        if !self.follows {
            return false;
        }
        let first = (eye / self.spacing).round().as_ivec3() - self.count / 2;
        let changed = first != self.first_cell;
        self.first_cell = first;
        changed
    }

    #[must_use]
    pub fn probes(&self) -> u32 {
        self.count.element_product() as u32
    }
}

/// Which probes are measured, and when they can rest.
#[derive(Debug, Clone, Default)]
pub struct Schedule {
    next: u32,
    frame: u32,
    epoch: u32,
    /// Frames until everything is measured well enough.
    left: u32,
}

impl Schedule {
    /// Measures everything again, because the light or the scene changed.
    pub fn restart(&mut self, probes: u32) {
        self.epoch = self.epoch.wrapping_add(1);
        self.left = ROUNDS * probes.div_ceil(PROBES_PER_FRAME);
    }

    /// Measures nothing more: there are no probes, because the scene has no surfaces.
    pub fn stop(&mut self) {
        self.left = 0;
    }

    /// Whether nothing has to be measured.
    #[must_use]
    pub fn rests(&self) -> bool {
        self.left == 0
    }

    /// The uniform of a frame, and how many probes it measures.
    pub fn next_frame(&mut self, grid: &ProbeGrid) -> ProbeGridUniform {
        let probes = grid.probes();
        let update_count = if self.rests() {
            0
        } else {
            PROBES_PER_FRAME.min(probes)
        };
        let uniform = ProbeGridUniform {
            first_cell: grid.first_cell.to_array(),
            spacing: grid.spacing,
            count: grid.count.to_array(),
            _padding: 0,
            first_probe: self.next,
            update_count,
            rays: RAYS_PER_PROBE,
            epoch: self.epoch,
            rotation: self.rotation().to_cols_array_2d(),
        };
        if update_count > 0 {
            self.left -= 1;
            self.frame = self.frame.wrapping_add(1);
            self.next = (self.next + update_count) % probes;
        }
        uniform
    }

    /// Another turn for each frame, spread evenly. The last column is a number for the
    /// random choices of the shader.
    fn rotation(&self) -> Mat4 {
        let part = |step: f32| (self.frame as f32 * step).fract() * std::f32::consts::TAU;
        // Irrational steps that fill the space evenly (Roberts 2018).
        let mut rotation = Mat4::from_rotation_x(part(0.819_172_5))
            * Mat4::from_rotation_y(part(0.671_043_6))
            * Mat4::from_rotation_z(part(0.549_700_5));
        rotation.w_axis.x = self.frame as f32;
        rotation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers(grid: &ProbeGrid, point: Vec3) -> bool {
        let place = point / grid.spacing - grid.first_cell.as_vec3();
        place.cmpge(Vec3::ZERO).all() && place.cmple((grid.count - 1).as_vec3()).all()
    }

    #[test]
    fn a_grid_covers_its_scene() {
        for size in [
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(36.0, 16.0, 22.0),
            Vec3::new(30.0, 0.1, 30.0),
        ] {
            let min = Vec3::new(-3.0, 1.0, 7.0);
            let grid = ProbeGrid::for_scene(min, min + size, Vec3::ZERO);
            assert!(grid.probes() <= MAX_PROBES, "{grid:?}");
            assert!(covers(&grid, min) && covers(&grid, min + size), "{grid:?}");
        }
    }

    #[test]
    fn the_grid_of_a_large_scene_follows_the_camera() {
        let eye = Vec3::new(300.0, 2.0, 0.0);
        let far = Vec3::splat(1000.0);
        let mut grid = ProbeGrid::for_scene(-far, far, eye);
        assert!(grid.probes() <= MAX_PROBES);
        assert!(covers(&grid, eye) && !covers(&grid, Vec3::ZERO));
        assert!(!grid.follow(eye + Vec3::X * 0.1));
        assert!(grid.follow(Vec3::ZERO));
        assert!(covers(&grid, Vec3::ZERO) && !covers(&grid, eye));
    }

    #[test]
    fn every_probe_is_measured_and_then_the_grid_rests() {
        let grid = ProbeGrid::for_scene(Vec3::ZERO, Vec3::new(36.0, 16.0, 22.0), Vec3::ZERO);
        let mut schedule = Schedule::default();
        assert!(schedule.rests());
        schedule.restart(grid.probes());
        let mut measured = vec![0; grid.probes() as usize];
        while !schedule.rests() {
            let frame = schedule.next_frame(&grid);
            for slot in 0..frame.update_count {
                measured[((frame.first_probe + slot) % grid.probes()) as usize] += 1;
            }
        }
        assert!(measured.iter().all(|count| *count >= ROUNDS - 1));
        assert_eq!(schedule.next_frame(&grid).update_count, 0);
    }

    #[test]
    fn the_uniform_has_the_layout_of_the_shader() {
        assert_eq!(std::mem::size_of::<ProbeGridUniform>(), 112);
        assert_eq!(std::mem::offset_of!(ProbeGridUniform, rotation), 48);
    }

    #[test]
    fn a_huge_scene_has_a_grid_that_follows_the_camera() {
        for size in [
            Vec3::new(10_000.0, 330.0, 10_000.0),
            Vec3::splat(3_300.0),
            Vec3::splat(1e9),
        ] {
            let grid = ProbeGrid::for_scene(-size * 0.5, size * 0.5, Vec3::ZERO);
            assert!(grid.follows, "{size}: {grid:?}");
            assert!(grid.count.element_product() <= MAX_PROBES as i32);
        }
    }
}
