//! The cascades as shaders read them.

use bytemuck::{Pod, Zeroable};

use super::{Cascade, CsmConfig, MAX_CASCADES};

/// One cascade.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct CsmCascadeUniform {
    /// From the world to the shadow map.
    pub light_view_proj: [[f32; 4]; 4],
    /// Distance from the camera that the cascade reaches.
    pub reach: f32,
    /// Size of a texel, as a part of the map.
    pub texel_size: f32,
    /// Largest change of the depth per texel.
    pub max_slope: f32,
    /// Depth that a surface is moved towards the light.
    pub depth_bias: f32,
}

/// All cascades.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct CsmUniform {
    pub cascades: [CsmCascadeUniform; MAX_CASCADES],
    /// Number of cascades in use. 0 means that there are no shadows.
    pub cascade_count: u32,
    /// Width of the filter in texels (1, 3 or 5), where `edge_taps` is 0.
    pub pcf_kernel_size: u32,
    /// Whether neighbouring cascades are mixed.
    pub blend_enabled: u32,
    /// Reads for an edge as wide as the sun makes it, or 0 for the filter above.
    pub edge_taps: u32,
    /// How far the reads for such an edge are turned in this frame, in turns, before each pixel
    /// adds its own. Below 0, every pixel has the same reads.
    pub edge_turn: f32,
    pub _padding: [u32; 3],
}

impl CsmUniform {
    /// No shadows.
    #[must_use]
    pub fn disabled() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn new(config: &CsmConfig, cascades: &[Cascade]) -> Self {
        let mut uniform = Self {
            cascade_count: cascades.len().min(MAX_CASCADES) as u32,
            pcf_kernel_size: config.pcf_kernel_size,
            blend_enabled: u32::from(config.blend_enabled),
            edge_taps: config.edge_taps,
            edge_turn: -1.0,
            ..Default::default()
        };
        for (target, cascade) in uniform.cascades.iter_mut().zip(cascades) {
            // Depths in the map are parts of its whole range.
            let depth_per_unit = cascade.view_proj.row(2).truncate().length();
            *target = CsmCascadeUniform {
                light_view_proj: cascade.view_proj.to_cols_array_2d(),
                reach: cascade.reach,
                texel_size: 1.0 / config.cascade_resolution as f32,
                max_slope: config.max_slope * cascade.texel * depth_per_unit,
                depth_bias: config.depth_bias * depth_per_unit,
            };
        }
        uniform
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn sizes_match_the_shaders() {
        assert_eq!(std::mem::size_of::<CsmCascadeUniform>(), 80);
        assert_eq!(std::mem::size_of::<CsmUniform>(), 352);
    }

    #[test]
    fn biases_are_in_the_depth_of_each_map() {
        let config = CsmConfig::high();
        let cascade = Cascade::new(Vec3::ZERO, 10.0, Vec3::Y, config.cascade_resolution);
        let uniform = CsmUniform::new(&config, &[cascade]);
        assert_eq!(uniform.cascade_count, 1);
        let depth = |y: f32| cascade.view_proj.project_point3(Vec3::Y * y).z;
        let expected = depth(0.0) - depth(config.depth_bias);
        assert!((uniform.cascades[0].depth_bias - expected).abs() < 1e-6);
    }
}
