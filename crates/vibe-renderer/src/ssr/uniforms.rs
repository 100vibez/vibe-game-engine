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
    /// Not 0 in a frame where level water has marked its pixels.
    pub has_marks: u32,

    /// Which pixel of a block is traced, when there is one ray for several.
    pub traced_pixel: [u32; 2],
    /// Padding for 16-byte alignment.
    pub _padding_2: [u32; 2],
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
            has_marks: 0,
            traced_pixel: [0, 0],
            _padding_2: [0, 0],
        }
    }
}

impl SsrParams {
    /// Creates SSR params from settings, for a frame of a picture with or without temporal
    /// anti-aliasing.
    pub fn from_settings(settings: &SsrSettings, frame_index: u64, has_history: bool) -> Self {
        Self {
            max_distance: settings.max_distance,
            thickness: settings.thickness,
            max_steps: settings.max_steps,
            refinement_steps: settings.refinement_steps,
            roughness_threshold: settings.roughness_threshold,
            edge_fade_distance: settings.edge_fade_distance,
            intensity: settings.intensity,
            has_marks: 0,
            traced_pixel: traced_pixel(settings, frame_index, has_history),
            _padding_2: [0, 0],
        }
    }
}

/// Which pixel of a block of 2x2 gets the ray.
///
/// With temporal anti-aliasing, each gets it in turn, and the frames together have a ray for
/// every pixel. Without, a change would be seen as flicker.
fn traced_pixel(settings: &SsrSettings, frame_index: u64, has_history: bool) -> [u32; 2] {
    if !(settings.half_resolution && settings.jitter_enabled && has_history) {
        return [0, 0];
    }
    // Another order after each 16 frames, so that a pixel does not always have its turn at
    // the same places of the camera.
    match (frame_index + frame_index / 16) % 4 {
        0 => [0, 0],
        1 => [1, 1],
        2 => [1, 0],
        _ => [0, 1],
    }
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
    /// Camera position in world space (xyz) and near plane (w).
    pub camera_position: [f32; 4],
    /// Far plane distance (x), remaining components unused.
    pub far_and_pad: [f32; 4],
}

impl Default for SsrCameraParams {
    fn default() -> Self {
        Self {
            view: [[0.0; 4]; 4],
            projection: [[0.0; 4]; 4],
            inv_projection: [[0.0; 4]; 4],
            camera_position: [0.0, 0.0, 0.0, 0.1],
            far_and_pad: [1000.0, 0.0, 0.0, 0.0],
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
        // 3 mat4x4 (192) + vec4 (16) + vec4 (16) = 224 bytes
        assert_eq!(std::mem::size_of::<SsrCameraParams>(), 224);
    }

    #[test]
    fn test_from_settings() {
        let settings = SsrSettings::default();
        let params = SsrParams::from_settings(&settings, 5, true);
        assert_eq!(params.max_steps, settings.max_steps);
    }

    #[test]
    fn each_pixel_of_a_block_has_its_turn_when_frames_are_mixed() {
        let settings = SsrSettings::default();
        let turns = |settings: &SsrSettings, has_history| {
            (0..16)
                .map(|frame| SsrParams::from_settings(settings, frame, has_history).traced_pixel)
                .fold([[0; 2]; 2], |mut count, [x, y]| {
                    count[y as usize][x as usize] += 1;
                    count
                })
        };
        assert_eq!(turns(&settings, true), [[4, 4], [4, 4]]);
        assert_eq!(turns(&settings, false), [[16, 0], [0, 0]]);
        assert_eq!(turns(&SsrSettings::ultra(), true), [[16, 0], [0, 0]]);
    }
}
