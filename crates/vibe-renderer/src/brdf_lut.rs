//! BRDF Look-Up Table (LUT) generation for Image-Based Lighting (IBL).
//!
//! This module provides utilities for generating a pre-computed BRDF integration
//! look-up table, which is a critical component for split-sum IBL approximation
//! in physically-based rendering.
//!
//! The BRDF LUT stores pre-computed values of the specular BRDF integral for
//! different view angles (`NdotV`) and roughness values. This allows real-time
//! approximation of environment lighting without expensive per-frame integration.
//!
//! # Algorithm
//!
//! The LUT is computed by numerically integrating the split-sum approximation:
//! - x-axis (u): `NdotV` (cosine of angle between normal and view direction)
//! - y-axis (v): roughness (0 = smooth, 1 = rough)
//! - R channel: scale factor for F0 (base reflectivity)
//! - G channel: bias factor for F0
//!
//! The final specular IBL is computed as:
//! ```text
//! specular = (F0 * scale + bias) * prefiltered_environment
//! ```
//!
//! # GPU Compute
//!
//! Generation uses a GPU compute shader for real-time performance.
//! The compute shader performs importance sampling of the GGX distribution
//! in parallel across all pixels.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::BrdfLut;
//!
//! // Generate the BRDF LUT (typically done once at initialization)
//! let brdf_lut = BrdfLut::generate(&device, &queue);
//!
//! // Use the LUT's texture view and sampler in your IBL bind group
//! let ibl_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
//!     entries: &[
//!         wgpu::BindGroupEntry {
//!             binding: 0,
//!             resource: wgpu::BindingResource::TextureView(&brdf_lut.view),
//!         },
//!         wgpu::BindGroupEntry {
//!             binding: 1,
//!             resource: wgpu::BindingResource::Sampler(&brdf_lut.sampler),
//!         },
//!     ],
//!     // ...
//! });
//! ```
//!
//! # References
//!
//! - [Learn OpenGL: Specular IBL](https://learnopengl.com/PBR/IBL/Specular-IBL)
//! - [Real Shading in Unreal Engine 4](https://blog.selfshadow.com/publications/s2013-shading-course/)

use wgpu::{Device, Queue, Sampler, Texture, TextureView};

/// Default resolution for the BRDF LUT texture.
pub const DEFAULT_BRDF_LUT_SIZE: u32 = 256;

/// Number of samples for importance sampling integration.
/// Higher values give more accurate results but take longer to compute.
pub const DEFAULT_SAMPLE_COUNT: u32 = 128;

/// BRDF Look-Up Table for IBL specular calculations.
///
/// This texture stores pre-computed scale and bias values for the Fresnel term
/// in the split-sum approximation of the rendering equation for IBL.
///
/// The texture uses `RG16Float` format:
/// - R channel: F0 scale factor
/// - G channel: F0 bias factor
pub struct BrdfLut {
    /// The GPU texture storing the BRDF integration LUT.
    pub texture: Texture,
    /// View for sampling the LUT in shaders.
    pub view: TextureView,
    /// Sampler configured for LUT lookups (linear filtering, clamp to edge).
    pub sampler: Sampler,
    /// Resolution of the LUT texture (width and height are equal).
    pub size: u32,
}

impl BrdfLut {
    /// Generates a BRDF Look-Up Table using GPU compute shader.
    ///
    /// Uses a compute shader for real-time generation with 1024 samples per pixel.
    /// This is orders of magnitude faster than CPU generation.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for submitting compute commands
    ///
    /// # Returns
    ///
    /// A `BrdfLut` instance containing the texture, view, and sampler.
    ///
    /// # Performance
    ///
    /// GPU generation completes in milliseconds, compared to seconds on CPU.
    #[must_use]
    pub fn generate(device: &Device, queue: &Queue) -> Self {
        Self::generate_gpu(device, queue, DEFAULT_BRDF_LUT_SIZE)
    }

    /// Generates a BRDF Look-Up Table using GPU compute shader with custom size.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for submitting compute commands
    /// * `size` - Resolution of the LUT (width and height)
    ///
    /// # Returns
    ///
    /// A `BrdfLut` instance containing the texture, view, and sampler.
    #[must_use]
    pub fn generate_gpu(device: &Device, queue: &Queue, size: u32) -> Self {
        // Bytes per row must be aligned to 256 for buffer copies
        let bytes_per_pixel = 8; // Rg32Float = 2 * 4 bytes
        let unpadded_bytes_per_row = size * bytes_per_pixel;
        let align = 256u32;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

        // Create storage buffer for compute shader output
        let storage_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("BRDF LUT Storage Buffer"),
            size: u64::from(padded_bytes_per_row * size),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        // Create staging buffer for readback
        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("BRDF LUT Staging Buffer"),
            size: u64::from(padded_bytes_per_row * size),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create final texture for sampling (Rg16Float for filtering support)
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("BRDF LUT"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Create compute shader that outputs to buffer instead of texture
        let shader_source = format!(
            r"
const PI: f32 = 3.14159265359;
const SAMPLE_COUNT: u32 = 1024u;
const SIZE: u32 = {size}u;
const PADDED_ROW_SIZE: u32 = {padded_bytes_per_row}u;

@group(0) @binding(0)
var<storage, read_write> output_buffer: array<vec2<f32>>;

fn radical_inverse_vdc(bits_in: u32) -> f32 {{
    var bits = bits_in;
    bits = (bits << 16u) | (bits >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return f32(bits) * 2.3283064365386963e-10;
}}

fn hammersley(i: u32, n: u32) -> vec2<f32> {{
    return vec2<f32>(f32(i) / f32(n), radical_inverse_vdc(i));
}}

fn importance_sample_ggx(xi: vec2<f32>, roughness: f32) -> vec3<f32> {{
    let a = roughness * roughness;
    let phi = 2.0 * PI * xi.x;
    let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
    let sin_theta = sqrt(1.0 - cos_theta * cos_theta);
    return vec3<f32>(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
}}

fn geometry_schlick_ggx_ibl(n_dot_v: f32, roughness: f32) -> f32 {{
    let a = roughness;
    let k = (a * a) / 2.0;
    return n_dot_v / (n_dot_v * (1.0 - k) + k);
}}

fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {{
    let g1_v = geometry_schlick_ggx_ibl(n_dot_v, roughness);
    let g1_l = geometry_schlick_ggx_ibl(n_dot_l, roughness);
    return g1_v * g1_l;
}}

fn integrate_brdf(n_dot_v: f32, roughness: f32) -> vec2<f32> {{
    let v = vec3<f32>(sqrt(1.0 - n_dot_v * n_dot_v), 0.0, n_dot_v);
    var scale = 0.0;
    var bias = 0.0;

    for (var i = 0u; i < SAMPLE_COUNT; i = i + 1u) {{
        let xi = hammersley(i, SAMPLE_COUNT);
        let h = importance_sample_ggx(xi, roughness);
        let l = 2.0 * dot(v, h) * h - v;
        let n_dot_l = max(l.z, 0.0);
        let n_dot_h = max(h.z, 0.0);
        let v_dot_h = max(dot(v, h), 0.0);

        if (n_dot_l > 0.0) {{
            let g = geometry_smith(n_dot_v, n_dot_l, roughness);
            let g_vis = (g * v_dot_h) / max(n_dot_h * n_dot_v, 0.0001);
            let fc = pow(1.0 - v_dot_h, 5.0);
            scale = scale + g_vis * (1.0 - fc);
            bias = bias + g_vis * fc;
        }}
    }}

    let inv_sample_count = 1.0 / f32(SAMPLE_COUNT);
    return vec2<f32>(scale * inv_sample_count, bias * inv_sample_count);
}}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {{
    if (global_id.x >= SIZE || global_id.y >= SIZE) {{
        return;
    }}

    let n_dot_v = (f32(global_id.x) + 0.5) / f32(SIZE);
    let roughness = (f32(global_id.y) + 0.5) / f32(SIZE);
    let clamped_n_dot_v = max(n_dot_v, 0.001);
    let result = integrate_brdf(clamped_n_dot_v, roughness);

    // Calculate buffer index with row padding
    let padded_row_elements = PADDED_ROW_SIZE / 8u; // 8 bytes per vec2<f32>
    let idx = global_id.y * padded_row_elements + global_id.x;
    output_buffer[idx] = result;
}}
"
        );

        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("BRDF LUT Compute (Buffer)"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("BRDF LUT Compute Bind Group Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        // Create bind group
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("BRDF LUT Compute Bind Group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: storage_buffer.as_entire_binding(),
            }],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("BRDF LUT Compute Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create compute pipeline
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("BRDF LUT Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        // Create command encoder
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("BRDF LUT Compute Encoder"),
        });

        // Dispatch compute shader
        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("BRDF LUT Compute Pass"),
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&pipeline);
            compute_pass.set_bind_group(0, &bind_group, &[]);

            let workgroups_x = size.div_ceil(8);
            let workgroups_y = size.div_ceil(8);
            compute_pass.dispatch_workgroups(workgroups_x, workgroups_y, 1);
        }

        // Copy to staging buffer
        encoder.copy_buffer_to_buffer(
            &storage_buffer,
            0,
            &staging_buffer,
            0,
            u64::from(padded_bytes_per_row * size),
        );

        // Submit compute work
        queue.submit(std::iter::once(encoder.finish()));

        // Map staging buffer and read data
        let buffer_slice = staging_buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            sender.send(result).unwrap();
        });

        // Wait for GPU and mapping to complete
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        receiver.recv().unwrap().unwrap();

        // Read f32 data and convert to f16
        let data = buffer_slice
            .get_mapped_range()
            .expect("buffer was mapped above");
        let f32_data: &[[f32; 2]] = bytemuck::cast_slice(&data);

        // Convert to f16 format, handling row padding
        let padded_row_elements = padded_bytes_per_row as usize / 8;
        let mut f16_data = Vec::with_capacity((size * size * 2) as usize);
        for y in 0..size as usize {
            for x in 0..size as usize {
                let idx = y * padded_row_elements + x;
                f16_data.push(f32_to_f16(f32_data[idx][0]));
                f16_data.push(f32_to_f16(f32_data[idx][1]));
            }
        }

        drop(data);
        staging_buffer.unmap();

        // Upload to texture
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&f16_data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4), // 2 channels * 2 bytes (f16)
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );

        // Create the view for sampling
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create the sampler (clamp to edge, linear filtering)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("BRDF LUT Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        log::info!("BRDF LUT generated on GPU ({size}x{size})");

        Self {
            texture,
            view,
            sampler,
            size,
        }
    }

    /// Generates a BRDF Look-Up Table on CPU (legacy fallback).
    ///
    /// This method is provided for compatibility but GPU generation is preferred.
    #[allow(dead_code)]
    #[must_use]
    pub fn generate_cpu(device: &Device, queue: &Queue, size: u32, sample_count: u32) -> Self {
        // Generate LUT data on CPU
        let data = generate_brdf_lut_data(size, sample_count);

        // Create the texture
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("BRDF LUT (CPU)"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Upload the data
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4), // 2 channels * 2 bytes (f16)
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );

        // Create the view
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create the sampler (clamp to edge, linear filtering)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("BRDF LUT Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        Self {
            texture,
            view,
            sampler,
            size,
        }
    }
}

/// Generates BRDF LUT data on the CPU.
///
/// Returns a Vec of half-precision floats (stored as u16) in RG format.
fn generate_brdf_lut_data(size: u32, sample_count: u32) -> Vec<u16> {
    let mut data = Vec::with_capacity((size * size * 2) as usize);

    for y in 0..size {
        for x in 0..size {
            // Map pixel coordinates to NdotV and roughness
            // Add 0.5 to sample pixel centers
            let n_dot_v = (x as f32 + 0.5) / size as f32;
            let roughness = (y as f32 + 0.5) / size as f32;

            // Clamp NdotV to avoid edge cases
            let n_dot_v = n_dot_v.max(0.001);

            // Integrate BRDF
            let (scale, bias) = integrate_brdf(n_dot_v, roughness, sample_count);

            // Convert to half-precision and store
            data.push(f32_to_f16(scale));
            data.push(f32_to_f16(bias));
        }
    }

    data
}

/// Integrates the BRDF for a given `NdotV` and roughness.
///
/// Uses importance sampling of the GGX distribution to numerically integrate
/// the split-sum approximation of the specular BRDF.
///
/// # Arguments
///
/// * `n_dot_v` - Cosine of angle between normal and view direction
/// * `roughness` - Material roughness (0 = smooth, 1 = rough)
/// * `sample_count` - Number of importance samples
///
/// # Returns
///
/// A tuple of (scale, bias) for the Fresnel term.
fn integrate_brdf(n_dot_v: f32, roughness: f32, sample_count: u32) -> (f32, f32) {
    // View vector in tangent space (N = (0, 0, 1))
    // V is in the x-z plane with V.z = NdotV
    let v = glam::Vec3::new((1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v);

    // Normal in tangent space is always (0, 0, 1)
    // The integration is done in tangent space for simplicity
    let _n = glam::Vec3::new(0.0, 0.0, 1.0);

    let mut scale = 0.0f32;
    let mut bias = 0.0f32;

    for i in 0..sample_count {
        // Generate sample using Hammersley sequence
        let xi = hammersley(i, sample_count);

        // Importance sample GGX distribution to get half-vector H
        let h = importance_sample_ggx(xi, roughness);

        // Calculate light direction L by reflecting V around H
        let l = 2.0 * v.dot(h) * h - v;

        let n_dot_l = l.z.max(0.0);
        let n_dot_h = h.z.max(0.0);
        let v_dot_h = v.dot(h).max(0.0);

        if n_dot_l > 0.0 {
            // Geometry term (Smith's method with GGX)
            let g = geometry_smith(n_dot_v, n_dot_l, roughness);

            // Visibility term: G * VdotH / (NdotH * NdotV)
            let g_vis = (g * v_dot_h) / (n_dot_h * n_dot_v).max(0.0001);

            // Fresnel term (Schlick approximation, factored out F0)
            // F = F0 + (1 - F0) * (1 - VdotH)^5
            // F = F0 * (1 - (1 - VdotH)^5) + (1 - VdotH)^5
            // F = F0 * Fc + Fc where Fc = (1 - VdotH)^5
            let fc = (1.0 - v_dot_h).powf(5.0);

            // Accumulate scale and bias
            scale += g_vis * (1.0 - fc);
            bias += g_vis * fc;
        }
    }

    // Average the samples
    let inv_sample_count = 1.0 / sample_count as f32;
    (scale * inv_sample_count, bias * inv_sample_count)
}

/// Generates a 2D point from the Hammersley sequence.
///
/// The Hammersley sequence is a low-discrepancy quasi-random sequence that
/// provides better coverage than purely random sampling.
///
/// # Arguments
///
/// * `i` - Sample index
/// * `n` - Total number of samples
///
/// # Returns
///
/// A 2D point in [0, 1] x [0, 1].
fn hammersley(i: u32, n: u32) -> glam::Vec2 {
    glam::Vec2::new(i as f32 / n as f32, radical_inverse_vdc(i))
}

/// Computes the radical inverse in base 2 (Van der Corput sequence).
///
/// This creates a sequence that fills [0, 1] more uniformly than random numbers.
fn radical_inverse_vdc(mut bits: u32) -> f32 {
    // Bit-reversal algorithm
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);

    bits as f32 * 2.328_306_4e-10 // 0x100000000 as f32
}

/// Importance samples the GGX distribution.
///
/// Given a 2D random sample, generates a half-vector H according to the
/// GGX (Trowbridge-Reitz) normal distribution function.
///
/// # Arguments
///
/// * `xi` - 2D quasi-random sample in [0, 1]^2
/// * `roughness` - Material roughness
///
/// # Returns
///
/// Half-vector H in tangent space.
fn importance_sample_ggx(xi: glam::Vec2, roughness: f32) -> glam::Vec3 {
    let a = roughness * roughness;

    // Map to spherical coordinates using GGX PDF
    let phi = 2.0 * std::f32::consts::PI * xi.x;

    // theta = arctan(a * sqrt(xi.y) / sqrt(1 - xi.y))
    // cos_theta = sqrt((1 - xi.y) / (1 + (a^2 - 1) * xi.y))
    let cos_theta = ((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y)).sqrt();
    let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

    // Convert to Cartesian coordinates (tangent space, N = (0, 0, 1))
    glam::Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta)
}

/// Smith's geometry function for GGX (used in IBL integration).
///
/// This uses the k value for IBL (k = a^2 / 2) rather than direct lighting.
///
/// # Arguments
///
/// * `n_dot_v` - Cosine of angle between normal and view direction
/// * `n_dot_l` - Cosine of angle between normal and light direction
/// * `roughness` - Material roughness
///
/// # Returns
///
/// Geometry attenuation factor.
fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    let g1_v = geometry_schlick_ggx_ibl(n_dot_v, roughness);
    let g1_l = geometry_schlick_ggx_ibl(n_dot_l, roughness);
    g1_v * g1_l
}

/// Schlick-GGX geometry function for IBL.
///
/// Uses k = a^2 / 2 for IBL (different from direct lighting which uses k = (a+1)^2 / 8).
fn geometry_schlick_ggx_ibl(n_dot_v: f32, roughness: f32) -> f32 {
    let a = roughness;
    let k = (a * a) / 2.0;

    n_dot_v / (n_dot_v * (1.0 - k) + k)
}

/// Converts an f32 to IEEE 754 half-precision (f16) stored as u16.
///
/// This is a simplified conversion that handles the common cases.
fn f32_to_f16(value: f32) -> u16 {
    // Use the half crate pattern for conversion
    let bits = value.to_bits();
    let sign = (bits >> 31) & 1;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mantissa = bits & 0x007F_FFFF;

    if exp == 255 {
        // Infinity or NaN
        if mantissa != 0 {
            // NaN
            return ((sign << 15) | 0x7C00 | (mantissa >> 13)) as u16;
        }
        // Infinity
        return ((sign << 15) | 0x7C00) as u16;
    }

    // Adjust exponent from f32 bias (127) to f16 bias (15)
    let new_exp = exp - 127 + 15;

    if new_exp >= 31 {
        // Overflow to infinity
        return ((sign << 15) | 0x7C00) as u16;
    }

    if new_exp <= 0 {
        // Underflow to zero or denormal
        if new_exp < -10 {
            // Too small, underflow to zero
            return (sign << 15) as u16;
        }
        // Denormal
        let mant = (mantissa | 0x0080_0000) >> (1 - new_exp + 13);
        return ((sign << 15) | mant) as u16;
    }

    // Normal case
    ((sign << 15) | ((new_exp as u32) << 10) | (mantissa >> 13)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hammersley_sequence() {
        // First point should be at (0, 0)
        let p0 = hammersley(0, 16);
        assert!((p0.x - 0.0).abs() < 0.01);
        assert!((p0.y - 0.0).abs() < 0.01);

        // Points should be in [0, 1]
        for i in 0..16 {
            let p = hammersley(i, 16);
            assert!(p.x >= 0.0 && p.x <= 1.0);
            assert!(p.y >= 0.0 && p.y <= 1.0);
        }
    }

    #[test]
    fn test_radical_inverse_vdc() {
        // Check some known values
        assert!((radical_inverse_vdc(0) - 0.0).abs() < 0.0001);
        assert!((radical_inverse_vdc(1) - 0.5).abs() < 0.0001);
        assert!((radical_inverse_vdc(2) - 0.25).abs() < 0.0001);
        assert!((radical_inverse_vdc(3) - 0.75).abs() < 0.0001);
    }

    #[test]
    fn test_importance_sample_ggx() {
        // With xi = (0, 0), should get the pole (0, 0, 1)
        let h = importance_sample_ggx(glam::Vec2::ZERO, 0.5);
        assert!((h.z - 1.0).abs() < 0.01, "H should be close to (0,0,1)");

        // All samples should be normalized
        for i in 0..16 {
            let xi = hammersley(i, 16);
            let h = importance_sample_ggx(xi, 0.5);
            let len = h.length();
            assert!(
                (len - 1.0).abs() < 0.01,
                "H should be normalized, got length {len}"
            );
        }
    }

    #[test]
    fn test_geometry_smith() {
        // At grazing angles, G should approach 0
        let g_grazing = geometry_smith(0.01, 0.5, 0.5);
        assert!(g_grazing < 0.1, "G should be small at grazing angles");

        // At normal incidence with low roughness, G should be close to 1
        let g_normal = geometry_smith(1.0, 1.0, 0.01);
        assert!(
            g_normal > 0.9,
            "G should be close to 1 for smooth surfaces at normal incidence"
        );
    }

    #[test]
    fn test_integrate_brdf_returns_valid_range() {
        // Test various configurations
        let test_cases = [
            (0.1, 0.1), // Low angle, smooth
            (0.5, 0.5), // Medium
            (0.9, 0.9), // High angle, rough
            (0.1, 0.9), // Low angle, rough
            (0.9, 0.1), // High angle, smooth
        ];

        for (n_dot_v, roughness) in test_cases {
            let (scale, bias) = integrate_brdf(n_dot_v, roughness, 256);

            // Scale and bias should be non-negative
            assert!(
                scale >= 0.0,
                "Scale should be >= 0 for NdotV={n_dot_v}, r={roughness}"
            );
            assert!(
                bias >= 0.0,
                "Bias should be >= 0 for NdotV={n_dot_v}, r={roughness}"
            );

            // Scale + bias should not exceed 1.0 significantly (energy conservation)
            // Allow some tolerance for numerical integration
            assert!(
                scale + bias <= 1.5,
                "Scale + bias should be reasonable for NdotV={}, r={}: got {} + {} = {}",
                n_dot_v,
                roughness,
                scale,
                bias,
                scale + bias
            );
        }
    }

    #[test]
    fn test_f32_to_f16() {
        // Test zero
        assert_eq!(f32_to_f16(0.0), 0);

        // Test one
        let one = f32_to_f16(1.0);
        // f16 representation of 1.0 is 0x3C00
        assert_eq!(one, 0x3C00);

        // Test small positive value
        let small = f32_to_f16(0.5);
        // f16 representation of 0.5 is 0x3800
        assert_eq!(small, 0x3800);

        // Test negative
        let neg = f32_to_f16(-1.0);
        // Should have sign bit set
        assert_eq!(neg, 0xBC00);
    }

    #[test]
    fn test_generate_brdf_lut_data() {
        // Generate a small LUT for testing
        let size = 4;
        let sample_count = 64;
        let data = generate_brdf_lut_data(size, sample_count);

        // Should have size * size * 2 values (RG format)
        assert_eq!(data.len(), (size * size * 2) as usize);

        // All values should be valid f16
        for &value in &data {
            // Check it's not NaN (0x7E00 is the smallest NaN)
            let is_nan = (value & 0x7C00) == 0x7C00 && (value & 0x03FF) != 0;
            assert!(!is_nan, "LUT should not contain NaN values");
        }
    }
}
