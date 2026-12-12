//! Which part of the world each shadow map of the sun covers.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

/// Maximum number of shadow cascades supported.
pub const MAX_CASCADES: usize = 4;

/// Distance from the camera at which the logarithmic split begins. It is not the near
/// plane, which is much closer than anything that is worth a shadow map of its own.
const SPLIT_START: f32 = 1.0;
/// How far the depth of a shadow map goes beyond its area, along the light. What is further
/// towards the light is drawn at the beginning of the depth (`ShadowPipeline::for_sun`).
const CASTER_DISTANCE: f32 = 100.0;

/// Configuration for cascaded shadow maps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CsmConfig {
    /// Number of cascades to use (1-4).
    pub cascade_count: u32,
    /// Distance from the camera up to which there are shadows.
    pub shadow_distance: f32,
    /// How the distance is shared out. With 0, all cascades reach equally far beyond the
    /// one before. With 1, each reaches a fixed factor further.
    pub split_lambda: f32,
    /// Size of each shadow map.
    pub cascade_resolution: u32,
    /// Distance that surfaces are moved towards the light, in world units, so that
    /// they do not shadow themselves.
    pub depth_bias: f32,
    /// Steepest surface, as depth over width, that is still handled exactly. Steeper
    /// ones can shadow themselves.
    pub max_slope: f32,
    /// Mixes neighbouring cascades, so that there is no visible line between them.
    pub blend_enabled: bool,
    /// Width of the soft edge filter in texels (1, 3 or 5).
    pub pcf_kernel_size: u32,
}

impl Default for CsmConfig {
    fn default() -> Self {
        Self {
            cascade_count: 4,
            shadow_distance: 500.0,
            split_lambda: 0.9,
            cascade_resolution: 2048,
            depth_bias: 0.01,
            max_slope: 10.0,
            blend_enabled: true,
            pcf_kernel_size: 3,
        }
    }
}

impl CsmConfig {
    /// Creates a disabled CSM configuration.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            cascade_count: 0,
            ..Default::default()
        }
    }

    /// Creates low-quality CSM settings.
    #[must_use]
    pub fn low() -> Self {
        Self {
            cascade_count: 1,
            shadow_distance: 50.0,
            cascade_resolution: 1024,
            blend_enabled: false,
            ..Default::default()
        }
    }

    /// Creates medium-quality CSM settings.
    #[must_use]
    pub fn medium() -> Self {
        Self {
            cascade_count: 2,
            shadow_distance: 100.0,
            ..Default::default()
        }
    }

    /// Creates high-quality CSM settings (default).
    #[must_use]
    pub fn high() -> Self {
        Self {
            shadow_distance: 200.0,
            ..Default::default()
        }
    }

    /// Creates ultra-quality CSM settings.
    #[must_use]
    pub fn ultra() -> Self {
        Self {
            cascade_resolution: 4096,
            pcf_kernel_size: 5,
            ..Default::default()
        }
    }

    /// Distance from the camera that each cascade reaches. Without a distance, there are none.
    #[must_use]
    pub fn reaches(&self) -> Vec<f32> {
        let count = self.cascade_count.min(MAX_CASCADES as u32);
        let end = self.shadow_distance;
        if end.is_nan() || end <= 0.0 {
            return Vec::new();
        }
        let start = SPLIT_START.min(end);
        (1..=count)
            .map(|i| {
                let part = i as f32 / count as f32;
                let even = start + (end - start) * part;
                let growing = start * (end / start).powf(part);
                even + (growing - even) * self.split_lambda
            })
            .collect()
    }
}

/// A shadow map of the sun, around a place.
///
/// It covers all directions around the camera, so that it stays valid when the camera
/// turns, and for a while when it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade {
    /// From the world to the shadow map.
    pub view_proj: Mat4,
    /// Place that the map is centred on.
    pub center: Vec3,
    /// Distance from the centre to the border of the map.
    pub reach: f32,
    /// Size of a texel in world units.
    pub texel: f32,
}

impl Cascade {
    /// Fits a shadow map around a place. `to_light` is the direction to the light.
    #[must_use]
    pub fn new(center: Vec3, reach: f32, to_light: Vec3, resolution: u32) -> Self {
        // A light that points straight up or down needs another up vector.
        let up = if to_light.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let light_view = look_to_mat4(Vec3::ZERO, -to_light, up);
        let texel = 2.0 * reach / resolution as f32;

        // Move the map in whole texels, in a light space that is fixed in the world.
        // Every texel then covers the same spot whenever the map is made again, which
        // keeps shadow edges from crawling while the camera moves.
        let place = light_view.transform_point3(center);
        let x = (place.x / texel).round() * texel;
        let y = (place.y / texel).round() * texel;
        let light_proj = directx::orthographic(
            x - reach,
            x + reach,
            y - reach,
            y + reach,
            -place.z - reach - CASTER_DISTANCE,
            -place.z + reach + CASTER_DISTANCE,
        );
        Self {
            view_proj: light_proj * light_view,
            center,
            reach,
            texel,
        }
    }

    /// Whether a ball can throw a shadow into this map.
    #[must_use]
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        let place = self.view_proj.project_point3(center);
        let border = 1.0 + radius / self.reach;
        place.x.abs() <= border && place.y.abs() <= border
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascades_reach_further_one_after_the_other() {
        for config in [CsmConfig::medium(), CsmConfig::high(), CsmConfig::ultra()] {
            let reaches = config.reaches();
            assert_eq!(reaches.len(), config.cascade_count as usize);
            assert!(reaches.windows(2).all(|pair| pair[0] < pair[1]));
            assert!((reaches[reaches.len() - 1] - config.shadow_distance).abs() < 0.01);
        }
        assert!(CsmConfig::disabled().reaches().is_empty());
    }

    // REQ-RND-006
    #[test]
    fn shadow_texels_stay_fixed_in_the_world() {
        // If a point keeps its place inside a texel, shadow edges do not crawl
        // while the camera moves.
        let point = Vec3::new(1.0, 0.0, -3.0);
        let light = Vec3::new(0.5, 1.0, 0.3).normalize();
        let config = CsmConfig::high();
        for reach in config.reaches() {
            let texels = |eye: Vec3| {
                let cascade = Cascade::new(eye, reach, light, config.cascade_resolution);
                let place = cascade.view_proj.project_point3(point).truncate();
                (place * 0.5 + 0.5) * config.cascade_resolution as f32
            };
            let reference = texels(Vec3::Y * 2.0);
            for step in 1..20 {
                let eye = Vec3::new(0.013 * step as f32, 2.0, 0.007 * step as f32);
                let shift = texels(eye) - reference;
                let error = (shift - shift.round()).abs().max_element();
                assert!(error < 0.05, "reach {reach}, step {step}: {error} texels");
            }
        }
    }

    #[test]
    fn objects_beside_the_map_throw_no_shadow_into_it() {
        let cascade = Cascade::new(Vec3::ZERO, 10.0, Vec3::Y, 1024);
        assert!(cascade.sees(Vec3::new(0.0, 50.0, 0.0), 1.0));
        assert!(cascade.sees(Vec3::new(10.5, 0.0, 0.0), 1.0));
        assert!(!cascade.sees(Vec3::new(11.5, 0.0, 0.0), 1.0));
    }

    #[test]
    fn no_distance_means_no_cascades() {
        for shadow_distance in [0.0, -1.0, f32::NAN] {
            let config = CsmConfig {
                shadow_distance,
                ..Default::default()
            };
            assert!(config.reaches().is_empty(), "{shadow_distance}");
        }
    }
}
