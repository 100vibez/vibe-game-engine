//! Where the probes are.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec3};

use super::follow::{first_cell, ViewLine};
use super::volumes::VolumeLayout;

/// Probes that are measured in one frame.
pub const PROBES_PER_FRAME: u32 = 1024;
/// Rays of a probe in one frame.
pub const RAYS_PER_PROBE: u32 = 96;
/// Number of probes that a grid has at most.
pub const MAX_PROBES: u32 = 4096;
/// The bits of the epoch that a probe keeps in its state, as in `probe_common.wgsl`.
const EPOCH_MASK: u32 = 0x0fff_ffff;
/// How often each probe is measured before the grid rests.
const ROUNDS: u32 = 100;
/// Largest distance between probes. Scenes that would need a larger one get a grid that
/// follows the view.
const MAX_SPACING: f32 = 2.5;
const MIN_SPACING: f32 = 0.5;

/// The grid as shaders read it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ProbeGridUniform {
    pub first_cell: [i32; 3],
    pub spacing: f32,
    pub count: [i32; 3],
    /// The epoch in which the scene of the rays changed last. Probes that were measured
    /// before it begin anew.
    pub scene_epoch: u32,
    pub first_probe: u32,
    pub update_count: u32,
    pub rays: u32,
    pub epoch: u32,
    /// Probes measured since the scene of the rays changed, before this frame.
    pub measured: u32,
    /// The first probe measured after the scene of the rays changed.
    pub scene_first: u32,
    /// Probes of the volumes, which come before those of the grid in the order of measuring.
    pub volume_probes: u32,
    /// Volumes that are read, in the buffer `ProbeResources::volumes`.
    pub volume_count: u32,
}

/// Size and place of a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeGrid {
    pub first_cell: IVec3,
    pub count: IVec3,
    pub spacing: f32,
    /// The corners of the scene, when the grid follows the view because the scene is too
    /// large.
    follows: Option<(Vec3, Vec3)>,
}

impl ProbeGrid {
    /// A grid for a scene between two corners, seen along `view`.
    #[must_use]
    pub fn for_scene(min: Vec3, max: Vec3, view: ViewLine) -> Self {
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
                follows: None,
            };
        }
        let count = IVec3::new(22, 8, 22);
        Self {
            first_cell: first_cell((min, max), (count, spacing), view, None),
            count,
            spacing,
            follows: Some((min, max)),
        }
    }

    /// Moves the grid with the view, when it follows the view (ADR-0100). Returns whether it
    /// moved.
    pub fn follow(&mut self, view: ViewLine) -> bool {
        let Some(scene) = self.follows else {
            return false;
        };
        let grid = (self.count, self.spacing);
        let first = first_cell(scene, grid, view, Some(self.first_cell));
        let changed = first != self.first_cell;
        self.first_cell = first;
        changed
    }

    /// Whether the grid follows the view, because the scene is too large for one grid.
    #[must_use]
    pub fn follows(&self) -> bool {
        self.follows.is_some()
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
    epoch: u32,
    /// The epoch in which the scene changed last.
    scene_epoch: u32,
    /// Probes measured since then, and the first of them.
    measured: u32,
    scene_first: u32,
    /// Frames until everything is measured well enough.
    left: u32,
}

impl Schedule {
    /// Measures everything again, because the light changed. The probes go on from what they
    /// measured, but follow the new light quickly.
    pub fn restart(&mut self, probes: u32) {
        self.epoch = self.epoch.wrapping_add(1);
        self.resume(probes);
    }

    /// Measures everything anew, because the scene of the rays changed. Each probe forgets
    /// its place, its light and its depths when it is measured next, so that the probes of a
    /// scene end the same, whichever scenes they saw before: those of content that was still
    /// arriving, in whatever order and at whatever time it arrived (issue #892).
    ///
    /// With volumes, measuring begins with them, nearest the camera first (ADR-0119).
    pub fn begin_anew(&mut self, probes: u32, volumes: bool) {
        if volumes {
            self.next = 0;
        }
        self.restart(probes);
        self.scene_epoch = self.epoch;
        self.measured = 0;
        self.scene_first = self.next;
    }

    /// Measures again after the grid moved. The probes of the cells that came into the grid
    /// begin anew, because their places in the buffers belonged to other cells; the others
    /// keep what they measured, since their light did not change.
    pub fn resume(&mut self, probes: u32) {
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

    /// The uniform of a frame, and how many probes it measures: those of the volumes and
    /// those of the grid, in turn.
    pub fn next_frame(&mut self, grid: &ProbeGrid, volumes: &VolumeLayout) -> ProbeGridUniform {
        let probes = grid.probes() + volumes.probes();
        let update_count = if self.rests() {
            0
        } else {
            PROBES_PER_FRAME.min(probes)
        };
        let uniform = ProbeGridUniform {
            first_cell: grid.first_cell.to_array(),
            spacing: grid.spacing,
            count: grid.count.to_array(),
            scene_epoch: self.scene_epoch & EPOCH_MASK,
            first_probe: self.next,
            update_count,
            rays: RAYS_PER_PROBE,
            epoch: self.epoch,
            measured: self.measured,
            scene_first: self.scene_first,
            volume_probes: volumes.probes(),
            volume_count: volumes.volumes().len() as u32,
        };
        if update_count > 0 {
            self.left -= 1;
            self.next = (self.next + update_count) % probes;
            self.measured = self.measured.wrapping_add(update_count);
        }
        uniform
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
            let grid = ProbeGrid::for_scene(min, min + size, ViewLine::at(Vec3::ZERO));
            assert!(grid.probes() <= MAX_PROBES, "{grid:?}");
            assert!(covers(&grid, min) && covers(&grid, min + size), "{grid:?}");
        }
    }

    #[test]
    fn the_grid_of_a_large_scene_follows_the_camera() {
        let eye = Vec3::new(300.0, 2.0, 0.0);
        let far = Vec3::splat(1000.0);
        let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(eye));
        assert!(grid.probes() <= MAX_PROBES);
        assert!(covers(&grid, eye) && !covers(&grid, Vec3::ZERO));
        assert!(!grid.follow(ViewLine::at(eye + Vec3::X * 0.1)));
        assert!(grid.follow(ViewLine::at(Vec3::ZERO)));
        assert!(covers(&grid, Vec3::ZERO) && !covers(&grid, eye));
    }

    #[test]
    fn every_probe_is_measured_and_then_the_grid_rests() {
        let grid = ProbeGrid::for_scene(
            Vec3::ZERO,
            Vec3::new(36.0, 16.0, 22.0),
            ViewLine::at(Vec3::ZERO),
        );
        let mut schedule = Schedule::default();
        assert!(schedule.rests());
        schedule.restart(grid.probes());
        let mut measured = vec![0; grid.probes() as usize];
        while !schedule.rests() {
            let frame = schedule.next_frame(&grid, &VolumeLayout::default());
            for slot in 0..frame.update_count {
                measured[((frame.first_probe + slot) % grid.probes()) as usize] += 1;
            }
        }
        assert!(measured.iter().all(|count| *count >= ROUNDS - 1));
        assert_eq!(
            schedule
                .next_frame(&grid, &VolumeLayout::default())
                .update_count,
            0
        );
    }

    // REQ-RND-066, criterion 4
    #[test]
    fn after_a_move_only_the_new_cells_begin_anew() {
        let far = Vec3::splat(1000.0);
        let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(Vec3::ZERO));
        let mut schedule = Schedule::default();
        schedule.restart(grid.probes());
        let before = schedule.next_frame(&grid, &VolumeLayout::default()).epoch;
        while !schedule.rests() {
            schedule.next_frame(&grid, &VolumeLayout::default());
        }
        assert!(grid.follow(ViewLine::at(Vec3::X * 10.0)));
        schedule.resume(grid.probes());
        assert!(!schedule.rests());
        // The probes keep what they measured: the epoch is the same.
        assert_eq!(
            schedule.next_frame(&grid, &VolumeLayout::default()).epoch,
            before
        );
    }

    // REQ-RND-071: the measurements of each probe are counted from the change of the scene,
    // whatever the light does, so that its rays keep turning while the light changes in
    // every frame.
    #[test]
    fn measurements_are_counted_from_the_change_of_the_scene() {
        let grid = ProbeGrid::for_scene(
            Vec3::ZERO,
            Vec3::new(36.0, 16.0, 22.0),
            ViewLine::at(Vec3::ZERO),
        );
        let mut schedule = Schedule::default();
        schedule.begin_anew(grid.probes(), false);
        for _ in 0..3 {
            schedule.next_frame(&grid, &VolumeLayout::default());
        }
        schedule.restart(grid.probes());
        let after_light = schedule.next_frame(&grid, &VolumeLayout::default());
        assert_eq!(after_light.measured, 3 * PROBES_PER_FRAME);
        assert_eq!(after_light.scene_first, 0);
        assert_ne!(after_light.epoch, after_light.scene_epoch);

        schedule.begin_anew(grid.probes(), false);
        let after_scene = schedule.next_frame(&grid, &VolumeLayout::default());
        assert_eq!(after_scene.measured, 0);
        assert_eq!(after_scene.scene_first, after_scene.first_probe);
        assert_eq!(after_scene.epoch, after_scene.scene_epoch);
    }

    #[test]
    fn the_uniform_has_the_layout_of_the_shader() {
        assert_eq!(std::mem::size_of::<ProbeGridUniform>(), 64);
        assert_eq!(std::mem::offset_of!(ProbeGridUniform, scene_epoch), 28);
        assert_eq!(std::mem::offset_of!(ProbeGridUniform, epoch), 44);
        assert_eq!(std::mem::offset_of!(ProbeGridUniform, measured), 48);
    }

    #[test]
    fn a_huge_scene_has_a_grid_that_follows_the_camera() {
        for size in [
            Vec3::new(10_000.0, 330.0, 10_000.0),
            Vec3::splat(3_300.0),
            Vec3::splat(1e9),
        ] {
            let grid = ProbeGrid::for_scene(-size * 0.5, size * 0.5, ViewLine::at(Vec3::ZERO));
            assert!(grid.follows(), "{size}: {grid:?}");
            assert!(grid.count.element_product() <= MAX_PROBES as i32);
        }
    }
}
