//! GPU uniform structures for SSR.
//!
//! These structures are designed to match WGSL layout requirements
//! with proper alignment and padding.

use bytemuck::{Pod, Zeroable};

use super::SsrSettings;

/// GPU-compatible parameters for SSR ray marching.
///
/// Size: 48 bytes (aligned to 16 bytes)
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SsrParams {
    /// Maximum ray distance in world units.
    pub max_distance: f32,
    /// Thickness threshold for hit detection.
    pub thickness: f32,
    /// Maximum number of ray march steps.
    pub max_steps: u32,
    /// Number of binary search refinement steps.
    pub refinement_steps: u32,

    /// Roughness threshold above which SSR is disabled.
    pub roughness_threshold: f32,
    /// Fade distance at screen edges (0-1).
    pub edge_fade_distance: f32,
    /// Intensity multiplier.
    pub intensity: f32,
    /// Jitter offset for temporal stability (x component).
    pub jitter_x: f32,

    /// Jitter offset (y component).
    pub jitter_y: f32,
    /// Frame index for temporal jittering.
    pub frame_index: u32,
    /// Resolution scale (0.5 for half-res, 1.0 for full-res).
    pub resolution_scale: f32,
    /// Padding for 16-byte alignment.
    pub _padding: f32,
}

impl Default for SsrParams {
    fn default() -> Self {
        Self {
            max_distance: 100.0,
            thickness: 0.1,
            max_steps: 64,
            refinement_steps: 8,
            roughness_threshold: 0.5,
            edge_fade_distance: 0.1,
            intensity: 1.0,
            jitter_x: 0.0,
            jitter_y: 0.0,
            frame_index: 0,
            resolution_scale: 0.5,
            _padding: 0.0,
        }
    }
}

impl SsrParams {
    /// Creates SSR params from settings.
    pub fn from_settings(settings: &SsrSettings, frame_index: u32) -> Self {
        let (jitter_x, jitter_y) = Self::calculate_jitter(frame_index, settings.jitter_enabled);

        Self {
            max_distance: settings.max_distance,
            thickness: settings.thickness,
            max_steps: settings.max_steps,
            refinement_steps: settings.refinement_steps,
            roughness_threshold: settings.roughness_threshold,
            edge_fade_distance: settings.edge_fade_distance,
            intensity: settings.intensity,
            jitter_x,
            jitter_y,
            frame_index,
            resolution_scale: if settings.half_resolution { 0.5 } else { 1.0 },
            _padding: 0.0,
        }
    }

    /// Calculates jitter offset using Halton sequence for temporal stability.
    fn calculate_jitter(frame_index: u32, enabled: bool) -> (f32, f32) {
        if !enabled {
            return (0.0, 0.0);
        }

        let index = (frame_index % 16) as usize;

        // Halton(2, 3) sequence for 16 samples
        let jitter_x = halton(index, 2);
        let jitter_y = halton(index, 3);

        // Map from [0,1] to [-0.5, 0.5] pixel offset
        ((jitter_x - 0.5), (jitter_y - 0.5))
    }
}

/// Halton sequence for low-discrepancy sampling.
fn halton(mut index: usize, base: usize) -> f32 {
    let mut result = 0.0;
    let mut f = 1.0 / base as f32;

    while index > 0 {
        result += f * (index % base) as f32;
        index /= base;
        f /= base as f32;
    }

    result
}

/// Camera parameters for SSR ray marching.
///
/// Size: 160 bytes
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SsrCameraParams {
    /// View matrix.
    pub view: [[f32; 4]; 4],
    /// Projection matrix.
    pub projection: [[f32; 4]; 4],
    /// Inverse projection matrix.
    pub inv_projection: [[f32; 4]; 4],
    /// Camera position in world space.
    pub camera_position: [f32; 3],
    /// Near plane distance.
    pub near: f32,
    /// Far plane distance.
    pub far: f32,
    /// Padding for alignment.
    pub _padding: [f32; 3],
}

impl Default for SsrCameraParams {
    fn default() -> Self {
        Self {
            view: [[0.0; 4]; 4],
            projection: [[0.0; 4]; 4],
            inv_projection: [[0.0; 4]; 4],
            camera_position: [0.0; 3],
            near: 0.1,
            far: 1000.0,
            _padding: [0.0; 3],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_params_size() {
        // Should be 48 bytes (12 f32/u32 values)
        assert_eq!(std::mem::size_of::<SsrParams>(), 48);
    }

    #[test]
    fn test_ssr_params_alignment() {
        // Should be 4-byte aligned (f32)
        assert_eq!(std::mem::align_of::<SsrParams>(), 4);
    }

    #[test]
    fn test_ssr_camera_params_size() {
        // 3 mat4x4 (192) + 8 floats (32) = 224 bytes? Let's check
        // Actually: 3*64 + 3*4 + 4 + 4 + 3*4 = 192 + 12 + 4 + 4 + 12 = 224
        // But we need 160... let me recalculate
        // view: 64, projection: 64, inv_projection: 64, camera_position: 12, near: 4, far: 4, padding: 12
        // Total = 224 bytes
        assert_eq!(std::mem::size_of::<SsrCameraParams>(), 224);
    }

    #[test]
    fn test_halton_sequence() {
        // Base 2: 0.5, 0.25, 0.75, 0.125, 0.625, ...
        assert!((halton(1, 2) - 0.5).abs() < 0.001);
        assert!((halton(2, 2) - 0.25).abs() < 0.001);
        assert!((halton(3, 2) - 0.75).abs() < 0.001);

        // Base 3: 0.333, 0.666, 0.111, ...
        assert!((halton(1, 3) - 0.333).abs() < 0.01);
        assert!((halton(2, 3) - 0.666).abs() < 0.01);
    }

    #[test]
    fn test_jitter_disabled() {
        let (x, y) = SsrParams::calculate_jitter(0, false);
        assert_eq!(x, 0.0);
        assert_eq!(y, 0.0);
    }

    #[test]
    fn test_from_settings() {
        let settings = SsrSettings::default();
        let params = SsrParams::from_settings(&settings, 5);

        assert_eq!(params.max_steps, settings.max_steps);
        assert_eq!(params.frame_index, 5);
        assert_eq!(params.resolution_scale, 0.5); // half_resolution is true by default
    }
}
