//! Where the probes are.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec3};

use super::follow::{first_cell, ViewLine};
use super::reach::ProbeReach;
use super::rounds::Rounds;
use super::volumes::VolumeLayout;

/// Probes that are measured in one frame.
pub const PROBES_PER_FRAME: u32 = 1024;
/// Rays of a probe in one frame.
pub const RAYS_PER_PROBE: u32 = 96;
/// Number of probes that a grid has at most.
pub const MAX_PROBES: u32 = 4096;
/// The probes of a grid that follows the view.
const FOLLOWING: IVec3 = IVec3::new(22, 8, 22);
pub(crate) const FOLLOWING_PROBES: u32 = (FOLLOWING.x * FOLLOWING.y * FOLLOWING.z) as u32;
/// Numbers that the scenes of the rays get in turn, as many as a probe has bits for
/// (`SCENE_MASK`, `probe_common.wgsl`). None is 0: a probe that was never measured has 0.
const SCENES: u32 = 0x7fff;
/// How often a probe counts as measured after the light changed, as in `probe_common.wgsl`.
const SAMPLES_AFTER_CHANGE: f32 = 4.0;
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
    /// The number of the scene of the rays. Probes that were measured in another one begin
    /// anew.
    pub scene: u32,
    pub first_probe: u32,
    pub update_count: u32,
    pub rays: u32,
    /// Another number whenever the light or the scene changes.
    pub light: u32,
    /// Probes measured since the scene of the rays changed, before this frame, if all are due.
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
        let count = FOLLOWING;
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

    /// Where the air may read the probes of the grid, seen along `view`.
    #[must_use]
    pub fn reach(&self, view: ViewLine) -> ProbeReach {
        self.follows.map_or(ProbeReach::EVERYWHERE, |scene| {
            ProbeReach::following(scene, (self.count, self.spacing), view)
        })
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
    /// How often the light changed, and how often the scene did.
    light: u32,
    scene: u32,
    /// How often each probe is measured before it rests.
    rounds: Rounds,
    /// Probes measured since the scene changed, and the first of them.
    measured: u32,
    scene_first: u32,
    /// Frames until everything is measured well enough.
    left: u32,
    /// Whether what is measured is the light that the probes have already ([`Self::renew`]).
    renews: bool,
    /// The probes of the scene, when its beginning anew did not start from the first probe:
    /// once each of them was measured, it begins anew once more, from the first (ADR-0140).
    again: Option<u32>,
}

impl Schedule {
    /// Measures everything again, because the light changed. The probes go on from what they
    /// measured, but follow the new light quickly.
    pub fn restart(&mut self, probes: u32) {
        self.light = self.light.wrapping_add(1);
        self.renews = false;
        self.resume(probes);
    }

    /// Measures the light at rest once more where layers of changed light went into it
    /// (ADR-0213). What the probes know is right but for noise, and gives way evenly to the new
    /// measurements. When light was `lost`, some probes know only noise and need all rounds.
    pub(crate) fn renew(&mut self, probes: u32, lost: bool) {
        self.renews = true;
        let known = if lost { 0 } else { self.rounds.to_arrive() };
        self.left = (self.rounds.0 - known) * probes.div_ceil(PROBES_PER_FRAME);
    }

    /// Whether the light at rest is measured once more.
    pub(crate) fn renews(&self) -> bool {
        self.renews && !self.rests()
    }

    /// Measures everything anew, because the scene of the rays changed. Each probe forgets
    /// its place, its light and its depths when it is measured next, so that the probes of a
    /// scene end the same, whichever scenes they saw before: those of content that was still
    /// arriving, in whatever order and at whatever time it arrived (issue #892).
    ///
    /// When the volumes changed, measuring begins with them, nearest the camera first
    /// (ADR-0119). Otherwise it goes on from the next probe in turn, so that scenes that
    /// arrive in every frame cannot keep the later probes from being measured. Once each
    /// probe was measured, and no other scene arrived meanwhile, it begins anew once more
    /// from the first probe, so that the probes end as a fresh start of the scene would
    /// (ADR-0140).
    pub fn begin_anew(&mut self, probes: u32, volumes_changed: bool) {
        if volumes_changed {
            self.next = 0;
        }
        // Fewer probes than before: the next one in turn has to exist.
        self.next %= probes.max(1);
        self.restart(probes);
        self.scene = (self.scene + 1) % SCENES;
        self.measured = 0;
        self.scene_first = self.next;
        self.again = (self.next != 0).then_some(probes);
    }

    /// Follows a scene that arrived soon after another as a change of the light: the probes
    /// keep their history, and do not begin anew from the first probe meanwhile (ADR-0140,
    /// amendment of 2026-12-20).
    pub(crate) fn follow(&mut self, probes: u32) {
        self.again = None;
        self.restart(probes);
    }

    /// Begins anew from the first probe, when the beginning of the scene did not and each
    /// probe has been measured since.
    fn begin_from_the_first(&mut self, probes: u32) {
        let Some(count) = self.again else {
            return;
        };
        if count != probes || self.measured < probes {
            return;
        }
        self.next = 0;
        self.begin_anew(probes, false);
    }

    /// Measures again after the grid moved. The probes of the cells that came into the grid
    /// begin anew, because their places in the buffers belonged to other cells; the others
    /// keep what they measured, since their light did not change.
    ///
    /// The same goes for probes at surfaces that are new, or gone. A beginning anew that is not
    /// done yet goes on with `probes`.
    pub fn resume(&mut self, probes: u32) {
        self.again = self.again.map(|_| probes);
        self.left = self.rounds.0 * probes.div_ceil(PROBES_PER_FRAME);
    }

    /// Says how often the probes of a scene are measured before they rest. Only together with
    /// [`Self::restart`], [`Self::follow`] or [`Self::begin_anew`] in the same frame: a probe
    /// has to pass [`Self::arrived`] exactly once (`averaged`, `probe_update.wgsl`). One that
    /// passed it by would add its light to an average that is never taken away, and be up to
    /// twice as bright.
    pub(crate) fn set_rounds(&mut self, rounds: Rounds) {
        self.rounds = rounds;
    }

    /// Whether the probes are measured as often as this.
    pub(crate) fn has_rounds(&self, rounds: Rounds) -> bool {
        self.rounds == rounds
    }

    /// Measures nothing more: there are no probes, because the scene has no surfaces, or
    /// they were forgotten. What comes next begins with the first probe.
    pub fn stop(&mut self) {
        self.left = 0;
        self.next = 0;
    }

    /// Whether nothing has to be measured.
    #[must_use]
    pub fn rests(&self) -> bool {
        self.left == 0
    }

    /// How often a probe counts as measured when what it measures has arrived.
    pub(crate) fn arrived(&self) -> f32 {
        SAMPLES_AFTER_CHANGE + self.rounds.to_arrive() as f32
    }

    /// In how many measurements after that the average until then gives way to a new one.
    pub(crate) fn passage(&self) -> f32 {
        self.rounds.of_passage() as f32
    }

    /// After how many rounds a layer of changed light has arrived.
    pub(crate) fn to_arrive(&self) -> f32 {
        self.rounds.to_arrive() as f32
    }

    /// How often a probe is measured before it rests.
    pub(crate) fn before_rest(&self) -> f32 {
        self.rounds.0 as f32
    }

    /// Whether the light of `probes` can still be far from that at rest.
    pub(crate) fn arrives(&self, probes: u32) -> bool {
        let after = (self.rounds.0 - self.rounds.to_arrive()) * probes.div_ceil(PROBES_PER_FRAME);
        !self.renews && self.left > after
    }

    /// How often each of `probes` was measured since the scene changed, or `u32::MAX` when
    /// nothing has to be measured.
    #[must_use]
    pub fn rounds(&self, probes: u32) -> u32 {
        if self.rests() || probes == 0 {
            return u32::MAX;
        }
        if self.again.is_some() {
            // The probes begin anew once more after this round.
            return 0;
        }
        self.measured / probes
    }

    /// The uniform of a frame, and how many probes it measures: those of the volumes and
    /// those of the grid, in turn.
    pub fn next_frame(&mut self, grid: &ProbeGrid, volumes: &VolumeLayout) -> ProbeGridUniform {
        self.next_frame_with(grid, volumes, 0)
    }

    /// [`Self::next_frame`] with so many probes at surfaces, which come after the volumes.
    pub(crate) fn next_frame_with(
        &mut self,
        grid: &ProbeGrid,
        volumes: &VolumeLayout,
        surfaces: u32,
    ) -> ProbeGridUniform {
        let probes = grid.probes() + volumes.probes() + surfaces;
        self.begin_from_the_first(probes);
        let update_count = if self.rests() {
            0
        } else {
            PROBES_PER_FRAME.min(probes)
        };
        let uniform = ProbeGridUniform {
            first_cell: grid.first_cell.to_array(),
            spacing: grid.spacing,
            count: grid.count.to_array(),
            scene: self.scene + 1,
            first_probe: self.next,
            update_count,
            rays: RAYS_PER_PROBE,
            light: self.light,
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
mod tests;
