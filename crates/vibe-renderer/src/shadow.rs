//! Shadow mapping infrastructure for the Vibe renderer.
//!
//! This module provides shadow map creation, management, and rendering utilities
//! for implementing real-time shadows in 3D scenes.
//!
//! # Overview
//!
//! Shadow mapping works by rendering the scene from the light's perspective into
//! a depth texture (the shadow map), then using that texture during the main
//! render pass to determine which fragments are in shadow.
//!
//! # Types
//!
//! - [`ShadowMap`] - A single shadow map with texture, view, and sampler
//! - [`ShadowMapArray`] - Multiple shadow maps for cascaded shadow mapping (CSM)
//! - [`ShadowPassDescriptor`] - Configuration for a shadow render pass
//! - [`ShadowPipeline`] - Render pipeline for the shadow depth pass
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::shadow::{ShadowMap, ShadowPipeline, create_shadow_map};
//!
//! // Create a 2048x2048 shadow map
//! let shadow_map = create_shadow_map(&device, 2048);
//!
//! // Create the shadow pipeline
//! let shadow_pipeline = ShadowPipeline::new(&device);
//!
//! // Use the shadow map in a render pass...
//! ```

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, CompareFunction, Device, FilterMode, MipmapFilterMode,
    RenderPipeline, Sampler, SamplerDescriptor, Texture, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
};

use crate::{light::DirectionalLight, shader, vertex::Vertex};

/// Default shadow map size (2048x2048).
pub const DEFAULT_SHADOW_MAP_SIZE: u32 = 2048;

/// Depth texture format used for shadow maps.
pub const SHADOW_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;
/// Converts OpenGL clip space (-1..1 Z) to WebGPU clip space (0..1 Z).
pub const OPENGL_TO_WGPU_MATRIX: Mat4 = Mat4::from_cols_array_2d(&[
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.5, 0.0],
    [0.0, 0.0, 0.5, 1.0],
]);

/// PCF (Percentage-Closer Filtering) quality preset for shadow softness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PcfQuality {
    /// No filtering - hard shadows (fastest)
    Hard,
    /// 3x3 PCF kernel - slightly soft shadows
    Low,
    /// 5x5 PCF kernel - medium soft shadows (default)
    #[default]
    Medium,
    /// 7x7 PCF kernel - very soft shadows (slowest)
    High,
}

impl PcfQuality {
    /// Returns the kernel size for this PCF quality level.
    #[must_use]
    pub fn kernel_size(&self) -> u32 {
        match self {
            PcfQuality::Hard => 1,
            PcfQuality::Low => 3,
            PcfQuality::Medium => 5,
            PcfQuality::High => 7,
        }
    }
}

/// A shadow map containing a depth texture for shadow calculations.
///
/// Shadow maps store depth information from the light's perspective, which is
/// then used during the main render pass to determine whether fragments are
/// in shadow.
///
/// The sampler uses a comparison function for hardware-accelerated PCF
/// (Percentage-Closer Filtering) shadow sampling.
#[derive(Debug)]
pub struct ShadowMap {
    /// The depth texture storing shadow information.
    pub texture: Texture,
    /// View into the shadow map texture.
    pub view: TextureView,
    /// Comparison sampler for PCF shadow sampling.
    pub sampler: Sampler,
    /// Size of the shadow map (width and height are equal).
    pub size: u32,
    /// The light's view-projection matrix used to render this shadow map.
    pub light_view_proj: Mat4,
}

impl ShadowMap {
    /// Creates a new shadow map with the specified size.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device to create resources on
    /// * `size` - The width and height of the shadow map in pixels
    ///
    /// # Example
    ///
    /// ```ignore
    /// let shadow_map = ShadowMap::new(&device, 2048);
    /// ```
    #[must_use]
    pub fn new(device: &Device, size: u32) -> Self {
        let texture = create_shadow_texture(device, size);
        let view = texture.create_view(&TextureViewDescriptor::default());
        let sampler = create_shadow_sampler(device);

        Self {
            texture,
            view,
            sampler,
            size,
            light_view_proj: Mat4::IDENTITY,
        }
    }

    /// Updates the light view-projection matrix for this shadow map.
    ///
    /// This matrix transforms world-space positions into the light's clip space,
    /// which is used both for rendering the shadow map and for sampling it.
    pub fn set_light_view_proj(&mut self, view_proj: Mat4) {
        self.light_view_proj = view_proj;
    }
}

/// An array of shadow maps for cascaded shadow mapping (CSM).
///
/// Cascaded Shadow Maps divide the view frustum into multiple sections (cascades),
/// each with its own shadow map. This provides high-quality shadows near the camera
/// while still covering distant areas.
///
/// # Example
///
/// ```ignore
/// // Create 4 cascades with default split distribution
/// let cascade_splits = vec![0.05, 0.15, 0.5, 1.0];
/// let shadow_array = ShadowMapArray::new(&device, 2048, cascade_splits);
/// ```
#[derive(Debug)]
pub struct ShadowMapArray {
    /// Individual shadow maps for each cascade.
    pub cascades: Vec<ShadowMap>,
    /// Normalized depth splits for each cascade (0.0 to 1.0).
    /// Each value represents the far plane of that cascade as a fraction
    /// of the total shadow distance.
    pub cascade_splits: Vec<f32>,
}

impl ShadowMapArray {
    /// Creates a new cascaded shadow map array.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device to create resources on
    /// * `size` - The size of each cascade's shadow map
    /// * `cascade_splits` - Normalized split distances for each cascade
    ///
    /// # Example
    ///
    /// ```ignore
    /// // Create CSM with 4 cascades
    /// let splits = vec![0.05, 0.15, 0.5, 1.0];
    /// let csm = ShadowMapArray::new(&device, 2048, splits);
    /// ```
    #[must_use]
    pub fn new(device: &Device, size: u32, cascade_splits: Vec<f32>) -> Self {
        let cascades = cascade_splits
            .iter()
            .map(|_| ShadowMap::new(device, size))
            .collect();

        Self {
            cascades,
            cascade_splits,
        }
    }

    /// Returns the number of cascades in this shadow map array.
    #[must_use]
    pub fn cascade_count(&self) -> usize {
        self.cascades.len()
    }

    /// Creates a default CSM setup with 4 cascades.
    ///
    /// Uses a practical split distribution that balances shadow quality
    /// between near and far regions.
    #[must_use]
    pub fn default_cascades(device: &Device, size: u32) -> Self {
        // Practical CSM split values for most scenes
        let cascade_splits = vec![0.05, 0.15, 0.5, 1.0];
        Self::new(device, size, cascade_splits)
    }
}

/// Descriptor for configuring a shadow render pass.
///
/// Contains all the information needed to set up a shadow map render pass,
/// including the target shadow map and the light's transformation.
#[derive(Debug)]
pub struct ShadowPassDescriptor<'a> {
    /// Reference to the shadow map to render into.
    pub shadow_map: &'a ShadowMap,
    /// The light's view-projection matrix for this pass.
    pub light_view_proj: Mat4,
}

impl<'a> ShadowPassDescriptor<'a> {
    /// Creates a new shadow pass descriptor.
    ///
    /// # Arguments
    ///
    /// * `shadow_map` - The shadow map to render into
    /// * `light_view_proj` - The light's view-projection matrix
    #[must_use]
    pub fn new(shadow_map: &'a ShadowMap, light_view_proj: Mat4) -> Self {
        Self {
            shadow_map,
            light_view_proj,
        }
    }
}

/// Render pipeline for shadow map generation.
///
/// This pipeline renders the scene from the light's perspective into a depth-only
/// texture. It uses a simplified shader that only outputs depth, with no color
/// attachment.
///
/// # Usage
///
/// ```ignore
/// let shadow_pipeline = ShadowPipeline::new(&device);
///
/// // Create bind groups for model transforms
/// let model_bind_group = shadow_pipeline.create_model_bind_group(&device, &model_buffer);
///
/// // Use in a render pass
/// render_pass.set_pipeline(&shadow_pipeline.pipeline);
/// render_pass.set_bind_group(0, &light_bind_group, &[]);
/// render_pass.set_bind_group(1, &model_bind_group, &[]);
/// // Draw calls...
/// ```
pub struct ShadowPipeline {
    /// The wgpu render pipeline for shadow passes.
    pub pipeline: RenderPipeline,
    /// Bind group layout for model transformation (group 1).
    pub model_bind_group_layout: BindGroupLayout,
    /// Bind group layout for light view-projection matrix (group 0).
    pub light_bind_group_layout: BindGroupLayout,
}

impl ShadowPipeline {
    /// Creates a new shadow rendering pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device to create the pipeline on
    #[must_use]
    pub fn new(device: &Device) -> Self {
        // Create bind group layout for light uniform (group 0)
        // Contains the light's view-projection matrix
        let light_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Shadow Light Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create bind group layout for model uniform (group 1)
        // Contains the model transformation matrix
        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Shadow Model Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Pipeline Layout"),
            bind_group_layouts: &[
                Some(&light_bind_group_layout),
                Some(&model_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Load shadow shader
        let shader_module = shader::create_shader_module(device, SHADOW_SHADER, "Shadow Shader");

        // Create depth-only render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[Some(Vertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            // No fragment shader for depth-only pass (optional optimization)
            // We include a minimal fragment shader for compatibility
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[], // No color targets
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                // Avoid culling until winding consistency is verified across refactors.
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                // Depth bias to reduce shadow acne
                bias: wgpu::DepthBiasState {
                    constant: 2,      // Constant depth bias
                    slope_scale: 2.0, // Slope-scaled bias
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            model_bind_group_layout,
            light_bind_group_layout,
        }
    }

    /// Creates a bind group for the light's view-projection matrix.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `buffer` - Buffer containing the light view-projection matrix (Mat4)
    #[must_use]
    pub fn create_light_bind_group(&self, device: &Device, buffer: &wgpu::Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Light Bind Group"),
            layout: &self.light_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// Creates a bind group for a model's transformation matrix.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `buffer` - Buffer containing the model matrix (Mat4)
    #[must_use]
    pub fn create_model_bind_group(&self, device: &Device, buffer: &wgpu::Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Model Bind Group"),
            layout: &self.model_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }
}

/// Re-export shadow shader source from shader module.
pub use crate::shader::SHADOW_SHADER;

/// Creates a shadow map depth texture.
///
/// # Arguments
///
/// * `device` - The wgpu device
/// * `size` - The width and height of the texture
///
/// # Returns
///
/// A depth texture configured for shadow mapping.
#[must_use]
pub fn create_shadow_texture(device: &Device, size: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("Shadow Map Texture"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: SHADOW_DEPTH_FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// Creates a shadow map with the specified size.
///
/// This is a convenience function that creates a complete [`ShadowMap`]
/// with texture, view, and comparison sampler.
///
/// # Arguments
///
/// * `device` - The wgpu device
/// * `size` - The width and height of the shadow map
///
/// # Returns
///
/// A configured [`ShadowMap`] ready for use.
///
/// # Example
///
/// ```ignore
/// let shadow_map = create_shadow_map(&device, 2048);
/// ```
#[must_use]
pub fn create_shadow_map(device: &Device, size: u32) -> ShadowMap {
    ShadowMap::new(device, size)
}

/// Creates a comparison sampler for PCF shadow sampling.
///
/// The sampler uses `CompareFunction::LessEqual` for hardware-accelerated
/// shadow comparison, enabling smooth PCF filtering when sampling the shadow map.
///
/// # Arguments
///
/// * `device` - The wgpu device
///
/// # Returns
///
/// A sampler configured for shadow map comparison sampling.
#[must_use]
pub fn create_shadow_sampler(device: &Device) -> Sampler {
    device.create_sampler(&SamplerDescriptor {
        label: Some("Shadow Map Sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Nearest,
        lod_min_clamp: 0.0,
        lod_max_clamp: 100.0,
        // Comparison function for shadow mapping
        compare: Some(CompareFunction::LessEqual),
        anisotropy_clamp: 1,
        border_color: None,
    })
}

/// Frustum corners representation for shadow calculations.
#[derive(Debug, Clone, Copy)]
pub struct FrustumCorners {
    /// Near plane corners (bottom-left, bottom-right, top-right, top-left).
    pub near: [Vec3; 4],
    /// Far plane corners (bottom-left, bottom-right, top-right, top-left).
    pub far: [Vec3; 4],
}

impl FrustumCorners {
    /// Returns all 8 corners as an array.
    #[must_use]
    pub fn as_array(&self) -> [Vec3; 8] {
        [
            self.near[0],
            self.near[1],
            self.near[2],
            self.near[3],
            self.far[0],
            self.far[1],
            self.far[2],
            self.far[3],
        ]
    }

    /// Computes the center of the frustum.
    #[must_use]
    pub fn center(&self) -> Vec3 {
        let corners = self.as_array();
        corners.iter().fold(Vec3::ZERO, |acc, &c| acc + c) / 8.0
    }
}

/// Calculates the light's view-projection matrix for shadow mapping.
///
/// This function computes an orthographic projection matrix that tightly
/// fits the camera's view frustum, ensuring optimal shadow map utilization.
///
/// # Arguments
///
/// * `light` - The directional light casting shadows
/// * `frustum_corners` - The camera frustum corners in world space
///
/// # Returns
///
/// A combined view-projection matrix from the light's perspective.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::{DirectionalLight, shadow::calculate_light_view_proj};
/// use glam::Vec3;
///
/// let sun = DirectionalLight::new(Vec3::new(-0.5, -1.0, -0.3), Vec3::ONE);
/// let frustum = calculate_frustum_corners(&camera, &transform);
/// let light_vp = calculate_light_view_proj(&sun, &frustum);
/// ```
#[must_use]
pub fn calculate_light_view_proj(
    light: &DirectionalLight,
    frustum_corners: &FrustumCorners,
) -> Mat4 {
    // Calculate frustum center
    let center = frustum_corners.center();

    // Calculate light view matrix
    // The light "looks at" the frustum center from a position along its direction
    let light_dir = light.direction.normalize_or_zero();

    // Use a large distance to ensure the light is outside the frustum
    let corners = frustum_corners.as_array();
    let max_distance = corners
        .iter()
        .map(|c| (*c - center).length())
        .fold(0.0_f32, f32::max);

    let light_pos = center - light_dir * max_distance * 2.0;

    // Calculate up vector (avoid parallel with light direction)
    let up = if light_dir.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };

    let light_view = Mat4::look_at_rh(light_pos, center, up);

    // Transform frustum corners to light space
    let light_space_corners: Vec<Vec3> = corners
        .iter()
        .map(|c| light_view.transform_point3(*c))
        .collect();

    // Find bounding box in light space
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);

    for corner in &light_space_corners {
        min = min.min(*corner);
        max = max.max(*corner);
    }

    // Add some padding to avoid edge artifacts
    let padding = 1.0;
    min -= Vec3::splat(padding);
    max += Vec3::splat(padding);

    // Create orthographic projection
    // In light view space (looking down -Z), objects have negative Z values
    // min.z is most negative (furthest from light), max.z is least negative (closest)
    // orthographic_rh expects: near < far, both positive
    // near = distance to closest objects = -max.z
    // far = distance to furthest objects = -min.z
    let near = (-max.z - padding).max(0.1); // Ensure positive, minimum 0.1
    let far = (-min.z + padding).max(near + 0.1); // Ensure far > near

    let light_proj = Mat4::orthographic_rh(min.x, max.x, min.y, max.y, near, far);
    let light_proj = OPENGL_TO_WGPU_MATRIX * light_proj;

    // Return combined view-projection matrix
    light_proj * light_view
}

/// Light uniform data for the shadow pass.
///
/// This struct matches the layout expected by the shadow shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShadowLightUniform {
    /// Light's view-projection matrix.
    pub light_view_proj: [[f32; 4]; 4],
}

impl ShadowLightUniform {
    /// Creates a new light uniform with the given view-projection matrix.
    #[must_use]
    pub fn new(light_view_proj: Mat4) -> Self {
        Self {
            light_view_proj: light_view_proj.to_cols_array_2d(),
        }
    }
}

impl Default for ShadowLightUniform {
    fn default() -> Self {
        Self {
            light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

/// Model uniform data for the shadow pass.
///
/// Contains only the model matrix, as the shadow pass doesn't need material data.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShadowModelUniform {
    /// Model transformation matrix.
    pub model: [[f32; 4]; 4],
}

impl ShadowModelUniform {
    /// Creates a new model uniform with the given model matrix.
    #[must_use]
    pub fn new(model: Mat4) -> Self {
        Self {
            model: model.to_cols_array_2d(),
        }
    }
}

impl Default for ShadowModelUniform {
    fn default() -> Self {
        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frustum_corners_center() {
        let frustum = FrustumCorners {
            near: [
                Vec3::new(-1.0, -1.0, -1.0),
                Vec3::new(1.0, -1.0, -1.0),
                Vec3::new(1.0, 1.0, -1.0),
                Vec3::new(-1.0, 1.0, -1.0),
            ],
            far: [
                Vec3::new(-2.0, -2.0, -10.0),
                Vec3::new(2.0, -2.0, -10.0),
                Vec3::new(2.0, 2.0, -10.0),
                Vec3::new(-2.0, 2.0, -10.0),
            ],
        };

        let center = frustum.center();
        // Center should be at the average of all corners
        assert!((center.x - 0.0).abs() < 0.001);
        assert!((center.y - 0.0).abs() < 0.001);
        assert!((center.z - (-5.5)).abs() < 0.001);
    }

    #[test]
    fn test_shadow_light_uniform_creation() {
        let view_proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 1.0, 0.1, 100.0);
        let uniform = ShadowLightUniform::new(view_proj);

        // Verify the matrix is stored correctly
        let stored = Mat4::from_cols_array_2d(&uniform.light_view_proj);
        assert_eq!(stored, view_proj);
    }

    #[test]
    fn test_shadow_model_uniform_creation() {
        let model = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let uniform = ShadowModelUniform::new(model);

        let stored = Mat4::from_cols_array_2d(&uniform.model);
        assert_eq!(stored, model);
    }

    #[test]
    fn test_frustum_corners_as_array() {
        let frustum = FrustumCorners {
            near: [Vec3::ZERO; 4],
            far: [Vec3::ONE; 4],
        };

        let array = frustum.as_array();
        assert_eq!(array.len(), 8);
        assert_eq!(array[0], Vec3::ZERO);
        assert_eq!(array[4], Vec3::ONE);
    }
}
