//! Cascade split calculation and light matrix computation for CSM.

use glam::{Mat4, Vec3, Vec4};

use serde::{Deserialize, Serialize};

/// Maximum number of shadow cascades supported.
pub const MAX_CASCADES: usize = 4;

/// Default cascade far distances in world units.
///
/// These values work well for typical game scenes:
/// - Cascade 0: 0-10m (highest detail, characters/objects)
/// - Cascade 1: 10-30m (medium detail, nearby environment)
/// - Cascade 2: 30-100m (lower detail, mid-range)
/// - Cascade 3: 100-500m (lowest detail, distant terrain)
pub const DEFAULT_CASCADE_DISTANCES: [f32; MAX_CASCADES] = [10.0, 30.0, 100.0, 500.0];

/// Distance from the camera at which the logarithmic split begins.
const MIN_SPLIT_START: f32 = 1.0;

/// Configuration for cascaded shadow maps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CsmConfig {
    /// Number of cascades to use (1-4).
    pub cascade_count: u32,
    /// Maximum shadow distance from camera.
    pub shadow_distance: f32,
    /// Split scheme blend factor (0.0 = linear, 1.0 = logarithmic).
    /// Default 0.5 provides a good balance.
    pub split_lambda: f32,
    /// Distance over which cascades blend (in world units).
    pub blend_distance: f32,
    /// Shadow map resolution per cascade.
    pub cascade_resolution: u32,
    /// Distance that surfaces are moved towards the light, in world units, so that
    /// they do not shadow themselves.
    pub depth_bias: f32,
    /// Steepest surface, as depth over width, that is still handled exactly. Steeper
    /// ones can shadow themselves.
    pub max_slope: f32,
    /// Enable cascade blending for smooth transitions.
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
            blend_distance: 5.0,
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
    pub fn disabled() -> Self {
        Self {
            cascade_count: 0,
            ..Default::default()
        }
    }

    /// Creates low-quality CSM settings.
    pub fn low() -> Self {
        Self {
            cascade_count: 1,
            shadow_distance: 50.0,
            cascade_resolution: 1024,
            blend_enabled: false,
            ..Default::default()
        }
    }

    /// Creates medium-quality CSM settings (default).
    pub fn medium() -> Self {
        Self {
            cascade_count: 2,
            shadow_distance: 100.0,
            cascade_resolution: 2048,
            ..Default::default()
        }
    }

    /// Creates high-quality CSM settings.
    pub fn high() -> Self {
        Self {
            cascade_count: 4,
            shadow_distance: 200.0,
            cascade_resolution: 2048,
            ..Default::default()
        }
    }

    /// Creates ultra-quality CSM settings.
    pub fn ultra() -> Self {
        Self {
            cascade_count: 4,
            shadow_distance: 500.0,
            cascade_resolution: 4096,
            pcf_kernel_size: 5,
            ..Default::default()
        }
    }

    /// Creates a configuration optimized for close-range detail.
    pub fn close_range() -> Self {
        Self {
            shadow_distance: 100.0,
            split_lambda: 0.7, // More logarithmic = more detail near camera
            ..Default::default()
        }
    }

    /// Creates a configuration for large outdoor scenes.
    pub fn outdoor() -> Self {
        Self {
            shadow_distance: 1000.0,
            split_lambda: 0.4, // More linear = better far coverage
            ..Default::default()
        }
    }
}

/// Data for a single shadow cascade.
#[derive(Debug, Clone, Copy)]
pub struct CascadeData {
    /// Light-space view-projection matrix for this cascade.
    pub view_proj: Mat4,
    /// Near plane distance (view-space depth).
    pub near: f32,
    /// Far plane distance (view-space depth).
    pub far: f32,
    /// Texel size for PCF filtering (1.0 / resolution).
    pub texel_size: f32,
    /// UV offset in the shadow atlas (0-1).
    pub atlas_offset: [f32; 2],
    /// UV scale in the shadow atlas (0-1).
    pub atlas_scale: f32,
    /// Size of a shadow texel in world units.
    pub world_texel_size: f32,
}

impl Default for CascadeData {
    fn default() -> Self {
        Self {
            view_proj: Mat4::IDENTITY,
            near: 0.0,
            far: 1.0,
            texel_size: 1.0 / 2048.0,
            atlas_offset: [0.0, 0.0],
            atlas_scale: 0.5,
            world_texel_size: 0.0,
        }
    }
}

/// Calculated cascade splits and light matrices.
#[derive(Debug, Clone)]
pub struct CascadeSplits {
    /// Configuration used for calculation.
    pub config: CsmConfig,
    /// Per-cascade data.
    pub cascades: [CascadeData; MAX_CASCADES],
    /// Split distances in view space (positive values away from camera).
    pub split_distances: [f32; MAX_CASCADES + 1],
}

impl CascadeSplits {
    /// Calculates cascade split distances using the practical split scheme.
    ///
    /// The practical split scheme blends logarithmic and linear splitting:
    /// - Logarithmic: More cascades near camera, ideal for perspective
    /// - Linear: Even distribution, better for very large distances
    ///
    /// The blend is controlled by `config.split_lambda`.
    pub fn calculate(config: &CsmConfig, camera_near: f32, camera_far: f32) -> Self {
        let mut splits = Self {
            config: *config,
            cascades: [CascadeData::default(); MAX_CASCADES],
            split_distances: [0.0; MAX_CASCADES + 1],
        };

        let cascade_count = config.cascade_count.min(MAX_CASCADES as u32);
        let shadow_distance = config.shadow_distance.min(camera_far);
        let lambda = config.split_lambda;

        // First split is always at camera near plane
        splits.split_distances[0] = camera_near;

        // Calculate remaining splits using practical split scheme
        for i in 1..=cascade_count as usize {
            let p = i as f32 / cascade_count as f32;

            // Logarithmic split (good for perspective, more detail near camera). It
            // does not begin at the near plane, which is much closer than anything
            // that is worth a shadow map of its own.
            let start = camera_near.max(MIN_SPLIT_START).min(shadow_distance);
            let log_split = start * (shadow_distance / start).powf(p);

            // Linear split (even distribution)
            let linear_split = camera_near + (shadow_distance - camera_near) * p;

            // Blend between logarithmic and linear
            splits.split_distances[i] = lambda * log_split + (1.0 - lambda) * linear_split;
        }

        // Set cascade near/far distances
        for i in 0..cascade_count as usize {
            splits.cascades[i].near = splits.split_distances[i];
            splits.cascades[i].far = splits.split_distances[i + 1];
            splits.cascades[i].texel_size = 1.0 / config.cascade_resolution as f32;

            // Calculate atlas UV offset/scale for 2x2 layout
            let x = (i % 2) as f32 * 0.5;
            let y = (i / 2) as f32 * 0.5;
            splits.cascades[i].atlas_offset = [x, y];
            splits.cascades[i].atlas_scale = 0.5;
        }

        splits
    }

    /// Calculates light-space view-projection matrices for each cascade.
    ///
    /// Each cascade's matrix is computed to tightly fit the corresponding
    /// portion of the camera frustum, maximizing shadow map utilization.
    ///
    /// # Arguments
    /// * `camera_view` - Camera's view matrix
    /// * `camera_proj` - Camera's projection matrix
    /// * `light_dir` - Normalized direction TO the light (opposite of light rays)
    pub fn calculate_light_matrices(
        &mut self,
        camera_view: Mat4,
        camera_proj: Mat4,
        camera_near: f32,
        camera_far: f32,
        light_dir: Vec3,
    ) {
        let inv_view = camera_view.inverse();
        let inv_proj = camera_proj.inverse();

        // A light that points straight up or down needs another up vector.
        let up = if light_dir.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let light_view = Mat4::look_to_rh(Vec3::ZERO, -light_dir, up);

        for i in 0..self.config.cascade_count as usize {
            let cascade = &mut self.cascades[i];
            let near = cascade.near;
            let far = cascade.far;

            // A sphere around the corners of this part of the view. It is measured
            // in view space, where the corners do not depend on the camera's place,
            // so its size is exactly the same in every frame.
            let corners = Self::get_frustum_corners(inv_proj, camera_near, camera_far, near, far);
            let view_center = corners.iter().sum::<Vec3>() / 8.0;
            let radius = corners
                .iter()
                .map(|corner| corner.distance(view_center))
                .fold(0.0, f32::max);
            let center = inv_view.transform_point3(view_center);

            // Leave a border for the edge filter and the offset along normals.
            let resolution = self.config.cascade_resolution as f32;
            let half_size = radius * (1.0 + 16.0 / resolution);
            let texel_size = 2.0 * half_size / resolution;

            // Move the map in whole texels, in a light space that is fixed in the
            // world. Every texel then covers the same spot from frame to frame,
            // which keeps shadow edges from crawling while the camera moves.
            let light_center = light_view.transform_point3(center);
            let x = (light_center.x / texel_size).round() * texel_size;
            let y = (light_center.y / texel_size).round() * texel_size;

            // Extend towards the light and away from it to catch shadow casters.
            let light_proj = Mat4::orthographic_rh(
                x - half_size,
                x + half_size,
                y - half_size,
                y + half_size,
                -light_center.z - radius - 100.0,
                -light_center.z + radius + 100.0,
            );

            // glam's projection already uses WebGPU's 0..1 depth range.
            cascade.view_proj = light_proj * light_view;
            cascade.world_texel_size = texel_size;
        }
    }

    /// Gets the 8 frustum corners in view space for a given near/far range.
    fn get_frustum_corners(
        inv_proj: Mat4,
        camera_near: f32,
        camera_far: f32,
        cascade_near: f32,
        cascade_far: f32,
    ) -> [Vec3; 8] {
        // NDC corners in WebGPU clip space (z = 0 to 1).
        let ndc_near = [
            Vec4::new(-1.0, -1.0, 0.0, 1.0), // Near bottom-left
            Vec4::new(1.0, -1.0, 0.0, 1.0),  // Near bottom-right
            Vec4::new(-1.0, 1.0, 0.0, 1.0),  // Near top-left
            Vec4::new(1.0, 1.0, 0.0, 1.0),   // Near top-right
        ];

        let ndc_far = [
            Vec4::new(-1.0, -1.0, 1.0, 1.0), // Far bottom-left
            Vec4::new(1.0, -1.0, 1.0, 1.0),  // Far bottom-right
            Vec4::new(-1.0, 1.0, 1.0, 1.0),  // Far top-left
            Vec4::new(1.0, 1.0, 1.0, 1.0),   // Far top-right
        ];

        let mut near_corners = [Vec3::ZERO; 4];
        let mut far_corners = [Vec3::ZERO; 4];

        for i in 0..4 {
            let near_view = inv_proj * ndc_near[i];
            let far_view = inv_proj * ndc_far[i];
            near_corners[i] = near_view.truncate() / near_view.w;
            far_corners[i] = far_view.truncate() / far_view.w;
        }

        let range = (camera_far - camera_near).max(0.0001);
        let t_near = (cascade_near - camera_near) / range;
        let t_far = (cascade_far - camera_near) / range;

        let mut corners = [Vec3::ZERO; 8];
        for i in 0..4 {
            corners[i] = near_corners[i] + (far_corners[i] - near_corners[i]) * t_near;
            corners[i + 4] = near_corners[i] + (far_corners[i] - near_corners[i]) * t_far;
        }

        corners
    }

    /// Returns the cascade index for a given view-space depth.
    pub fn get_cascade_index(&self, view_depth: f32) -> usize {
        for i in 0..self.config.cascade_count as usize {
            if view_depth < self.cascades[i].far {
                return i;
            }
        }
        (self.config.cascade_count - 1) as usize
    }

    /// Returns the blend factor between cascades (0 = current, 1 = next).
    pub fn get_cascade_blend(&self, view_depth: f32, cascade_idx: usize) -> f32 {
        if !self.config.blend_enabled || cascade_idx >= (self.config.cascade_count - 1) as usize {
            return 0.0;
        }

        let cascade_far = self.cascades[cascade_idx].far;
        let blend_start = cascade_far - self.config.blend_distance;

        if view_depth < blend_start {
            0.0
        } else {
            ((view_depth - blend_start) / self.config.blend_distance).clamp(0.0, 1.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = CsmConfig::default();
        assert_eq!(config.cascade_count, 4);
        assert_eq!(config.shadow_distance, 500.0);
        assert!((config.split_lambda - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_cascade_splits_calculation() {
        let config = CsmConfig::default();
        let splits = CascadeSplits::calculate(&config, 0.1, 1000.0);

        // First split should be at camera near
        assert!((splits.split_distances[0] - 0.1).abs() < 0.001);

        // Last split should be at shadow distance
        assert!((splits.split_distances[4] - 500.0).abs() < 1.0);

        // Splits should be monotonically increasing
        for i in 0..4 {
            assert!(splits.split_distances[i] < splits.split_distances[i + 1]);
        }
    }

    #[test]
    fn test_cascade_index_selection() {
        let config = CsmConfig {
            cascade_count: 4,
            shadow_distance: 100.0,
            split_lambda: 0.5,
            ..Default::default()
        };
        let splits = CascadeSplits::calculate(&config, 0.1, 1000.0);

        // Very close should be cascade 0
        assert_eq!(splits.get_cascade_index(1.0), 0);

        // Beyond shadow distance should be last cascade
        assert_eq!(splits.get_cascade_index(500.0), 3);
    }

    #[test]
    fn test_atlas_layout() {
        let config = CsmConfig::default();
        let splits = CascadeSplits::calculate(&config, 0.1, 1000.0);

        // Check 2x2 atlas layout
        assert_eq!(splits.cascades[0].atlas_offset, [0.0, 0.0]);
        assert_eq!(splits.cascades[1].atlas_offset, [0.5, 0.0]);
        assert_eq!(splits.cascades[2].atlas_offset, [0.0, 0.5]);
        assert_eq!(splits.cascades[3].atlas_offset, [0.5, 0.5]);

        for cascade in &splits.cascades[..4] {
            assert!((cascade.atlas_scale - 0.5).abs() < 0.001);
        }
    }

    /// Where a world point falls on a cascade's shadow map, in texels, and the
    /// size of a texel in the world.
    fn texel_position(eye: Vec3, yaw: f32, cascade: usize, point: Vec3) -> (glam::Vec2, f32) {
        let config = CsmConfig::high();
        let (near, far) = (0.1, 1000.0);
        let mut splits = CascadeSplits::calculate(&config, near, far);
        let rotation = glam::Quat::from_rotation_y(yaw);
        let view = Mat4::from_rotation_translation(rotation, eye).inverse();
        let proj = Mat4::perspective_rh(1.0, 16.0 / 9.0, near, far);
        let light = Vec3::new(0.5, 1.0, 0.3).normalize();
        splits.calculate_light_matrices(view, proj, near, far, light);
        let cascade = &splits.cascades[cascade];
        let ndc = cascade.view_proj.project_point3(point);
        let texels = (ndc.truncate() * 0.5 + 0.5) * config.cascade_resolution as f32;
        (texels, cascade.world_texel_size)
    }

    // REQ-RND-006
    #[test]
    fn shadow_texels_stay_fixed_in_the_world() {
        // If a point keeps its place inside a texel, shadow edges do not crawl
        // while the camera moves or turns.
        let point = Vec3::new(1.0, 0.0, -3.0);
        for cascade in 0..3 {
            let (reference, size) = texel_position(Vec3::Y * 2.0, 0.0, cascade, point);
            for step in 1..20 {
                let eye = Vec3::new(0.013 * step as f32, 2.0, 0.007 * step as f32);
                let (moved, moved_size) = texel_position(eye, 0.01 * step as f32, cascade, point);
                let shift = moved - reference;
                let error = (shift - shift.round()).abs().max_element();
                assert!(
                    error < 0.05,
                    "cascade {cascade}, step {step}: {error} texels"
                );
                assert_eq!(size, moved_size, "cascade {cascade} changed its size");
            }
        }
    }
}
