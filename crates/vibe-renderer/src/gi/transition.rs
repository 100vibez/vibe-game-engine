//! How the picture passes from the probes of an older scene of the rays to the probes that
//! begin anew (ADR-0140).
//!
//! When the probes begin anew, the pass copies them as they were, and for 118 frames the
//! surfaces and the volume light read both: the copy, which fades out, and the probes being
//! measured, which fade in. Where both have their probes at the same places, they are mixed once
//! for each probe, and surfaces read the mixed set alone (`probes/mixed.rs`). The rays of the
//! probes read only the latter.

use bytemuck::{Pod, Zeroable};

use super::grid::ProbeGridUniform;
use super::layers::{LAYERS, MOST_STEPS};
use super::volumes::{ProbeVolumeUniform, MAX_VOLUMES};

/// The frame, counted from the start of a transition, from which the probes being measured
/// count alone.
pub const TRANSITION_FRAMES: u32 = 118;
/// The weight of the probes being measured at the end of the first stage.
const FIRST_STAGE_WEIGHT: f32 = 0.6;
/// Frames of the first stage, and of the second.
pub(crate) const FIRST_STAGE: u32 = 29;
const SECOND_STAGE: u32 = 90;

/// How much the probes being measured count in frame `k` of a transition, the frame of its
/// start being 0.
#[must_use]
pub fn weight(k: u32) -> f32 {
    if k < FIRST_STAGE {
        return FIRST_STAGE_WEIGHT * (k + 1) as f32 / FIRST_STAGE as f32;
    }
    if k < TRANSITION_FRAMES {
        let into = (k + 1 - FIRST_STAGE) as f32 / SECOND_STAGE as f32;
        return FIRST_STAGE_WEIGHT + (1.0 - FIRST_STAGE_WEIGHT) * into;
    }
    1.0
}

/// The grids as the shaders read them (`ProbeGrids` of `probe_common.wgsl`): those of the
/// probes being measured and of the copy, and the weight of the former.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct ProbeGrids {
    pub now: ProbeGridUniform,
    pub old: ProbeGridUniform,
    pub weight: f32,
    /// Index of the copy's first state: the capacity of the buffers.
    pub old_states: u32,
    /// The factor of the exposure of the camera, without which the probes keep their light.
    pub exposure: f32,
    /// 1 while a covered place without a probe of use is dark rather than lit by the sky, and 2
    /// while every place is.
    pub dark: u32,
    /// 1 when surfaces read the shown set, 0 when they read the copy and the probes being
    /// measured apart.
    pub mixed: u32,
    /// 1 while nobody sees the picture, which then need not change evenly.
    pub at_once: u32,
    /// The most that the light and the share of a probe of the shown set change in this frame.
    pub light_step: f32,
    pub share_step: f32,
    /// What the picture is multiplied by after the probes were read, without the automatic
    /// exposure, and its contrast.
    pub picture: f32,
    pub contrast: f32,
    /// How often a probe counts as measured when what it measures has arrived.
    pub arrived: f32,
    /// In how many measurements after that the average until then gives way to a new one.
    pub passage: f32,
    /// How often a probe is measured before it rests.
    pub rounds: f32,
    /// A bit for each layer that is measured (`gi/layers.rs`).
    pub active_layers: u32,
    /// Another number after each change that came into a layer.
    pub change: u32,
    /// How seldom a probe of the grid has its turn while layers are measured.
    pub grid_every: u32,
    /// The first box of the older scene of the rays, whose light the light at rest is, or 0.
    pub older_scene: u32,
    /// Another number after each scene of the rays that is measured as a change, 0 without.
    pub scene_change: u32,
    pub _unused: [u32; 2],
    /// The lights at rest and of each layer in the list of all: the first, how many, and how many
    /// suns, which come first.
    pub lights_of: [[u32; 4]; LAYERS + 2],
    /// What is done with the layers before the frame measures.
    pub steps: [[u32; 4]; MOST_STEPS],
}

impl ProbeGrids {
    /// No probes, and no copy that is read.
    pub fn none() -> Self {
        Self {
            weight: 1.0,
            exposure: 1.0,
            picture: 1.0,
            contrast: 1.0,
            ..Zeroable::zeroed()
        }
    }

    /// No probes, and no light where they are asked for.
    pub fn dark() -> Self {
        Self {
            dark: 2,
            ..Self::none()
        }
    }
}

/// The copy that the picture passes from, while it does.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OldProbes {
    /// Frames since the start of the transition.
    pub k: u32,
    /// The grid and the volumes of the copy, as they were read before the change.
    pub grid: ProbeGridUniform,
    pub volumes: [ProbeVolumeUniform; MAX_VOLUMES],
    /// Whether each probe of the copy stands where the probe being measured with the same
    /// number stands, so that the two can be mixed.
    pub same_places: bool,
}

/// Whether the picture passes from a copy of older probes.
#[derive(Debug, Default)]
pub(crate) struct Transition {
    copy: Option<OldProbes>,
}

impl Transition {
    /// Goes on by one frame, and starts a transition when the probes began anew in it and none
    /// runs. `before` is how the probes were read in the frame before, `None` when they were
    /// not, as for the first scene of a renderer. Returns whether a copy has to be made now.
    pub fn next_frame(
        &mut self,
        began_anew: bool,
        before: Option<&(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])>,
    ) -> bool {
        if let Some(copy) = &mut self.copy {
            copy.k += 1;
            if copy.k >= TRANSITION_FRAMES {
                self.copy = None;
            }
        }
        let Some(&(grid, volumes)) = before.filter(|_| began_anew && self.copy.is_none()) else {
            return false;
        };
        self.copy = Some(OldProbes {
            k: 0,
            grid,
            volumes,
            same_places: false,
        });
        true
    }

    /// Notes how the probes being measured are laid out in this frame. A copy with another
    /// distance or number of probes, or with other volumes, is read apart from them. A grid that
    /// moved with the view keeps the places of its probes in the buffers.
    ///
    /// Until then, the light shown was mixed from both. So when they part, the transition starts
    /// anew from `before`, as it was shown. Returns whether a copy has to be made for that.
    pub fn compare_places(
        &mut self,
        now: &ProbeGridUniform,
        volumes: &[ProbeVolumeUniform; MAX_VOLUMES],
        before: Option<&(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])>,
    ) -> bool {
        let Some(copy) = &mut self.copy else {
            return false;
        };
        let grid = &copy.grid;
        let same_places = grid.spacing == now.spacing
            && grid.count == now.count
            && grid.volume_count == now.volume_count
            && copy.volumes == *volumes;
        let part = std::mem::replace(&mut copy.same_places, same_places) && !same_places;
        let Some(&(grid, volumes)) = before.filter(|_| part) else {
            return false;
        };
        (copy.k, copy.grid, copy.volumes) = (0, grid, volumes);
        true
    }

    /// Ends the transition at once, as when the scene has no surfaces any more.
    pub fn stop(&mut self) {
        self.copy = None;
    }

    /// The copy that is read now, if any.
    pub fn copy(&self) -> Option<&OldProbes> {
        self.copy.as_ref()
    }

    /// The grids of a frame whose probes being measured are `now`, with `capacity` probes
    /// in the buffers.
    pub fn grids(&self, now: &ProbeGridUniform, capacity: u32) -> ProbeGrids {
        let mut grids = ProbeGrids::none();
        grids.now = *now;
        grids.old_states = capacity;
        grids.mixed = 1;
        if let Some(copy) = &self.copy {
            grids.old = copy.grid;
            grids.weight = weight(copy.k);
            grids.mixed = u32::from(copy.same_places);
        }
        grids
    }
}

#[cfg(test)]
mod tests;
