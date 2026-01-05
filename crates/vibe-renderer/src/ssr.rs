//! Screen-Space Reflections (SSR) implementation for Vibe.
//!
//! This module provides screen-space reflections using linear ray marching
//! in screen space. SSR complements the existing IBL system by providing
//! dynamic reflections of objects in the scene.
//!
//! # Algorithm Overview
//!
//! 1. **Ray Origin**: Reconstruct world position from depth buffer
//! 2. **Ray Direction**: Calculate reflection vector from surface normal
//! 3. **Ray Marching**: March ray in world space, project to screen each step
//! 4. **Hit Detection**: Test depth intersection with thickness threshold
//! 5. **Confidence**: Calculate confidence based on edge fade, distance fade
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{SsrPipeline, SsrSettings};
//!
//! // Create SSR pipeline with default settings
//! let settings = SsrSettings::default();
//! let ssr = SsrPipeline::new(&device, &queue, width, height, &settings);
//!
//! // Each frame:
//! let ssr_view = ssr.render(
//!     &device, &mut encoder, &queue,
//!     &hdr_color_view, &depth_view, &normal_view, &camera_buffer
//! );
//! // Use ssr_view for blending with IBL in PBR shader
//! ```
//!
//! # Pipeline Flow
//!
//! SSR operates in HDR space:
//! ```text
//! HDR Scene -> SSR Trace -> SSR Resolve -> TAA -> Bloom -> Tonemapping -> Output
//! ```
//!
//! # References
//!
//! - [Screen Space Reflection - ZZNEWCLEAR13](https://zznewclear13.github.io/posts/screen-space-reflection-en/)
//! - [AMD FidelityFX SSSR](https://gpuopen.com/fidelityfx-sssr/)

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, CommandEncoder, Device, Queue, Sampler,
    Texture, TextureFormat, TextureUsages, TextureView,
};

use crate::shader;

/// Embedded SSR shader source.
pub const SSR_SHADER: &str = include_str!("shaders/ssr.wgsl");

// =============================================================================
// SSR Default Parameters
// =============================================================================

/// Default maximum ray march steps (higher = smoother but slower).
pub const DEFAULT_MAX_STEPS: u32 = 512;

/// Default maximum ray distance in view-space units.
pub const DEFAULT_MAX_DISTANCE: f32 = 100.0;

/// Default initial stride for view-space marching (smaller = more precise).
pub const DEFAULT_STRIDE: f32 = 0.1;

/// Default stride multiplier (>1.0 accelerates distant rays).
pub const DEFAULT_STRIDE_MULTIPLIER: f32 = 1.02;

/// Default thickness for depth intersection test.
pub const DEFAULT_THICKNESS: f32 = 0.5;

/// Default bias to offset ray origin along normal.
pub const DEFAULT_RAY_BIAS: f32 = 0.02;

/// Default number of binary search refinement steps (more = precise hit location).
pub const DEFAULT_BINARY_SEARCH_STEPS: u32 = 8;

/// Default screen edge fade start (0.0 = center, 1.0 = edge).
pub const DEFAULT_EDGE_FADE_START: f32 = 0.8;

/// Default screen edge fade end.
pub const DEFAULT_EDGE_FADE_END: f32 = 1.0;

/// Default distance fade start in world units.
pub const DEFAULT_DISTANCE_FADE_START: f32 = 70.0;

/// Default distance fade end in world units.
pub const DEFAULT_DISTANCE_FADE_END: f32 = 100.0;

/// Default reflection intensity.
pub const DEFAULT_INTENSITY: f32 = 1.0;

/// SSR output texture format (rgb = color, a = confidence).
pub const SSR_OUTPUT_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

// =============================================================================
// SSR Settings
// =============================================================================

/// SSR configuration settings.
///
/// These settings control the behavior of the screen-space reflections.
///
/// # Quality vs Performance
///
/// - Higher `max_steps` = better quality, slower
/// - Higher `max_distance` = further reflections, more artifacts
/// - Smaller `stride` = more accurate, slower
/// - Lower `stride_multiplier` = more uniform sampling, slower
///
/// # Default Values
///
/// Default settings are tuned for a balance of quality and performance at half-res:
/// - `max_steps`: 64
/// - `max_distance`: 100.0 world units
/// - `stride`: 0.5 (initial step size)
/// - `thickness`: 0.5 (depth tolerance)
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SsrSettings {
    /// Whether SSR is enabled.
    pub enabled: bool,

    /// Maximum number of ray march steps.
    /// Higher = better quality, more expensive.
    /// Range: 16-128. Default: 64.
    pub max_steps: u32,

    /// Maximum ray distance in world units.
    /// Rays that travel further than this are considered misses.
    /// Range: 10.0-200.0. Default: 100.0.
    pub max_distance: f32,

    /// Initial ray stride (step size) in world units.
    /// Smaller = more accurate, more expensive.
    /// Range: 0.1-2.0. Default: 0.5.
    pub stride: f32,

    /// Stride multiplier for adaptive stepping.
    /// Each step multiplies stride by this factor.
    /// 1.0 = uniform steps, >1.0 = accelerating steps.
    /// Range: 1.0-1.5. Default: 1.05.
    pub stride_multiplier: f32,

    /// Thickness for depth intersection test in world units.
    /// Objects are considered hit if ray depth is within this distance of surface.
    /// Range: 0.1-2.0. Default: 0.5.
    pub thickness: f32,

    /// Bias to offset ray origin along normal to avoid self-intersection.
    /// Range: 0.01-0.1. Default: 0.05.
    pub ray_bias: f32,

    /// Number of binary search refinement steps after initial hit.
    /// More steps = more precise hit location, less shimmering.
    /// Range: 0-8. Default: 4.
    pub binary_search_steps: u32,

    /// Screen edge fade start (UV distance from edge).
    /// Reflections start fading at this distance from screen edge.
    /// Range: 0.5-0.95. Default: 0.8.
    pub edge_fade_start: f32,

    /// Screen edge fade end (UV distance from edge).
    /// Reflections are fully faded at this distance from screen edge.
    /// Range: 0.9-1.0. Default: 1.0.
    pub edge_fade_end: f32,

    /// Distance fade start in world units.
    /// Reflections start fading at this ray travel distance.
    /// Range: 20.0-150.0. Default: 70.0.
    pub distance_fade_start: f32,

    /// Distance fade end in world units.
    /// Reflections are fully faded at this ray travel distance.
    /// Range: 50.0-200.0. Default: 100.0.
    pub distance_fade_end: f32,

    /// Reflection intensity multiplier.
    /// Range: 0.0-2.0. Default: 1.0.
    pub intensity: f32,
}

impl Default for SsrSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_steps: DEFAULT_MAX_STEPS,
            max_distance: DEFAULT_MAX_DISTANCE,
            stride: DEFAULT_STRIDE,
            stride_multiplier: DEFAULT_STRIDE_MULTIPLIER,
            thickness: DEFAULT_THICKNESS,
            ray_bias: DEFAULT_RAY_BIAS,
            binary_search_steps: DEFAULT_BINARY_SEARCH_STEPS,
            edge_fade_start: DEFAULT_EDGE_FADE_START,
            edge_fade_end: DEFAULT_EDGE_FADE_END,
            distance_fade_start: DEFAULT_DISTANCE_FADE_START,
            distance_fade_end: DEFAULT_DISTANCE_FADE_END,
            intensity: DEFAULT_INTENSITY,
        }
    }
}

impl SsrSettings {
    /// Creates SSR settings with SSR disabled.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Creates high-quality SSR settings.
    ///
    /// More steps, smaller stride, more accurate but slower.
    #[must_use]
    pub fn quality() -> Self {
        Self {
            enabled: true,
            max_steps: 96,
            stride: 0.3,
            stride_multiplier: 1.02,
            thickness: 0.3,
            ..Default::default()
        }
    }

    /// Creates performance-optimized SSR settings.
    ///
    /// Fewer steps, larger stride, faster but less accurate.
    #[must_use]
    pub fn performance() -> Self {
        Self {
            enabled: true,
            max_steps: 32,
            stride: 1.0,
            stride_multiplier: 1.1,
            thickness: 1.0,
            max_distance: 50.0,
            distance_fade_start: 30.0,
            distance_fade_end: 50.0,
            ..Default::default()
        }
    }

    /// Sets whether SSR is enabled.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the maximum number of ray march steps.
    #[must_use]
    pub fn with_max_steps(mut self, steps: u32) -> Self {
        self.max_steps = steps.clamp(8, 256);
        self
    }

    /// Sets the maximum ray distance.
    #[must_use]
    pub fn with_max_distance(mut self, distance: f32) -> Self {
        self.max_distance = distance.clamp(5.0, 500.0);
        self
    }

    /// Sets the ray stride (step size).
    #[must_use]
    pub fn with_stride(mut self, stride: f32) -> Self {
        self.stride = stride.clamp(0.05, 5.0);
        self
    }

    /// Sets the thickness for hit detection.
    #[must_use]
    pub fn with_thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness.clamp(0.05, 5.0);
        self
    }

    /// Sets the reflection intensity.
    #[must_use]
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 5.0);
        self
    }

    /// Sets the edge fade parameters.
    #[must_use]
    pub fn with_edge_fade(mut self, start: f32, end: f32) -> Self {
        self.edge_fade_start = start.clamp(0.0, 1.0);
        self.edge_fade_end = end.clamp(start, 1.0);
        self
    }

    /// Sets the distance fade parameters.
    #[must_use]
    pub fn with_distance_fade(mut self, start: f32, end: f32) -> Self {
        self.distance_fade_start = start.clamp(0.0, self.max_distance);
        self.distance_fade_end = end.clamp(start, self.max_distance * 2.0);
        self
    }
}

// =============================================================================
// SSR GPU Parameters
// =============================================================================

/// SSR uniform parameters for GPU.
///
/// This struct is passed to the shader via a uniform buffer.
/// Contains all parameters needed for SSR ray marching.
///
/// # Memory Layout
/// - Total size: 80 bytes (5 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SsrParams {
    // vec4 0: Resolution
    /// Reciprocal of SSR output size (1.0 / width, 1.0 / height).
    pub inv_size: [f32; 2],
    /// SSR output size (width, height) - half-res.
    pub size: [f32; 2],

    // vec4 1: Full resolution (for depth/normal sampling)
    /// Full resolution size (width, height).
    pub full_size: [f32; 2],
    /// Reciprocal of full resolution.
    pub inv_full_size: [f32; 2],

    // vec4 2: Ray marching params
    /// Maximum number of ray march steps.
    pub max_steps: u32,
    /// Maximum ray distance in world units.
    pub max_distance: f32,
    /// Initial ray stride.
    pub stride: f32,
    /// Stride multiplier for adaptive stepping.
    pub stride_multiplier: f32,

    // vec4 3: Thickness and bias
    /// Thickness for depth intersection test.
    pub thickness: f32,
    /// Bias to offset ray origin along normal.
    pub ray_bias: f32,
    /// Screen edge fade start.
    pub edge_fade_start: f32,
    /// Screen edge fade end.
    pub edge_fade_end: f32,

    // vec4 4: Distance fade and intensity
    /// Distance fade start.
    pub distance_fade_start: f32,
    /// Distance fade end.
    pub distance_fade_end: f32,
    /// Reflection intensity multiplier.
    pub intensity: f32,
    /// Number of binary search refinement steps.
    pub binary_search_steps: u32,
}

impl SsrParams {
    /// Creates SSR params from settings and screen dimensions.
    ///
    /// # Arguments
    ///
    /// * `settings` - SSR configuration settings
    /// * `width` - SSR output width (half-res)
    /// * `height` - SSR output height (half-res)
    /// * `full_width` - Full resolution width
    /// * `full_height` - Full resolution height
    #[must_use]
    pub fn new(
        settings: &SsrSettings,
        width: u32,
        height: u32,
        full_width: u32,
        full_height: u32,
    ) -> Self {
        Self {
            inv_size: [1.0 / width as f32, 1.0 / height as f32],
            size: [width as f32, height as f32],
            full_size: [full_width as f32, full_height as f32],
            inv_full_size: [1.0 / full_width as f32, 1.0 / full_height as f32],
            max_steps: settings.max_steps,
            max_distance: settings.max_distance,
            stride: settings.stride,
            stride_multiplier: settings.stride_multiplier,
            thickness: settings.thickness,
            ray_bias: settings.ray_bias,
            edge_fade_start: settings.edge_fade_start,
            edge_fade_end: settings.edge_fade_end,
            distance_fade_start: settings.distance_fade_start,
            distance_fade_end: settings.distance_fade_end,
            intensity: settings.intensity,
            binary_search_steps: settings.binary_search_steps,
        }
    }
}

impl Default for SsrParams {
    fn default() -> Self {
        Self::new(&SsrSettings::default(), 960, 540, 1920, 1080)
    }
}

/// Camera matrices for SSR ray marching.
///
/// Contains the view and projection matrices needed for
/// world position reconstruction and screen-space projection.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SsrCameraUniform {
    /// View matrix (world to camera space).
    pub view: [[f32; 4]; 4],
    /// Projection matrix (camera to clip space).
    pub projection: [[f32; 4]; 4],
    /// Combined view-projection matrix.
    pub view_proj: [[f32; 4]; 4],
    /// Inverse view matrix (camera to world space).
    pub inv_view: [[f32; 4]; 4],
    /// Inverse projection matrix (clip to camera space).
    pub inv_proj: [[f32; 4]; 4],
    /// Inverse view-projection matrix (clip to world space).
    pub inv_view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with near plane (w).
    pub camera_position: [f32; 4],
    /// Near and far plane distances (x, y) with padding (z, w).
    pub near_far: [f32; 4],
}

impl SsrCameraUniform {
    /// Creates a new SSR camera uniform from matrices.
    #[must_use]
    pub fn new(
        view: glam::Mat4,
        projection: glam::Mat4,
        camera_position: glam::Vec3,
        near: f32,
        far: f32,
    ) -> Self {
        let view_proj = projection * view;
        let inv_view = view.inverse();
        let inv_proj = projection.inverse();
        let inv_view_proj = view_proj.inverse();

        Self {
            view: view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            inv_view: inv_view.to_cols_array_2d(),
            inv_proj: inv_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            camera_position: [
                camera_position.x,
                camera_position.y,
                camera_position.z,
                near,
            ],
            near_far: [near, far, 0.0, 0.0],
        }
    }
}

impl Default for SsrCameraUniform {
    fn default() -> Self {
        Self {
            view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            inv_view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            inv_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            inv_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 0.1],
            near_far: [0.1, 1000.0, 0.0, 0.0],
        }
    }
}

// =============================================================================
// SSR Pipeline
// =============================================================================

/// SSR render pipeline.
///
/// This pipeline implements screen-space reflections using ray marching
/// in a compute shader.
///
/// # Bind Group Layout
///
/// - Group 0 (Input): Color, depth, normal textures + samplers
/// - Group 1 (Output): SSR output texture (storage)
/// - Group 2 (Params): SSR params + camera uniforms
///
/// # Usage
///
/// ```ignore
/// // Create pipeline once at initialization
/// let ssr = SsrPipeline::new(&device, &queue, width, height, &SsrSettings::default());
///
/// // Each frame:
/// let ssr_view = ssr.render(
///     &device, &mut encoder, &queue,
///     &hdr_color_view, &depth_view, &normal_view, &camera_buffer
/// );
///
/// // Use ssr_view for blending with IBL
/// ```
pub struct SsrPipeline {
    // Compute pipeline
    pipeline: wgpu::ComputePipeline,

    // Bind group layouts
    input_layout: BindGroupLayout,
    output_layout: BindGroupLayout,
    params_layout: BindGroupLayout,

    // SSR output texture (half-res)
    ssr_texture: Texture,
    ssr_view: TextureView,

    // Samplers
    linear_sampler: Sampler,
    point_sampler: Sampler,

    // Uniform buffers
    params_buffer: Buffer,
    camera_buffer: Buffer,

    // Settings
    settings: SsrSettings,

    // Dimensions (half-res)
    width: u32,
    height: u32,
    // Full resolution
    full_width: u32,
    full_height: u32,
}

impl SsrPipeline {
    /// Creates a new SSR compute pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `full_width` - Full resolution width
    /// * `full_height` - Full resolution height
    /// * `settings` - SSR configuration settings
    ///
    /// # Returns
    ///
    /// A configured SSR pipeline ready for rendering.
    #[must_use]
    pub fn new(
        device: &Device,
        _queue: &Queue,
        full_width: u32,
        full_height: u32,
        settings: &SsrSettings,
    ) -> Self {
        // Half-res dimensions
        let width = full_width / 2;
        let height = full_height / 2;

        // Create bind group layouts
        let input_layout = Self::create_input_layout(device);
        let output_layout = Self::create_output_layout(device);
        let params_layout = Self::create_params_layout(device);

        // Create compute pipeline
        let pipeline = Self::create_pipeline(device, &input_layout, &output_layout, &params_layout);

        // Create SSR output texture (half-res)
        let (ssr_texture, ssr_view) = Self::create_ssr_texture(device, width, height);

        // Create samplers
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Linear Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let point_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Point Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create uniform buffers
        let _params = SsrParams::new(settings, width, height, full_width, full_height);
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Params Buffer"),
            size: std::mem::size_of::<SsrParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Camera Buffer"),
            size: std::mem::size_of::<SsrCameraUniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            input_layout,
            output_layout,
            params_layout,
            ssr_texture,
            ssr_view,
            linear_sampler,
            point_sampler,
            params_buffer,
            camera_buffer,
            settings: *settings,
            width,
            height,
            full_width,
            full_height,
        }
    }

    fn create_input_layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Input Bind Group Layout"),
            entries: &[
                // binding 0: color_tex (HDR scene color)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 1: depth_tex (Depth32Float hardware depth)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 2: normal_tex (world space normals)
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 3: linear_sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 4: point_sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        })
    }

    fn create_output_layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Output Bind Group Layout"),
            entries: &[
                // binding 0: out_ssr (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: SSR_OUTPUT_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        })
    }

    fn create_params_layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Params Bind Group Layout"),
            entries: &[
                // binding 0: ssr_params
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // binding 1: camera
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    fn create_pipeline(
        device: &Device,
        input_layout: &BindGroupLayout,
        output_layout: &BindGroupLayout,
        params_layout: &BindGroupLayout,
    ) -> wgpu::ComputePipeline {
        let shader_module = shader::create_shader_module(device, SSR_SHADER, "SSR Shader");

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSR Pipeline Layout"),
            bind_group_layouts: &[input_layout, output_layout, params_layout],
            immediate_size: 0,
        });

        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("SSR Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        })
    }

    fn create_ssr_texture(device: &Device, width: u32, height: u32) -> (Texture, TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("SSR Output Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SSR_OUTPUT_FORMAT,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        (texture, view)
    }

    /// Renders SSR and returns the output texture view.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - The command encoder
    /// * `queue` - The WebGPU queue
    /// * `color_view` - HDR scene color texture view
    /// * `depth_view` - Linear depth texture view
    /// * `normal_view` - World-space normal texture view
    /// * `camera` - Camera uniform data
    ///
    /// # Returns
    ///
    /// A reference to the SSR output texture view (rgb = color, a = confidence).
    pub fn render(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        queue: &Queue,
        color_view: &TextureView,
        depth_view: &TextureView,
        normal_view: &TextureView,
        camera: &SsrCameraUniform,
    ) -> &TextureView {
        // Update uniform buffers
        let params = SsrParams::new(
            &self.settings,
            self.width,
            self.height,
            self.full_width,
            self.full_height,
        );
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(camera));

        // Create bind groups
        let input_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Input Bind Group"),
            layout: &self.input_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                },
            ],
        });

        let output_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Output Bind Group"),
            layout: &self.output_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&self.ssr_view),
            }],
        });

        let params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Params Bind Group"),
            layout: &self.params_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.camera_buffer.as_entire_binding(),
                },
            ],
        });

        // Dispatch compute shader
        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("SSR Compute Pass"),
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&self.pipeline);
            compute_pass.set_bind_group(0, &input_bind_group, &[]);
            compute_pass.set_bind_group(1, &output_bind_group, &[]);
            compute_pass.set_bind_group(2, &params_bind_group, &[]);

            // Workgroup calculation: 8x8 per workgroup
            let workgroup_x = self.width.div_ceil(8);
            let workgroup_y = self.height.div_ceil(8);
            compute_pass.dispatch_workgroups(workgroup_x, workgroup_y, 1);
        }

        &self.ssr_view
    }

    /// Resizes the SSR pipeline for new dimensions.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `full_width` - New full resolution width
    /// * `full_height` - New full resolution height
    pub fn resize(&mut self, device: &Device, full_width: u32, full_height: u32) {
        if full_width == 0 || full_height == 0 {
            return;
        }

        let width = full_width / 2;
        let height = full_height / 2;

        if self.width == width && self.height == height {
            return;
        }

        self.full_width = full_width;
        self.full_height = full_height;
        self.width = width;
        self.height = height;

        // Recreate SSR output texture
        let (ssr_texture, ssr_view) = Self::create_ssr_texture(device, width, height);
        self.ssr_texture = ssr_texture;
        self.ssr_view = ssr_view;
    }

    /// Returns the SSR output texture view.
    ///
    /// The output format is `Rgba16Float` where:
    /// - rgb = reflected color
    /// - a = confidence (0 = no reflection, 1 = perfect hit)
    #[must_use]
    pub fn output_view(&self) -> &TextureView {
        &self.ssr_view
    }

    /// Returns the current SSR settings.
    #[must_use]
    pub fn settings(&self) -> &SsrSettings {
        &self.settings
    }

    /// Updates the SSR settings.
    pub fn update_settings(&mut self, settings: &SsrSettings) {
        self.settings = *settings;
    }

    /// Returns the SSR output dimensions (half-res).
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the input bind group layout for external use.
    #[must_use]
    pub fn input_layout(&self) -> &BindGroupLayout {
        &self.input_layout
    }
}

// =============================================================================
// SSR Composite Pipeline
// =============================================================================

/// Embedded SSR composite shader source.
pub const SSR_COMPOSITE_SHADER: &str = include_str!("shaders/ssr_composite.wgsl");

/// SSR composite uniform parameters.
///
/// Parameters for the SSR composite pass that blends SSR into the HDR scene.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SsrCompositeParams {
    /// Screen dimensions.
    pub screen_size: [f32; 2],
    /// Reciprocal of screen dimensions.
    pub inv_screen_size: [f32; 2],
    /// SSR texture dimensions (half-res).
    pub ssr_size: [f32; 2],
    /// Reciprocal of SSR dimensions.
    pub inv_ssr_size: [f32; 2],
    /// Global SSR intensity multiplier.
    pub intensity: f32,
    /// Maximum roughness for SSR.
    pub max_roughness: f32,
    /// Padding for alignment.
    pub _pad0: f32,
    pub _pad1: f32,
}

impl SsrCompositeParams {
    /// Creates composite params from screen and SSR dimensions.
    #[must_use]
    pub fn new(width: u32, height: u32, ssr_width: u32, ssr_height: u32, intensity: f32) -> Self {
        Self {
            screen_size: [width as f32, height as f32],
            inv_screen_size: [1.0 / width as f32, 1.0 / height as f32],
            ssr_size: [ssr_width as f32, ssr_height as f32],
            inv_ssr_size: [1.0 / ssr_width as f32, 1.0 / ssr_height as f32],
            intensity,
            max_roughness: 0.4, // Roughness above this gets no SSR
            _pad0: 0.0,
            _pad1: 0.0,
        }
    }
}

impl Default for SsrCompositeParams {
    fn default() -> Self {
        Self::new(1920, 1080, 960, 540, 1.0)
    }
}

/// SSR composite pipeline.
///
/// Blends screen-space reflections into the HDR scene before TAA.
/// Uses the reflection mask from the forward pass alpha channel to
/// determine SSR contribution.
pub struct SsrCompositePipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: BindGroupLayout,
    params_buffer: Buffer,
    sampler: Sampler,
    width: u32,
    height: u32,
    intensity: f32,
}

impl SsrCompositePipeline {
    /// Creates a new SSR composite pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `output_format` - The output texture format (should match HDR target)
    /// * `width` - Full resolution width
    /// * `height` - Full resolution height
    /// * `intensity` - Global SSR intensity multiplier
    #[must_use]
    pub fn new(
        device: &Device,
        output_format: TextureFormat,
        width: u32,
        height: u32,
        intensity: f32,
    ) -> Self {
        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Composite Bind Group Layout"),
            entries: &[
                // binding 0: HDR texture
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 1: SSR texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 2: sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 3: params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSR Composite Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            immediate_size: 0,
        });

        // Compile shader
        let shader_module =
            shader::create_shader_module(device, SSR_COMPOSITE_SHADER, "SSR Composite Shader");

        // Create render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SSR Composite Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[], // Fullscreen triangle - no vertex buffer needed
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None, // No blending - direct write
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // Don't cull - fullscreen triangle
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None, // No depth testing for fullscreen pass
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Create params buffer
        let ssr_width = width / 2;
        let ssr_height = height / 2;
        let _params = SsrCompositeParams::new(width, height, ssr_width, ssr_height, intensity);
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Composite Params Buffer"),
            size: std::mem::size_of::<SsrCompositeParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create sampler for bilinear filtering (SSR upsampling)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Composite Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            pipeline,
            bind_group_layout,
            params_buffer,
            sampler,
            width,
            height,
            intensity,
        }
    }

    /// Creates a bind group for the composite pass.
    #[must_use]
    pub fn create_bind_group(
        &self,
        device: &Device,
        hdr_view: &TextureView,
        ssr_view: &TextureView,
    ) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Composite Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(ssr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Renders the SSR composite pass.
    ///
    /// Blends SSR into the HDR scene and writes to the output texture.
    ///
    /// # Arguments
    ///
    /// * `encoder` - The command encoder
    /// * `queue` - The queue for buffer updates
    /// * `hdr_view` - Input HDR scene (rgb + reflection mask in alpha)
    /// * `ssr_view` - SSR texture (rgb + confidence in alpha)
    /// * `output_view` - Output texture to render to
    pub fn render(
        &self,
        encoder: &mut CommandEncoder,
        queue: &Queue,
        hdr_view: &TextureView,
        ssr_view: &TextureView,
        output_view: &TextureView,
        device: &Device,
    ) {
        // Update params buffer
        let ssr_width = self.width / 2;
        let ssr_height = self.height / 2;
        let params = SsrCompositeParams::new(
            self.width,
            self.height,
            ssr_width,
            ssr_height,
            self.intensity,
        );
        queue.write_buffer(&self.params_buffer, 0, bytemuck::cast_slice(&[params]));

        // Create bind group
        let bind_group = self.create_bind_group(device, hdr_view, ssr_view);

        // Run render pass
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("SSR Composite Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);
        render_pass.draw(0..3, 0..1); // Fullscreen triangle
    }

    /// Resizes the composite pipeline for new screen dimensions.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;
    }

    /// Sets the SSR intensity multiplier.
    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.clamp(0.0, 2.0);
    }

    /// Returns the bind group layout.
    #[must_use]
    pub fn bind_group_layout(&self) -> &BindGroupLayout {
        &self.bind_group_layout
    }
}
