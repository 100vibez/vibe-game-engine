//! Volumes of probes: boxes, placed by the user around a room or an area, in which probes lie
//! closer together than in the grid of the scene (ADR-0119).
//!
//! A volume counts fully inside its box and less over one of its cells outside it; where
//! volumes overlap, the densest counts first, and the grid takes what they leave (Majercik et
//! al. 2021, section 7.3). The probes of the volumes are measured with those of the grid, in
//! one turn, within the same number of probes in a frame.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3};
use serde::{Deserialize, Serialize};

use super::grid::MAX_PROBES;

/// Volumes that are read at once. With more, those nearest the camera.
pub const MAX_VOLUMES: usize = 8;
/// Probes of all volumes together, at most. A volume that would need more gets a larger
/// spacing; volumes beyond it, farthest from the camera first, are not used.
pub const MAX_VOLUME_PROBES: u32 = 4096;
/// The index of the first probe of the volumes: after all probes that a grid can have.
pub const VOLUME_PROBES_FROM: u32 = MAX_PROBES;
/// The closest and the farthest distance between the probes of a volume.
const MIN_SPACING: f32 = 0.25;
const MAX_SPACING: f32 = 2.5;

/// A box in which the probes of indirect light lie closer together than in the scene's grid.
///
/// The box is aligned with the axes of the world and centred on the entity's position; the
/// entity's scale multiplies its size, its rotation is not used. Make it the inside of a room:
/// its light then counts fully on the floor, the walls and the ceiling, and fades into the
/// grid over one `spacing` outside.
///
/// ```
/// use vibe_renderer::ProbeVolume;
///
/// // A room of 10 × 3.5 × 10 m, with a probe every 0.75 m.
/// let room = ProbeVolume::new(10.0, 3.5, 10.0).with_spacing(0.75);
/// # assert_eq!(room.half_size.y, 1.75);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProbeVolume {
    /// Half of the size of the box along X, Y and Z, in metres.
    pub half_size: Vec3,
    /// Distance between probes, in metres, from 0.25 to 2.5.
    pub spacing: f32,
}
vibe_core::component!(ProbeVolume);

impl Default for ProbeVolume {
    fn default() -> Self {
        Self {
            half_size: Vec3::splat(5.0),
            spacing: 1.0,
        }
    }
}

impl ProbeVolume {
    /// A box of `width` × `height` × `depth` metres.
    #[must_use]
    pub fn new(width: f32, height: f32, depth: f32) -> Self {
        Self {
            half_size: Vec3::new(width, height, depth) * 0.5,
            ..Self::default()
        }
    }

    /// Sets the distance between probes.
    #[must_use]
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

/// A volume in the world, as the renderer reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumePlace {
    /// The middle of the box.
    pub center: Vec3,
    /// Half of the size of the box.
    pub half_size: Vec3,
    /// Distance between probes that was asked for.
    pub spacing: f32,
}

impl VolumePlace {
    /// The place of `volume` on an entity with the transform `transform`.
    #[must_use]
    pub fn of(volume: &ProbeVolume, transform: &Mat4) -> Self {
        let (scale, _, center) = transform.to_scale_rotation_translation();
        Self {
            center,
            half_size: (volume.half_size * scale.abs()).max(Vec3::splat(1e-3)),
            spacing: volume.spacing,
        }
    }

    /// Distance from `point` to the box; 0 inside of it.
    fn distance(&self, point: Vec3) -> f32 {
        ((point - self.center).abs() - self.half_size)
            .max(Vec3::ZERO)
            .length()
    }
}

/// A volume as the shaders read it (`ProbeVolume` of `probe_common.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ProbeVolumeUniform {
    /// Place of the probe of cell 0.
    pub origin: [f32; 3],
    pub spacing: f32,
    pub count: [i32; 3],
    /// Index of its first probe in the buffers.
    pub first_probe: u32,
    /// The box in which it counts fully.
    pub low: [f32; 3],
    pub _padding: u32,
    pub high: [f32; 3],
    pub _padding2: u32,
}

/// A volume with its probes: their spacing, their number and their place in the buffers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaidVolume {
    pub place: VolumePlace,
    /// Distance between probes: as asked for, within the limits and the number of probes.
    pub spacing: f32,
    /// Probes along each axis: the box, and one more layer on each side.
    pub count: IVec3,
    /// Index of its first probe in the buffers.
    pub first_probe: u32,
}

impl LaidVolume {
    /// The first probe lies one spacing below the lower corner of the box, and the last at
    /// least one spacing above the upper one, so that a place within one spacing of the box
    /// has its eight probes in the volume.
    fn uniform(&self) -> ProbeVolumeUniform {
        let low = self.place.center - self.place.half_size;
        let high = self.place.center + self.place.half_size;
        ProbeVolumeUniform {
            origin: (low - self.spacing).to_array(),
            spacing: self.spacing,
            count: self.count.to_array(),
            first_probe: self.first_probe,
            low: low.to_array(),
            _padding: 0,
            high: high.to_array(),
            _padding2: 0,
        }
    }
}

/// Probes along each axis of a box of `size` with probes `spacing` apart.
fn count_for(size: Vec3, spacing: f32) -> IVec3 {
    let cells = (size / spacing)
        .ceil()
        .min(Vec3::splat(MAX_VOLUME_PROBES as f32));
    cells.as_ivec3().max(IVec3::ONE) + IVec3::splat(3)
}

/// The spacing of a volume, as close to what was asked for as the limits allow, and its
/// number of probes.
fn spacing_of(place: &VolumePlace) -> (f32, IVec3) {
    let size = place.half_size * 2.0;
    let asked = if place.spacing.is_finite() {
        place.spacing
    } else {
        MAX_SPACING
    };
    let mut spacing = asked.clamp(MIN_SPACING, MAX_SPACING);
    let fits = |count: IVec3| count.as_i64vec3().element_product() <= i64::from(MAX_VOLUME_PROBES);
    while !fits(count_for(size, spacing)) {
        spacing *= 1.05;
    }
    (spacing, count_for(size, spacing))
}

/// The volumes that are read, and where their probes are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VolumeLayout {
    /// In the order in which they are read: the densest first, then the smallest.
    volumes: Vec<LaidVolume>,
    /// Probes of all of them.
    probes: u32,
}

impl VolumeLayout {
    /// The layout for the volumes at `places`, seen from `eye`.
    ///
    /// When they need more probes than [`MAX_VOLUME_PROBES`], or are more than
    /// [`MAX_VOLUMES`], those nearest `eye` are taken. Their probes are measured nearest
    /// first. `now` is the layout as it is: while the same volumes are taken, it stays, so
    /// that a camera that moves does not measure them anew.
    #[must_use]
    pub fn lay_out(places: &[VolumePlace], eye: Vec3, now: &Self) -> Self {
        let mut nearest: Vec<(f32, usize, f32, IVec3)> = places
            .iter()
            .enumerate()
            .map(|(i, place)| {
                let (spacing, count) = spacing_of(place);
                (place.distance(eye), i, spacing, count)
            })
            .collect();
        nearest.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut volumes = Vec::new();
        let mut probes = 0;
        for (_, i, spacing, count) in nearest {
            let needs = count.element_product() as u32;
            if volumes.len() == MAX_VOLUMES || probes + needs > MAX_VOLUME_PROBES {
                continue;
            }
            volumes.push(LaidVolume {
                place: places[i],
                spacing,
                count,
                first_probe: VOLUME_PROBES_FROM + probes,
            });
            probes += needs;
        }
        let same = |laid: &[LaidVolume]| {
            laid.len() == volumes.len()
                && volumes
                    .iter()
                    .all(|volume| laid.iter().any(|other| other.place == volume.place))
        };
        if same(&now.volumes) {
            return now.clone();
        }
        volumes.sort_by(|a, b| {
            let size = |volume: &LaidVolume| volume.place.half_size.element_product();
            a.spacing
                .total_cmp(&b.spacing)
                .then(size(a).total_cmp(&size(b)))
                .then(a.first_probe.cmp(&b.first_probe))
        });
        Self { volumes, probes }
    }

    /// Probes of all volumes.
    #[must_use]
    pub fn probes(&self) -> u32 {
        self.probes
    }

    /// The volumes, in the order in which they are read.
    #[must_use]
    pub fn volumes(&self) -> &[LaidVolume] {
        &self.volumes
    }

    /// The volumes as the shaders read them, after the grid's uniform.
    #[must_use]
    pub fn uniform(&self) -> [ProbeVolumeUniform; MAX_VOLUMES] {
        let mut uniform = [ProbeVolumeUniform::zeroed(); MAX_VOLUMES];
        for (slot, volume) in uniform.iter_mut().zip(&self.volumes) {
            *slot = volume.uniform();
        }
        uniform
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod tests;
