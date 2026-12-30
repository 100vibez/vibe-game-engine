//! The block of numbers that the shaders read the fog from.

use super::curve::MAX_FOG_KNOTS;
use super::{FogMode, FogSettings, MAX_ANISOTROPY};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// GPU uniform for fog parameters.
///
/// This struct is used to pass fog settings to the shader. It uses a layout
/// compatible with WGSL uniform buffers.
///
/// # Memory Layout
/// - Total size: 896 bytes (56 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FogUniform {
    /// Fog color (xyz) and density (w).
    pub color_density: [f32; 4],
    /// Start distance (x), end distance (y), height falloff (z), base height (w).
    pub distance_params: [f32; 4],
    /// Mode (x), enabled (y), lit (z), anisotropy (w).
    pub mode_enabled: [f32; 4],
    /// The direction towards the sun that lights the fog (xyz).
    pub sun_direction: [f32; 4],
    /// The light of that sun after the exposure: its colour times its illuminance (xyz).
    pub sun_light: [f32; 4],
    /// The ambient light of the scene after the exposure (xyz), and the distance from the
    /// camera that the exponential modes leave clear (w).
    pub ambient: [f32; 4],
    /// The knots of the curve by distance: the optical depth towards the sun for red, green
    /// and blue (xyz), and the distance (w). Those beyond the count are not read.
    pub knots: [[f32; 4]; MAX_FOG_KNOTS],
    /// The optical depth of each knot away from the sun (xyz).
    pub knots_away: [[f32; 4]; MAX_FOG_KNOTS],
    /// The colour of the fog away from the sun (xyz), and the number of knots (w).
    pub away: [f32; 4],
    /// The cosine of the angle to the sun up to which the fog is that towards it (x) and from
    /// which it is that away from it (y); 1 where the two differ and a sun lights the scene
    /// (z); 1 where the sky is seen through the fog (w).
    pub turn: [f32; 4],
}

impl FogUniform {
    /// Creates a new fog uniform with default values (fog disabled).
    #[must_use]
    pub fn new() -> Self {
        Self::from(&FogSettings::default())
    }
}

impl Default for FogUniform {
    fn default() -> Self {
        Self::new()
    }
}

/// The distance that the shader leaves clear: none in linear fog, and never less than none.
fn clear_distance(settings: &FogSettings) -> f32 {
    match settings.mode {
        FogMode::Linear => 0.0,
        FogMode::Exponential | FogMode::ExponentialSquared => settings.clear_distance.max(0.0),
        FogMode::Curve => 0.0,
    }
}

impl From<&FogSettings> for FogUniform {
    fn from(settings: &FogSettings) -> Self {
        let mode: u32 = match settings.mode {
            FogMode::Linear => 0,
            FogMode::Exponential => 1,
            FogMode::ExponentialSquared => 2,
            FogMode::Curve => 3,
        };
        let curve = Curve::of(settings);
        // A curve without knots is no fog.
        let drawn = settings.enabled && (settings.mode != FogMode::Curve || curve.count > 0);
        let enabled: u32 = u32::from(drawn);

        Self {
            color_density: [
                settings.color[0],
                settings.color[1],
                settings.color[2],
                settings.density,
            ],
            distance_params: [
                settings.start,
                settings.end,
                settings.height_falloff,
                settings.base_height,
            ],
            mode_enabled: [
                mode as f32,
                enabled as f32,
                f32::from(u8::from(settings.lit)),
                settings.anisotropy.clamp(-MAX_ANISOTROPY, MAX_ANISOTROPY),
            ],
            sun_direction: [0.0; 4],
            sun_light: [0.0; 4],
            ambient: [0.0, 0.0, 0.0, clear_distance(settings)],
            knots: curve.knots,
            knots_away: curve.knots_away,
            away: curve.away,
            turn: [
                curve.turn[0],
                curve.turn[1],
                curve.turn[2],
                f32::from(u8::from(settings.over_sky)),
            ],
        }
    }
}

impl FogUniform {
    /// The same fog lit by a sun, given as the direction towards it and its light (colour
    /// times illuminance), and by the scene's ambient light, both after the exposure.
    #[must_use]
    pub fn lit_by(mut self, sun: Option<(Vec3, Vec3)>, ambient: Vec3) -> Self {
        let (towards, light) = sun.unwrap_or((Vec3::Y, Vec3::ZERO));
        self.sun_direction = towards.normalize_or_zero().extend(0.0).to_array();
        self.sun_light = light.extend(0.0).to_array();
        self.ambient = ambient.extend(self.ambient[3]).to_array();
        if sun.is_none() {
            // Without a sun there is no direction to turn away from.
            self.turn[2] = 0.0;
        }
        self
    }
}

impl FogUniform {
    /// What of this block a picture depends on, apart from the light on the fog: the numbers
    /// that the shaders read in its mode, and 0 in place of those that they do not. `None`
    /// for fog that is not drawn. Fogs that differ only in what their mode ignores give the
    /// same, so that a picture of the scene that is kept, as that of a reflection probe, is
    /// not drawn again for them.
    ///
    /// Linear fog reads no density, and the exponential modes read neither of its two
    /// distances. A curve reads none of the three and no falloff with height; its second
    /// depths, colour and angles count only where a sun lights a scene whose fog has them.
    /// The anisotropy turns the light of lit fog only.
    #[must_use]
    pub fn in_effect(&self) -> Option<Self> {
        let [mode, drawn, lit, _] = self.mode_enabled;
        if drawn <= 0.0 {
            return None;
        }
        let mut read = Self {
            sun_direction: [0.0; 4],
            sun_light: [0.0; 4],
            ambient: [0.0, 0.0, 0.0, self.ambient[3]],
            ..*self
        };
        if lit == 0.0 {
            read.mode_enabled[3] = 0.0;
        }
        match mode as u32 {
            0 => read.color_density[3] = 0.0,
            1 | 2 => read.distance_params[..2].fill(0.0),
            _ => {
                read.color_density[3] = 0.0;
                read.distance_params = [0.0; 4];
                if self.turn[2] <= 0.0 {
                    read.knots_away = [[0.0; 4]; MAX_FOG_KNOTS];
                    read.away[..3].fill(0.0);
                    read.turn[..2].fill(0.0);
                }
            }
        }
        Some(read)
    }
}

/// The part of the block that holds the curve of [`FogMode::Curve`].
struct Curve {
    knots: [[f32; 4]; MAX_FOG_KNOTS],
    knots_away: [[f32; 4]; MAX_FOG_KNOTS],
    away: [f32; 4],
    turn: [f32; 3],
    count: usize,
}

impl Curve {
    fn of(settings: &FogSettings) -> Self {
        let mut curve = Self {
            knots: [[0.0; 4]; MAX_FOG_KNOTS],
            knots_away: [[0.0; 4]; MAX_FOG_KNOTS],
            away: [0.0; 4],
            turn: [1.0, -1.0, 0.0],
            count: 0,
        };
        if settings.mode != FogMode::Curve {
            return curve;
        }
        let depth = |[r, g, b]: [f32; 3], w: f32| [r.max(0.0), g.max(0.0), b.max(0.0), w];
        let knots = settings.curve.read();
        for (index, knot) in knots.iter().enumerate() {
            curve.knots[index] = depth(knot.depth, knot.distance);
            curve.knots_away[index] = depth(knot.away.unwrap_or(knot.depth), 0.0);
        }
        curve.count = knots.len();
        curve.away[3] = knots.len() as f32;
        if let Some(away) = settings.curve.away {
            let cos = |degrees: f32| degrees.clamp(0.0, 180.0).to_radians().cos();
            let [r, g, b] = away.color;
            curve.away = [r, g, b, knots.len() as f32];
            let towards = cos(away.towards_until);
            // The smooth step needs its second edge above its first.
            curve.turn = [towards, cos(away.away_from).min(towards - 1e-4), 1.0];
        }
        curve
    }
}
