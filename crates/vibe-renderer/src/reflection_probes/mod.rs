//! Reflection probes: boxes whose surroundings are drawn from their middle, so that smooth
//! surfaces inside them mirror their room and not the sky (ADR-0095).
//!
//! A probe is drawn when it appears and when the scene or the light changes: one side of its
//! cube in a frame, and its levels filtered for rough mirrors in the frame after the sixth
//! side, with the code of the sky maps. Surfaces read it corrected for its box (Lagarde and
//! Zanuttini 2012, *Local Image-based Lighting with Parallax-corrected Cubemaps*).

mod capture;
mod filter;
mod maps;
mod schedule;
mod shrink;

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use wgpu::{Buffer, Sampler, TextureView};

pub(crate) use capture::{begin_capture, Capture};
pub(crate) use filter::Filter;
pub(crate) use maps::ProbeMaps;
pub(crate) use schedule::{Schedule, Work};

use crate::pass::{EvenLight, PassOutputs};
use crate::sky::MIRRORED_LEVELS;

/// Probes that are read at once. With more in a scene, those nearest the camera.
pub const MAX_PROBES: usize = 16;
/// Texels along a side of a probe's cube, when the scene asks for no more.
pub const PROBE_SIZE: u32 = 128;
/// Levels of a probe's cube: one for each roughness of the mirrored sky.
pub const PROBE_LEVELS: u32 = MIRRORED_LEVELS;
/// Bytes of a texel of the cubes: four half floats.
const TEXEL_BYTES: u64 = 8;

/// A box in which smooth surfaces mirror what is seen from its middle, in place of the sky.
///
/// The box is aligned with the axes of the world and centred on the entity's position. The
/// entity's scale multiplies its size; its rotation is not used. Where boxes overlap, the
/// smaller one counts first.
///
/// ```
/// use vibe_renderer::ReflectionProbe;
///
/// // A room of 8 × 3 × 6 m, whose reflections fade out over a quarter of a metre around it.
/// let room = ReflectionProbe::new(8.0, 3.0, 6.0).with_border(0.25);
/// # assert_eq!(room.half_size.x, 4.0);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReflectionProbe {
    /// Half of the size of the box along X, Y and Z, in metres.
    pub half_size: Vec3,
    /// Width of the border around the box over which its reflections fade out, in metres.
    /// Inside the box they are whole, so that the box can be the room itself.
    pub border: f32,
    /// How many texels a side of what it shows shall have, for a room in which a polished thing
    /// stands near the camera: 512 tells things apart that are 0.2 degrees wide, and the usual
    /// 128 those of 0.7. The level of quality can allow fewer ([`ProbeDetail`]), and never
    /// fewer than 128. All probes of a scene get the most that one of them asks for.
    ///
    /// [`ProbeDetail`]: crate::ProbeDetail
    pub texels: u32,
}
vibe_core::component!(ReflectionProbe);

impl Default for ReflectionProbe {
    fn default() -> Self {
        Self {
            half_size: Vec3::splat(5.0),
            border: 0.5,
            texels: PROBE_SIZE,
        }
    }
}

impl ReflectionProbe {
    /// A box of `width` × `height` × `depth` metres.
    #[must_use]
    pub fn new(width: f32, height: f32, depth: f32) -> Self {
        Self {
            half_size: Vec3::new(width, height, depth) * 0.5,
            ..Self::default()
        }
    }

    /// Sets the width of the border over which the reflections fade out.
    #[must_use]
    pub fn with_border(mut self, border: f32) -> Self {
        self.border = border;
        self
    }

    /// Sets how many texels a side of what it shows shall have.
    #[must_use]
    pub fn with_texels(mut self, texels: u32) -> Self {
        self.texels = texels;
        self
    }
}

/// A probe in the world, as the renderer reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbePlace {
    /// The middle of the box, where the probe sees from.
    pub center: Vec3,
    /// Half of the size of the box.
    pub half_size: Vec3,
    /// Width of the border over which it fades out.
    pub border: f32,
    /// How many texels a side shall have.
    pub texels: u32,
}

impl ProbePlace {
    /// The place of `probe` on an entity with the transform `transform`.
    #[must_use]
    pub fn of(probe: &ReflectionProbe, transform: &Mat4) -> Self {
        let (scale, _, center) = transform.to_scale_rotation_translation();
        Self {
            center,
            half_size: (probe.half_size * scale.abs()).max(Vec3::splat(1e-3)),
            border: probe.border.max(0.0),
            texels: probe.texels,
        }
    }

    fn volume(&self) -> f32 {
        self.half_size.x * self.half_size.y * self.half_size.z
    }
}

/// The reflection probes of a frame, and what they and the probes of indirect light have to
/// know of its scene.
#[derive(Clone, Debug)]
pub struct ProbeScene {
    /// Every probe of the scene.
    pub places: Arc<[ProbePlace]>,
    /// The factor of the exposure of the camera, as in `CameraUniformPbr::exposure`.
    pub exposure: f32,
    /// How often one scene took the place of another. When it goes up, what the probes of
    /// indirect light measured is of another scene (ADR-0140).
    pub handovers: u64,
    /// How evenly bounced light changes, and what is done to it until it is in the picture.
    pub even_light: EvenLight,
}

impl ProbeScene {
    /// The same after a frame that left `outputs`.
    #[must_use]
    pub fn after(&self, outputs: PassOutputs) -> Self {
        Self {
            even_light: self.even_light.after(outputs),
            ..self.clone()
        }
    }
}

impl Default for ProbeScene {
    fn default() -> Self {
        Self {
            places: Arc::new([]),
            exposure: 1.0,
            handovers: 0,
            even_light: EvenLight::default(),
        }
    }
}

/// What the surfaces read of the probes: the boxes, their cubes and the sampler.
#[derive(Clone)]
pub struct Reflections {
    /// `ProbesUniform`.
    pub boxes: Arc<Buffer>,
    /// All cubes, in one array.
    pub maps: Arc<TextureView>,
    /// Reads the cubes, between texels and levels.
    pub sampler: Arc<Sampler>,
}

/// One probe as the shaders read it (`ReflectionProbe` in `reflection_probes.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ProbeUniform {
    /// The middle (xyz), and the cube in the array (w).
    pub center: [f32; 4],
    /// Half the size (xyz), and the width of the border (w).
    pub extent: [f32; 4],
}

/// The probes that can be read, the smallest box first (`ReflectionProbes` in
/// `reflection_probes.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct ProbesUniform {
    /// Their number (x).
    pub count: [u32; 4],
    pub probes: [ProbeUniform; MAX_PROBES],
}

impl ProbesUniform {
    /// The uniform of `probes`: each with its cube and its place, at most [`MAX_PROBES`].
    #[must_use]
    pub fn of(probes: &[(usize, ProbePlace)]) -> Self {
        let mut uniform = Self::zeroed();
        for (slot, (cube, place)) in uniform.probes.iter_mut().zip(probes) {
            *slot = ProbeUniform {
                center: place.center.extend(*cube as f32).to_array(),
                extent: place.half_size.extend(place.border).to_array(),
            };
        }
        uniform.count[0] = probes.len().min(MAX_PROBES) as u32;
        uniform
    }
}

/// Bytes of the GPU that a probe of `size` texels a side takes: its cube with all levels.
#[must_use]
pub const fn probe_bytes(size: u32) -> u64 {
    cube_bytes(size, PROBE_LEVELS)
}

/// Bytes that the capture takes besides the probes: a cube with all levels down to one texel,
/// the depth of one side, and, for a side that is drawn at twice its size, that picture.
#[must_use]
pub const fn capture_bytes(size: u32, twice: bool) -> u64 {
    let side = size as u64 * size as u64;
    let drawn = if twice {
        4 * side * (4 + TEXEL_BYTES)
    } else {
        side * 4
    };
    cube_bytes(size, size.ilog2() + 1) + drawn
}

/// Bytes of a cube of `size` texels a side with `levels` levels.
const fn cube_bytes(size: u32, levels: u32) -> u64 {
    let mut texels = 0;
    let mut level = 0;
    while level < levels {
        let side = (size >> level) as u64;
        texels += side * side;
        level += 1;
    }
    texels * 6 * TEXEL_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_062_a_probe_takes_at_most_its_memory() {
        let (probe, capture) = (probe_bytes(PROBE_SIZE), capture_bytes(PROBE_SIZE, false));
        assert!(probe <= 1_100_000, "{probe} bytes");
        assert!(capture <= 1_200_000, "{capture} bytes");
    }

    // REQ-RND-182, criterion 4
    #[test]
    fn req_rnd_182_four_times_the_texels_take_four_times_the_memory() {
        let sizes = [256, 512, 1024];
        let probes = sizes.map(|size| probe_bytes(size).div_ceil(100_000));
        assert_eq!(probes, [42, 168, 671], "tenths of a megabyte");
        let captures = sizes.map(|size| capture_bytes(size, true).div_ceil(100_000));
        assert_eq!(captures, [74, 294, 1175], "tenths of a megabyte");
    }

    // REQ-RND-182, criterion 1
    #[test]
    fn req_rnd_182_a_probe_of_an_older_file_asks_for_128_texels() {
        let file = r#"{ "half_size": [1.0, 1.0, 1.0], "border": 0.5 }"#;
        let probe: ReflectionProbe = serde_json::from_str(file).expect("read");
        assert_eq!(probe.texels, 128);
    }

    #[test]
    fn the_shaders_read_the_sizes_of_the_rust_side() {
        let source = crate::pbr::REFLECTION_PROBES;
        let levels = format!("const REFLECTION_LEVELS: f32 = {}.0;", PROBE_LEVELS - 1);
        let count = format!("const MAX_REFLECTION_PROBES: u32 = {MAX_PROBES}u;");
        let array = format!("probes: array<ReflectionProbe, {MAX_PROBES}>,");
        for line in [levels, count, array] {
            assert!(source.contains(&line), "{line}");
        }
        assert_eq!(std::mem::size_of::<ProbesUniform>(), 16 + 32 * MAX_PROBES);
    }

    #[test]
    fn a_place_takes_the_position_and_the_scale_of_its_entity() {
        let probe = ReflectionProbe::new(2.0, 4.0, 6.0).with_border(0.5);
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, -1.0),
            glam::Quat::from_rotation_y(0.3),
            Vec3::new(1.0, 2.0, 3.0),
        );
        let place = ProbePlace::of(&probe, &transform);
        assert!(place.center.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-5));
        assert!(place.half_size.abs_diff_eq(Vec3::new(2.0, 2.0, 3.0), 1e-5));
        assert_eq!(place.border, 0.5);
    }

    #[test]
    fn the_uniform_holds_each_probe_with_its_cube() {
        let place = ProbePlace {
            center: Vec3::ONE,
            half_size: Vec3::splat(2.0),
            border: 0.25,
            texels: PROBE_SIZE,
        };
        let uniform = ProbesUniform::of(&[(3, place)]);
        assert_eq!(uniform.count[0], 1);
        assert_eq!(uniform.probes[0].center, [1.0, 1.0, 1.0, 3.0]);
        assert_eq!(uniform.probes[0].extent, [2.0, 2.0, 2.0, 0.25]);
    }
}
