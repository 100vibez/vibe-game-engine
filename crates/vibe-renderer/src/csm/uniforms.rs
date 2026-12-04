//! GPU uniform structures for Cascaded Shadow Maps.
//!
//! These structures are designed to match WGSL layout requirements
//! with proper alignment and padding.

use bytemuck::{Pod, Zeroable};

use super::cascade::{CascadeData, CascadeSplits, MAX_CASCADES};

/// GPU-compatible data for a single cascade.
///
/// Size: 96 bytes (aligned to 16 bytes)
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CsmCascadeUniform {
    /// Light-space view-projection matrix.
    pub light_view_proj: [[f32; 4]; 4],
    /// Split depth in view space (far plane of this cascade).
    pub split_depth: f32,
    /// Texel size for PCF (1.0 / resolution).
    pub texel_size: f32,
    /// UV offset in atlas (x, y).
    pub atlas_offset: [f32; 2],
    /// UV scale in atlas.
    pub atlas_scale: f32,
    /// Blend threshold distance.
    pub blend_threshold: f32,
    /// Largest change of the depth per texel.
    pub max_slope: f32,
    /// Depth that a surface is moved towards the light.
    pub depth_bias: f32,
}

impl Default for CsmCascadeUniform {
    fn default() -> Self {
        Self {
            light_view_proj: [[0.0; 4]; 4],
            split_depth: 1.0,
            texel_size: 1.0 / 2048.0,
            atlas_offset: [0.0, 0.0],
            atlas_scale: 0.5,
            blend_threshold: 5.0,
            max_slope: 0.0,
            depth_bias: 0.0,
        }
    }
}

impl From<&CascadeData> for CsmCascadeUniform {
    fn from(cascade: &CascadeData) -> Self {
        Self {
            light_view_proj: cascade.view_proj.to_cols_array_2d(),
            split_depth: cascade.far,
            texel_size: cascade.texel_size,
            atlas_offset: cascade.atlas_offset,
            atlas_scale: cascade.atlas_scale,
            blend_threshold: 5.0, // Default blend distance
            max_slope: 0.0,
            depth_bias: 0.0,
        }
    }
}

/// GPU uniform buffer for CSM system.
///
/// Size: 400 bytes (4 cascades * 96 + 16 bytes header)
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CsmUniform {
    /// Per-cascade data (up to 4 cascades).
    pub cascades: [CsmCascadeUniform; MAX_CASCADES],
    /// Number of active cascades.
    pub cascade_count: u32,
    /// Global shadow bias.
    pub shadow_bias: f32,
    /// PCF kernel size (1 = hard, 3 = 3x3, 5 = 5x5).
    pub pcf_kernel_size: u32,
    /// Enable cascade blending (0 = off, 1 = on).
    pub blend_enabled: u32,
}

impl Default for CsmUniform {
    fn default() -> Self {
        Self {
            cascades: [CsmCascadeUniform::default(); MAX_CASCADES],
            cascade_count: 4,
            shadow_bias: 0.001,
            pcf_kernel_size: 3,
            blend_enabled: 1,
        }
    }
}

impl CsmUniform {
    /// Creates a disabled CSM uniform (no active cascades).
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            cascades: [CsmCascadeUniform::default(); MAX_CASCADES],
            cascade_count: 0,
            shadow_bias: 0.0,
            pcf_kernel_size: 1,
            blend_enabled: 0,
        }
    }

    /// Creates a CSM uniform from calculated cascade splits.
    pub fn from_splits(splits: &CascadeSplits) -> Self {
        let mut uniform = Self {
            cascade_count: splits.config.cascade_count,
            shadow_bias: splits.config.depth_bias,
            pcf_kernel_size: splits.config.pcf_kernel_size,
            blend_enabled: if splits.config.blend_enabled { 1 } else { 0 },
            ..Default::default()
        };

        for (i, cascade) in splits.cascades.iter().enumerate() {
            if i < splits.config.cascade_count as usize {
                uniform.cascades[i] = CsmCascadeUniform::from(cascade);
                uniform.cascades[i].blend_threshold = splits.config.blend_distance;
                // Depths in the map are parts of its whole range.
                let depth_per_unit = cascade.view_proj.row(2).truncate().length();
                uniform.cascades[i].max_slope =
                    splits.config.max_slope * cascade.world_texel_size * depth_per_unit;
                uniform.cascades[i].depth_bias = splits.config.depth_bias * depth_per_unit;
            }
        }

        uniform
    }
}

/// Parameters for CSM quality settings.
#[derive(Debug, Clone, Copy)]
pub struct CsmParams {
    /// Shadow map resolution per cascade.
    pub resolution: u32,
    /// PCF quality (1 = hard, 3 = soft, 5 = very soft).
    pub pcf_quality: u32,
    /// Enable cascade blending.
    pub blend_enabled: bool,
    /// Depth bias multiplier.
    pub bias_scale: f32,
}

impl Default for CsmParams {
    fn default() -> Self {
        Self {
            resolution: 2048,
            pcf_quality: 3,
            blend_enabled: true,
            bias_scale: 1.0,
        }
    }
}

impl CsmParams {
    /// Low quality settings for performance.
    pub fn low() -> Self {
        Self {
            resolution: 1024,
            pcf_quality: 1,
            blend_enabled: false,
            bias_scale: 1.5,
        }
    }

    /// Medium quality settings (default).
    pub fn medium() -> Self {
        Self::default()
    }

    /// High quality settings.
    pub fn high() -> Self {
        Self {
            resolution: 2048,
            pcf_quality: 5,
            blend_enabled: true,
            bias_scale: 1.0,
        }
    }

    /// Ultra quality settings.
    pub fn ultra() -> Self {
        Self {
            resolution: 4096,
            pcf_quality: 5,
            blend_enabled: true,
            bias_scale: 0.8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csm_cascade_uniform_size() {
        // 64 bytes for mat4x4 + 32 bytes for other fields = 96 bytes
        assert_eq!(std::mem::size_of::<CsmCascadeUniform>(), 96);
    }

    #[test]
    fn test_csm_uniform_size() {
        // 4 cascades * 96 bytes + 16 bytes header = 400 bytes
        assert_eq!(std::mem::size_of::<CsmUniform>(), 400);
    }

    #[test]
    fn test_csm_uniform_alignment() {
        // Ensure proper alignment for GPU
        assert_eq!(std::mem::align_of::<CsmUniform>(), 4);
    }

    #[test]
    fn test_from_splits() {
        use super::super::cascade::CsmConfig;

        let config = CsmConfig::default();
        let splits = CascadeSplits::calculate(&config, 0.1, 1000.0);
        let uniform = CsmUniform::from_splits(&splits);

        assert_eq!(uniform.cascade_count, 4);
        assert_eq!(uniform.blend_enabled, 1);
        assert!(uniform.shadow_bias > 0.0);
    }
}
