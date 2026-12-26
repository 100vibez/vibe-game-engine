//! The light in the air (ADR-0174): what the shaders read of it, and which lamps get a patch.
//!
//! The volume of the view has cells that are coarse near a lamp: 16 cm wide at 12 m, where the
//! light changes within a few centimetres. A patch is a part of the picture around one lamp with
//! finer cells. It reaches a fixed share of the lamp's distance, so it covers the same part of
//! the picture and costs the same at every distance.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::gi::ProbeReach;
use crate::light_uniform::LampUniform;

/// The distance from the camera that the volume of the view reaches, in metres.
const RANGE: f32 = 64.0;
/// The most patches in a frame. The texture has room for all of them (6.6 MB).
pub(crate) const MAX_PATCHES: usize = 16;
/// The radius of a patch, against the distance of its lamp: six cells of the volume.
/// Must match `LIT_AIR_PATCH_RADIUS` in `lit_air_places.wgsl`.
const RADIUS: f32 = 0.08;
/// How much brighter than the first lamp without a patch a lamp is that has all of its own.
const FADE: f32 = 0.25;
/// Lamps after this one have no patch.
const LAMPS: usize = 256;
/// The steepest angle from the view at which the sides of a patch are placed, in radians.
const STEEPEST: f32 = 1.4;

/// The air close to one lamp. NOTE: must match `AirPatch` in `lit_air_places.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Patch {
    /// The lowest place in the picture (x, y) and the highest (z, w), from 0 to 1.
    place: [f32; 4],
    /// Where it begins (x) and how long it is (y), in metres; its share of the light near the
    /// lamp (z); the number of the lamp (w).
    reach: [f32; 4],
}

/// NOTE: must match `LitAir` in `lit_air_places.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct LitAirUniform {
    state: [f32; 4],
    sky_air: [f32; 4],
    patches: [Patch; MAX_PATCHES],
    patch_of_lamp: [[u32; 4]; LAMPS / 16],
    /// Where the air takes its light from the probes ([`ProbeReach`]).
    around_low: [f32; 4],
    around_high: [f32; 4],
    around_fade: [f32; 4],
}

/// The view that the light is filled for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AirView {
    pub view: Mat4,
    pub projection: Mat4,
    pub place: Vec3,
}

impl LitAirUniform {
    /// No light in the air, next to an air of the sky of `sky_air` texels.
    pub(crate) fn dark(sky_air: [u32; 3]) -> Self {
        let [x, y, z] = sky_air.map(|size| size as f32);
        Self {
            sky_air: [x, y, z, 0.0],
            ..Self::zeroed()
        }
    }

    /// The light of `lamps`, seen from `view`.
    pub(crate) fn new(sky_air: [u32; 3], view: &AirView, lamps: &[LampUniform]) -> Self {
        let mut made = Self::dark(sky_air);
        let chosen = choose(view, lamps);
        made.state = [1.0, RANGE, chosen.len() as f32, 0.0];
        for (number, patch) in chosen.into_iter().enumerate() {
            let lamp = patch.reach[3] as usize;
            made.patch_of_lamp[lamp / 16][(lamp / 4) % 4] |=
                (number as u32 + 1) << (8 * (lamp % 4));
            made.patches[number] = patch;
        }
        made
    }

    /// The same with the light of the probes as far as `reach`.
    pub(crate) fn around(self, reach: &ProbeReach) -> Self {
        let [low, high, fade] =
            [reach.low, reach.high, reach.fade].map(|v| v.extend(0.0).to_array());
        Self {
            around_low: low,
            around_high: high,
            around_fade: fade,
            ..self
        }
    }

    /// Whether there is light to fill in.
    pub(crate) fn is_lit(&self) -> bool {
        self.state[0] != 0.0
    }

    /// How many patches there are.
    pub(crate) fn patches(&self) -> u32 {
        self.state[2] as u32
    }
}

/// The patches of the lamps that are brightest in the air of the picture, the brightest first.
///
/// The share of a patch grows from 0 with the brightness of its lamp above that of the first
/// lamp without one. A lamp that gains or loses its patch while the camera moves has a share of 0
/// then, so the picture does not jump.
fn choose(view: &AirView, lamps: &[LampUniform]) -> Vec<Patch> {
    // Rays of an orthographic view do not meet, so a patch has no fixed size in the picture.
    if view.projection.w_axis.w != 0.0 {
        return Vec::new();
    }
    let mut seen: Vec<_> = lamps
        .iter()
        .take(LAMPS)
        .enumerate()
        .filter_map(|(number, lamp)| patch(view, number, lamp))
        .collect();
    seen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let next = seen.get(MAX_PATCHES).map_or(0.0, |(bright, _)| *bright);
    seen.truncate(MAX_PATCHES);
    seen.into_iter()
        .map(|(bright, mut patch)| {
            patch.reach[2] = ((bright - next) / (FADE * next).max(f32::MIN_POSITIVE)).min(1.0);
            patch
        })
        .filter(|patch| patch.reach[2] > 0.0)
        .collect()
}

/// The patch of a lamp and how bright its air is in the picture, or `None` when no part of the
/// patch is in the picture.
fn patch(view: &AirView, number: usize, lamp: &LampUniform) -> Option<(f32, Patch)> {
    let place = Vec3::from_slice(&lamp.position[..3]);
    let light = Vec3::from_slice(&lamp.color[..3]).max_element();
    let distance = place.distance(view.place);
    if light <= 0.0 || distance <= 0.01 {
        return None;
    }
    let radius = RADIUS * distance;
    let seen = view.view.transform_point3(place);
    let p = &view.projection;
    let [left, right] = sides(seen.x, seen.z, radius).map(|side| side * p.x_axis.x - p.z_axis.x);
    let [low, high] = sides(seen.y, seen.z, radius).map(|side| side * p.y_axis.y - p.z_axis.y);
    // How far the patch has come into the picture, against its size: 0 at the edge.
    let inside = |low: f32, high: f32| (high + 1.0).min(1.0 - low) / (high - low).max(1e-6);
    let inside = inside(left, right).min(inside(low, high)).min(1.0);
    if inside <= 0.0 {
        return None;
    }
    let patch = Patch {
        place: [
            left * 0.5 + 0.5,
            0.5 - high * 0.5,
            right * 0.5 + 0.5,
            0.5 - low * 0.5,
        ],
        reach: [distance - radius, 2.0 * radius, 1.0, number as f32],
    };
    // The light of a ray that passes a lamp falls with its distance from the lamp, which grows
    // with that of the camera for the same place in the picture.
    Some((light / distance * inside, patch))
}

/// The sides of a ball in the picture, as tangents of their angles from the view: its middle is
/// `across` the view and at `depth`, which is negative before the camera.
fn sides(across: f32, depth: f32, radius: f32) -> [f32; 2] {
    let middle = across.atan2(-depth);
    let half = (radius / across.hypot(depth)).min(1.0).asin();
    [middle - half, middle + half].map(|side| side.clamp(-STEEPEST, STEEPEST).tan())
}

#[cfg(test)]
mod tests;
