//! SSR configuration settings.

use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_SSR_MAX_DISTANCE, DEFAULT_SSR_MAX_STEPS, DEFAULT_SSR_REFINEMENT_STEPS,
    DEFAULT_SSR_THICKNESS,
};

/// Configuration settings for Screen-Space Reflections.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SsrSettings {
    /// Maximum ray distance in world units.
    /// Rays beyond this distance will fall back to IBL.
    pub max_distance: f32,

    /// Thickness threshold for hit detection.
    /// Smaller values are more accurate but may cause holes.
    pub thickness: f32,

    /// Maximum number of ray march steps.
    /// More steps = better quality but slower.
    pub max_steps: u32,

    /// Number of binary search refinement steps after initial hit.
    /// Improves hit precision at minimal cost.
    pub refinement_steps: u32,

    /// Render at half resolution for better performance.
    /// Results are upscaled during resolve.
    pub half_resolution: bool,

    /// Enable temporal jittering for TAA integration.
    /// Distributes ray origins over multiple frames for smoother results.
    pub jitter_enabled: bool,

    /// Roughness threshold above which SSR is disabled.
    /// Very rough surfaces don't benefit from SSR.
    pub roughness_threshold: f32,

    /// Fade distance at screen edges.
    /// Prevents artifacts from rays going off-screen.
    pub edge_fade_distance: f32,

    /// Intensity multiplier for SSR contribution.
    pub intensity: f32,

    /// Debug visualization mode for SSR resolve.
    /// 0 = off, 1 = mask, 2 = hit_uv, 3 = hit_depth
    pub debug_mode: u32,

    /// The border of a reflection is as wide as the cone of the surface's lobe
    /// (REQ-RND-153): what the rays brought back gets a picture of its own with smaller
    /// sizes, and a rough surface reads the size that is as wide as its cone. Without it a
    /// border is one or two pixels wide at every roughness, which is nearly right only for a
    /// surface that is close to a mirror.
    #[serde(default = "SsrSettings::has_cone_borders")]
    pub cone_borders: bool,

    /// Whether rays are sent from every material, also from one that asks to be left out
    /// ([`Material::skip_screen_reflections`](crate::Material::skip_screen_reflections),
    /// REQ-RND-175). Only the highest level does.
    #[serde(default)]
    pub every_material: bool,
}

impl Default for SsrSettings {
    fn default() -> Self {
        Self {
            max_distance: DEFAULT_SSR_MAX_DISTANCE,
            thickness: DEFAULT_SSR_THICKNESS,
            max_steps: DEFAULT_SSR_MAX_STEPS,
            refinement_steps: DEFAULT_SSR_REFINEMENT_STEPS,
            half_resolution: true,
            jitter_enabled: true,
            roughness_threshold: 0.5,
            edge_fade_distance: 0.1,
            intensity: 1.0,
            debug_mode: 0,
            cone_borders: true,
            every_material: false,
        }
    }
}

impl SsrSettings {
    /// What settings that were written before [`Self::cone_borders`] get for it.
    fn has_cone_borders() -> bool {
        true
    }

    /// The lowest level, with a small graphics chip in mind: the cheapest form.
    ///
    /// No picture of the reflection with smaller sizes, and so a border that is one or two
    /// pixels wide. For that to be nearly right, rays are sent only from surfaces up to
    /// roughness 0.15, where the cone is under a tenth of the ray's length; a rougher
    /// surface keeps the reflection of its probe or of the sky.
    pub fn low() -> Self {
        Self {
            max_steps: 32,
            refinement_steps: 4,
            half_resolution: true,
            roughness_threshold: 0.15,
            cone_borders: false,
            ..Default::default()
        }
    }

    /// Creates medium-quality SSR settings (default).
    pub fn medium() -> Self {
        Self::default()
    }

    /// Creates high-quality SSR settings.
    pub fn high() -> Self {
        Self {
            max_steps: 96,
            refinement_steps: 12,
            half_resolution: false,
            roughness_threshold: 0.6,
            ..Default::default()
        }
    }

    /// Creates ultra-quality SSR settings.
    pub fn ultra() -> Self {
        Self {
            max_steps: 128,
            refinement_steps: 16,
            half_resolution: false,
            roughness_threshold: 0.7,
            every_material: true,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_settings_default() {
        let settings = SsrSettings::default();
        assert_eq!(settings.max_steps, DEFAULT_SSR_MAX_STEPS);
        assert!(settings.half_resolution);
        assert!(settings.jitter_enabled);
    }

    #[test]
    fn test_ssr_quality_presets() {
        let low = SsrSettings::low();
        let medium = SsrSettings::medium();
        let high = SsrSettings::high();
        let ultra = SsrSettings::ultra();

        // Steps should increase with quality
        assert!(low.max_steps < medium.max_steps);
        assert!(medium.max_steps < high.max_steps);
        assert!(high.max_steps <= ultra.max_steps);

        // Low/medium use half-res, high/ultra use full-res
        assert!(low.half_resolution);
        assert!(medium.half_resolution);
        assert!(!high.half_resolution);
        assert!(!ultra.half_resolution);
    }

    // REQ-RND-153
    #[test]
    fn the_lowest_level_does_without_the_picture_and_takes_near_mirrors_only() {
        let low = SsrSettings::low();
        assert!(!low.cone_borders);
        // The cone of the roughest surface that sends a ray is under a tenth of the ray.
        let alpha = low.roughness_threshold * low.roughness_threshold;
        assert!(2.0 * (2.0 * alpha.atan()).tan() < 0.1);
        for level in [
            SsrSettings::medium(),
            SsrSettings::high(),
            SsrSettings::ultra(),
        ] {
            assert!(level.cone_borders);
        }
    }

    // REQ-RND-153
    #[test]
    fn settings_from_before_the_borders_read_with_them() {
        let mut written = serde_json::to_value(SsrSettings::low()).expect("settings are data");
        let fields = written.as_object_mut().expect("with named fields");
        fields.remove("cone_borders").expect("the field is written");
        let read: SsrSettings = serde_json::from_value(written).expect("they read");
        assert!(read.cone_borders);
    }
}
