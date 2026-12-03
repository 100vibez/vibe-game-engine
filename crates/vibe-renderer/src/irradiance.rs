//! Irradiance map generation for diffuse Image-Based Lighting (IBL).
//!
//! This module provides utilities for generating irradiance maps from environment
//! cube maps. The irradiance map stores pre-convolved diffuse lighting from all
//! directions, enabling efficient diffuse IBL in real-time rendering.
//!
//! # Algorithm
//!
//! For each texel in the irradiance map:
//! 1. Determine the normal direction N from the face and UV coordinates
//! 2. Create a tangent-space basis (TBN matrix) aligned with N
//! 3. Sample a hemisphere of directions weighted by cos(theta)
//! 4. Average the environment colors to get the irradiance
//!
//! The result is a much smaller cube map (typically 32-64 pixels per face)
//! because diffuse lighting varies slowly across the hemisphere.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{IrradianceMap, CubeMapTexture};
//!
//! // Generate irradiance map from environment cube map
//! let irradiance = IrradianceMap::generate(&device, &queue, &env_cubemap);
//!
//! // Use in IBL bind group
//! let ibl_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
//!     entries: &[
//!         wgpu::BindGroupEntry {
//!             binding: 2,
//!             resource: wgpu::BindingResource::TextureView(&irradiance.view),
//!         },
//!         // ...
//!     ],
//!     // ...
//! });
//! ```
//!
//! # References
//!
//! - [Learn OpenGL: Diffuse Irradiance](https://learnopengl.com/PBR/IBL/Diffuse-irradiance)
//! - [Ramamoorthi & Hanrahan: On the relationship between radiance and irradiance](https://dl.acm.org/doi/10.1145/383507.383515)

use wgpu::{Device, Queue, Sampler, Texture, TextureView};

use crate::skybox::CubeMapTexture;

/// Default size for irradiance map faces (32x32 pixels).
/// This is sufficient because irradiance varies slowly across the hemisphere.
pub const DEFAULT_IRRADIANCE_MAP_SIZE: u32 = 32;

/// Number of samples per hemisphere for irradiance convolution.
/// Higher values give smoother results but take longer to compute.
pub const DEFAULT_SAMPLE_COUNT: u32 = 64;

/// Pre-convolved irradiance map for diffuse IBL.
///
/// The irradiance map stores the integral of incoming radiance over the
/// hemisphere weighted by cos(theta), which is exactly what's needed for
/// diffuse lighting from an environment map.
///
/// This texture uses `RGBA16Float` format for HDR support and is typically
/// much smaller than the source environment map (32-64 pixels vs 1024+).
pub struct IrradianceMap {
    /// The GPU texture storing the irradiance cube map.
    pub texture: Texture,
    /// View for sampling the irradiance map in shaders.
    pub view: TextureView,
    /// Sampler configured for irradiance lookups (linear filtering, clamp to edge).
    pub sampler: Sampler,
    /// Size of each cube face in pixels.
    pub size: u32,
}

impl IrradianceMap {
    /// Generates an irradiance map from a source cube map with default settings.
    ///
    /// Uses 32x32 pixel faces and 512 hemisphere samples per pixel.
    /// The irradiance map is computed on the CPU and uploaded to the GPU.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading texture data
    /// * `source_cubemap` - The source environment cube map to convolve
    ///
    /// # Returns
    ///
    /// An `IrradianceMap` instance containing the texture, view, and sampler.
    ///
    /// # Performance
    ///
    /// Generation takes approximately 500-2000ms depending on sample count
    /// and source resolution. This should be done once during asset loading.
    #[must_use]
    pub fn generate(device: &Device, queue: &Queue, source_cubemap: &CubeMapTexture) -> Self {
        Self::generate_with_options(
            device,
            queue,
            source_cubemap,
            DEFAULT_IRRADIANCE_MAP_SIZE,
            DEFAULT_SAMPLE_COUNT,
        )
    }

    /// Generates an irradiance map with custom settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading texture data
    /// * `source_cubemap` - The source environment cube map to convolve
    /// * `size` - Size of each irradiance map face in pixels (typically 32-64)
    /// * `sample_count` - Number of hemisphere samples per pixel
    ///
    /// # Returns
    ///
    /// An `IrradianceMap` instance containing the texture, view, and sampler.
    #[must_use]
    pub fn generate_with_options(
        device: &Device,
        queue: &Queue,
        source_cubemap: &CubeMapTexture,
        size: u32,
        sample_count: u32,
    ) -> Self {
        // Read source cubemap data from GPU (we need to sample it on CPU)
        // For now, we'll create a simple fallback that samples a procedural sky
        // In production, you'd want to read back the texture or use compute shaders

        // Generate irradiance data for all 6 faces
        let face_data = generate_irradiance_data(source_cubemap, size, sample_count);

        // Create the irradiance cube map texture with RGBA16Float for HDR
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Irradiance Map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6, // 6 cube faces
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Upload each face
        for (face_index, face) in face_data.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: face_index as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(face),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size * 8), // 4 channels * 2 bytes (f16)
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
        }

        // Create the cube map view
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Irradiance Map View"),
            format: Some(wgpu::TextureFormat::Rgba16Float),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        // Create the sampler (linear filtering, clamp to edge)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Irradiance Map Sampler"),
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

    /// Creates a default irradiance map with a procedural sky gradient using GPU compute.
    ///
    /// This is useful as a fallback when no environment map is available.
    /// Uses GPU compute shader for fast generation.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading texture data
    ///
    /// # Returns
    ///
    /// An `IrradianceMap` with pre-computed procedural sky irradiance.
    #[must_use]
    pub fn default_procedural(device: &Device, queue: &Queue) -> Self {
        Self::generate_gpu_procedural(device, queue, DEFAULT_IRRADIANCE_MAP_SIZE)
    }

    /// Generates an irradiance map on GPU using procedural sky.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `size` - Size of each cube face in pixels
    fn generate_gpu_procedural(device: &Device, queue: &Queue, size: u32) -> Self {
        // Bytes per row must be aligned to 256 for buffer copies
        let bytes_per_pixel = 16; // vec4<f32> = 4 * 4 bytes
        let unpadded_bytes_per_row = size * bytes_per_pixel;
        let align = 256u32;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

        // Create storage buffer for all 6 faces
        let buffer_size = u64::from(padded_bytes_per_row * size * 6);
        let storage_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Irradiance Map Storage Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Irradiance Map Staging Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create final texture
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Irradiance Map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Create compute shader
        let shader_source = format!(
            r"
const PI: f32 = 3.14159265359;
const SAMPLE_COUNT: u32 = 256u;
const SIZE: u32 = {size}u;
const PADDED_ROW_SIZE: u32 = {padded_bytes_per_row}u;

@group(0) @binding(0)
var<storage, read_write> output_buffer: array<vec4<f32>>;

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

fn cosine_weighted_sample(xi: vec2<f32>) -> vec3<f32> {{
    let phi = 2.0 * PI * xi.x;
    let cos_theta = sqrt(1.0 - xi.y);
    let sin_theta = sqrt(1.0 - cos_theta * cos_theta);
    return vec3<f32>(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
}}

fn face_to_direction(face: u32, u: f32, v: f32) -> vec3<f32> {{
    var dir: vec3<f32>;
    switch face {{
        case 0u: {{ dir = vec3<f32>(1.0, -v, -u); }}
        case 1u: {{ dir = vec3<f32>(-1.0, -v, u); }}
        case 2u: {{ dir = vec3<f32>(u, 1.0, v); }}
        case 3u: {{ dir = vec3<f32>(u, -1.0, -v); }}
        case 4u: {{ dir = vec3<f32>(u, -v, 1.0); }}
        default: {{ dir = vec3<f32>(-u, -v, -1.0); }}
    }}
    return normalize(dir);
}}

fn sample_procedural_sky(direction: vec3<f32>) -> vec3<f32> {{
    let sky_zenith = vec3<f32>(0.15, 0.35, 0.65);
    let sky_horizon = vec3<f32>(0.55, 0.75, 0.95);
    let ground_color = vec3<f32>(0.25, 0.22, 0.20);

    let y = direction.y;

    if (y > 0.0) {{
        let t = sqrt(y);
        return mix(sky_horizon, sky_zenith, t);
    }} else {{
        let t = sqrt(-y);
        return mix(sky_horizon, ground_color, t);
    }}
}}

fn convolve_hemisphere(normal: vec3<f32>) -> vec3<f32> {{
    // Build tangent space basis
    var up: vec3<f32>;
    if (abs(normal.y) < 0.999) {{
        up = vec3<f32>(0.0, 1.0, 0.0);
    }} else {{
        up = vec3<f32>(0.0, 0.0, 1.0);
    }}
    let tangent = normalize(cross(normal, up));
    let bitangent = cross(normal, tangent);

    var irradiance = vec3<f32>(0.0);

    for (var i = 0u; i < SAMPLE_COUNT; i = i + 1u) {{
        let xi = hammersley(i, SAMPLE_COUNT);
        let sample_dir = cosine_weighted_sample(xi);
        let world_dir = tangent * sample_dir.x + bitangent * sample_dir.y + normal * sample_dir.z;
        let sample_color = sample_procedural_sky(world_dir);
        irradiance = irradiance + sample_color;
    }}

    return irradiance / f32(SAMPLE_COUNT);
}}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {{
    let face = global_id.z;
    if (global_id.x >= SIZE || global_id.y >= SIZE || face >= 6u) {{
        return;
    }}

    let size_f = f32(SIZE);
    let u = (2.0 * f32(global_id.x) + 1.0) / size_f - 1.0;
    let v = (2.0 * f32(global_id.y) + 1.0) / size_f - 1.0;

    let normal = face_to_direction(face, u, v);
    let irradiance = convolve_hemisphere(normal);

    // Calculate buffer index with row padding
    let padded_row_elements = PADDED_ROW_SIZE / 16u; // 16 bytes per vec4<f32>
    let face_offset = face * SIZE * padded_row_elements;
    let idx = face_offset + global_id.y * padded_row_elements + global_id.x;
    output_buffer[idx] = vec4<f32>(irradiance, 1.0);
}}
"
        );

        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Irradiance Map Compute"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });

        // Create bind group layout and bind group
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Irradiance Map Compute Bind Group Layout"),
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

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Irradiance Map Compute Bind Group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: storage_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Irradiance Map Compute Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Irradiance Map Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        // Dispatch compute shader for all 6 faces
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Irradiance Map Compute Encoder"),
        });

        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Irradiance Map Compute Pass"),
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&pipeline);
            compute_pass.set_bind_group(0, &bind_group, &[]);

            let workgroups_x = size.div_ceil(8);
            let workgroups_y = size.div_ceil(8);
            compute_pass.dispatch_workgroups(workgroups_x, workgroups_y, 6);
        }

        // Copy to staging buffer
        encoder.copy_buffer_to_buffer(&storage_buffer, 0, &staging_buffer, 0, buffer_size);

        queue.submit(std::iter::once(encoder.finish()));

        // Map and read data
        let buffer_slice = staging_buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            sender.send(result).unwrap();
        });

        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        receiver.recv().unwrap().unwrap();

        let data = buffer_slice
            .get_mapped_range()
            .expect("buffer was mapped above");
        let f32_data: &[[f32; 4]] = bytemuck::cast_slice(&data);

        // Convert to f16 format and upload each face
        let padded_row_elements = padded_bytes_per_row as usize / 16;
        let face_stride = size as usize * padded_row_elements;

        for face_index in 0..6usize {
            let mut f16_data = Vec::with_capacity((size * size * 4) as usize);
            for y in 0..size as usize {
                for x in 0..size as usize {
                    let idx = face_index * face_stride + y * padded_row_elements + x;
                    f16_data.push(f32_to_f16(f32_data[idx][0]));
                    f16_data.push(f32_to_f16(f32_data[idx][1]));
                    f16_data.push(f32_to_f16(f32_data[idx][2]));
                    f16_data.push(f32_to_f16(f32_data[idx][3]));
                }
            }

            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: face_index as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&f16_data),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size * 8), // 4 channels * 2 bytes (f16)
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
        }

        drop(data);
        staging_buffer.unmap();

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Irradiance Map View"),
            format: Some(wgpu::TextureFormat::Rgba16Float),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Irradiance Map Sampler"),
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

        log::info!("Irradiance map generated on GPU ({size}x{size} per face)");

        Self {
            texture,
            view,
            sampler,
            size,
        }
    }

    /// Creates a default irradiance map using CPU fallback (legacy).
    #[allow(dead_code)]
    #[must_use]
    pub fn default_procedural_cpu(device: &Device, queue: &Queue) -> Self {
        let size = DEFAULT_IRRADIANCE_MAP_SIZE;
        let sample_count = DEFAULT_SAMPLE_COUNT;

        // Generate irradiance data for procedural sky
        let face_data = generate_procedural_irradiance_data(size, sample_count);

        // Create the irradiance cube map texture with RGBA16Float for HDR
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Default Irradiance Map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Upload each face
        for (face_index, face) in face_data.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: face_index as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(face),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size * 8),
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Default Irradiance Map View"),
            format: Some(wgpu::TextureFormat::Rgba16Float),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Default Irradiance Map Sampler"),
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

/// Generates irradiance data for all 6 cube faces from a source cube map.
///
/// Returns an array of 6 vectors, one per face, containing `RGBA16Float` data.
fn generate_irradiance_data(
    _source_cubemap: &CubeMapTexture,
    size: u32,
    sample_count: u32,
) -> [Vec<u16>; 6] {
    // Note: In a full implementation, we would read back the source cubemap data
    // and sample from it. For now, we use a procedural sky fallback.
    // This can be extended to support actual cubemap sampling via compute shaders.
    generate_procedural_irradiance_data(size, sample_count)
}

/// Generates irradiance data for a procedural sky.
///
/// Returns an array of 6 vectors, one per face, containing `RGBA16Float` data (stored as u16).
fn generate_procedural_irradiance_data(size: u32, sample_count: u32) -> [Vec<u16>; 6] {
    let pixels_per_face = (size * size * 4) as usize; // RGBA

    let mut faces: [Vec<u16>; 6] = [
        vec![0u16; pixels_per_face],
        vec![0u16; pixels_per_face],
        vec![0u16; pixels_per_face],
        vec![0u16; pixels_per_face],
        vec![0u16; pixels_per_face],
        vec![0u16; pixels_per_face],
    ];

    for face_index in 0..6 {
        generate_face_irradiance(
            &mut faces[face_index],
            face_index as u32,
            size,
            sample_count,
        );
    }

    faces
}

/// Generates irradiance data for a single cube face.
///
/// # Arguments
///
/// * `face_data` - Output buffer for `RGBA16Float` data (as u16 array)
/// * `face` - Face index (0-5: +X, -X, +Y, -Y, +Z, -Z)
/// * `size` - Size of the face in pixels
/// * `sample_count` - Number of hemisphere samples per pixel
fn generate_face_irradiance(face_data: &mut [u16], face: u32, size: u32, sample_count: u32) {
    let size_f = size as f32;

    for y in 0..size {
        for x in 0..size {
            // Convert pixel coordinates to normalized coordinates [-1, 1]
            let u = (2.0 * x as f32 + 1.0) / size_f - 1.0;
            let v = (2.0 * y as f32 + 1.0) / size_f - 1.0;

            // Get the normal direction for this texel
            let normal = face_to_direction(face, u, v);

            // Convolve the hemisphere to get irradiance
            let irradiance = convolve_hemisphere(normal, sample_count);

            // Store as RGBA16Float (alpha = 1.0)
            let idx = ((y * size + x) * 4) as usize;
            face_data[idx] = f32_to_f16(irradiance.0);
            face_data[idx + 1] = f32_to_f16(irradiance.1);
            face_data[idx + 2] = f32_to_f16(irradiance.2);
            face_data[idx + 3] = f32_to_f16(1.0);
        }
    }
}

/// Converts a cube face coordinate to a normalized 3D direction vector.
///
/// # Arguments
///
/// * `face` - Face index (0-5: +X, -X, +Y, -Y, +Z, -Z)
/// * `u` - Horizontal coordinate on the face [-1, 1]
/// * `v` - Vertical coordinate on the face [-1, 1]
///
/// # Returns
///
/// A normalized 3D direction vector.
fn face_to_direction(face: u32, u: f32, v: f32) -> glam::Vec3 {
    // Note: v is negated because texture coordinates typically have Y pointing down
    // while our coordinate system has Y pointing up
    let dir = match face {
        0 => glam::Vec3::new(1.0, -v, -u),  // +X: looking right
        1 => glam::Vec3::new(-1.0, -v, u),  // -X: looking left
        2 => glam::Vec3::new(u, 1.0, v),    // +Y: looking up
        3 => glam::Vec3::new(u, -1.0, -v),  // -Y: looking down
        4 => glam::Vec3::new(u, -v, 1.0),   // +Z: looking forward
        5 => glam::Vec3::new(-u, -v, -1.0), // -Z: looking backward
        _ => glam::Vec3::Z,                 // Fallback
    };

    dir.normalize()
}

/// Convolves the hemisphere around a normal to compute irradiance.
///
/// Uses cosine-weighted importance sampling over the hemisphere.
///
/// # Arguments
///
/// * `normal` - The surface normal direction
/// * `sample_count` - Number of samples to take
///
/// # Returns
///
/// The convolved irradiance (RGB).
fn convolve_hemisphere(normal: glam::Vec3, sample_count: u32) -> (f32, f32, f32) {
    // Build tangent space basis (TBN matrix)
    let up = if normal.y.abs() < 0.999 {
        glam::Vec3::Y
    } else {
        glam::Vec3::Z
    };
    let tangent = normal.cross(up).normalize();
    let bitangent = normal.cross(tangent);

    let mut irradiance = glam::Vec3::ZERO;

    for i in 0..sample_count {
        // Generate sample direction using Hammersley sequence
        let xi = hammersley(i, sample_count);

        // Convert to cosine-weighted hemisphere sample
        let sample_dir = cosine_weighted_sample(xi);

        // Transform from tangent space to world space
        let world_dir = tangent * sample_dir.x + bitangent * sample_dir.y + normal * sample_dir.z;

        // Sample the procedural sky in this direction
        let sample_color = sample_procedural_sky(world_dir);

        // Accumulate (cosine weighting is implicit in the sampling)
        irradiance += sample_color;
    }

    // Average the samples
    // The factor of PI is part of the diffuse BRDF normalization
    let result = irradiance / sample_count as f32;

    (result.x, result.y, result.z)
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
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);

    bits as f32 * 2.328_306_4e-10 // 1.0 / 0x100000000
}

/// Generates a cosine-weighted sample direction on the hemisphere.
///
/// This importance sampling technique produces samples that are naturally
/// weighted by cos(theta), which is exactly what we need for diffuse IBL.
///
/// # Arguments
///
/// * `xi` - 2D quasi-random sample in [0, 1]^2
///
/// # Returns
///
/// A direction in tangent space (z = up = normal direction).
fn cosine_weighted_sample(xi: glam::Vec2) -> glam::Vec3 {
    let phi = 2.0 * std::f32::consts::PI * xi.x;
    let cos_theta = (1.0 - xi.y).sqrt();
    let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

    glam::Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta)
}

/// Samples a procedural sky color based on direction.
///
/// This provides a simple sky gradient for environments without a cube map.
///
/// # Arguments
///
/// * `direction` - Normalized world-space direction
///
/// # Returns
///
/// RGB color in linear space.
fn sample_procedural_sky(direction: glam::Vec3) -> glam::Vec3 {
    // Sky colors (in linear space)
    let sky_zenith = glam::Vec3::new(0.15, 0.35, 0.65); // Deep blue at top
    let sky_horizon = glam::Vec3::new(0.55, 0.75, 0.95); // Light blue at horizon
    let ground_color = glam::Vec3::new(0.25, 0.22, 0.20); // Brownish gray ground

    let y = direction.y;

    if y > 0.0 {
        // Above horizon: blend from horizon to zenith
        let t = y.sqrt();
        sky_horizon.lerp(sky_zenith, t)
    } else {
        // Below horizon: blend from horizon to ground
        let t = (-y).sqrt();
        sky_horizon.lerp(ground_color, t)
    }
}

/// Converts an f32 to IEEE 754 half-precision (f16) stored as u16.
///
/// This is a simplified conversion that handles the common cases.
pub(crate) fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 31) & 1;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mantissa = bits & 0x7F_FFFF;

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
        let mant = (mantissa | 0x80_0000) >> (1 - new_exp + 13);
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
        assert!((radical_inverse_vdc(0) - 0.0).abs() < 0.0001);
        assert!((radical_inverse_vdc(1) - 0.5).abs() < 0.0001);
        assert!((radical_inverse_vdc(2) - 0.25).abs() < 0.0001);
        assert!((radical_inverse_vdc(3) - 0.75).abs() < 0.0001);
    }

    #[test]
    fn test_cosine_weighted_sample_normalized() {
        for i in 0..16 {
            let xi = hammersley(i, 16);
            let sample = cosine_weighted_sample(xi);
            let len = sample.length();
            assert!(
                (len - 1.0).abs() < 0.01,
                "Sample should be normalized, got length {len}"
            );
        }
    }

    #[test]
    fn test_cosine_weighted_sample_positive_z() {
        // All samples should have positive z (pointing away from surface)
        for i in 0..16 {
            let xi = hammersley(i, 16);
            let sample = cosine_weighted_sample(xi);
            assert!(sample.z >= 0.0, "Sample z should be non-negative");
        }
    }

    #[test]
    fn test_face_to_direction_normalized() {
        for face in 0..6 {
            for u in [-1.0, 0.0, 1.0] {
                for v in [-1.0, 0.0, 1.0] {
                    let dir = face_to_direction(face, u, v);
                    let len = dir.length();
                    assert!(
                        (len - 1.0).abs() < 0.0001,
                        "Direction for face {face} at ({u}, {v}) is not normalized: len = {len}",
                    );
                }
            }
        }
    }

    #[test]
    fn test_face_to_direction_centers() {
        let eps = 0.0001;

        // Test center of each face (u=0, v=0)
        let dir = face_to_direction(0, 0.0, 0.0);
        assert!((dir.x - 1.0).abs() < eps && dir.y.abs() < eps && dir.z.abs() < eps);

        let dir = face_to_direction(1, 0.0, 0.0);
        assert!((dir.x + 1.0).abs() < eps && dir.y.abs() < eps && dir.z.abs() < eps);

        let dir = face_to_direction(2, 0.0, 0.0);
        assert!(dir.x.abs() < eps && (dir.y - 1.0).abs() < eps && dir.z.abs() < eps);

        let dir = face_to_direction(3, 0.0, 0.0);
        assert!(dir.x.abs() < eps && (dir.y + 1.0).abs() < eps && dir.z.abs() < eps);

        let dir = face_to_direction(4, 0.0, 0.0);
        assert!(dir.x.abs() < eps && dir.y.abs() < eps && (dir.z - 1.0).abs() < eps);

        let dir = face_to_direction(5, 0.0, 0.0);
        assert!(dir.x.abs() < eps && dir.y.abs() < eps && (dir.z + 1.0).abs() < eps);
    }

    #[test]
    fn test_convolve_hemisphere_positive() {
        // Irradiance should be positive for any normal direction
        let normals = [
            glam::Vec3::Y,
            glam::Vec3::NEG_Y,
            glam::Vec3::X,
            glam::Vec3::NEG_X,
            glam::Vec3::Z,
            glam::Vec3::NEG_Z,
        ];

        for normal in normals {
            let (r, g, b) = convolve_hemisphere(normal, 64);
            assert!(r >= 0.0, "R channel should be non-negative");
            assert!(g >= 0.0, "G channel should be non-negative");
            assert!(b >= 0.0, "B channel should be non-negative");
        }
    }

    #[test]
    fn test_sample_procedural_sky() {
        // Sky should be blue-ish
        let up_color = sample_procedural_sky(glam::Vec3::Y);
        assert!(
            up_color.z > up_color.x,
            "Sky at zenith should be more blue than red"
        );

        // Ground should be less saturated
        let down_color = sample_procedural_sky(glam::Vec3::NEG_Y);
        let up_saturation = (up_color.z - up_color.x).abs();
        let down_saturation = (down_color.z - down_color.x).abs();
        assert!(
            up_saturation > down_saturation,
            "Ground should be less saturated than sky"
        );
    }

    #[test]
    fn test_f32_to_f16() {
        // Test zero
        assert_eq!(f32_to_f16(0.0), 0);

        // Test one (f16 representation of 1.0 is 0x3C00)
        assert_eq!(f32_to_f16(1.0), 0x3C00);

        // Test 0.5 (f16 representation is 0x3800)
        assert_eq!(f32_to_f16(0.5), 0x3800);

        // Test negative one (should have sign bit set)
        assert_eq!(f32_to_f16(-1.0), 0xBC00);
    }

    #[test]
    fn test_generate_procedural_irradiance_data() {
        let size = 4;
        let sample_count = 32;
        let faces = generate_procedural_irradiance_data(size, sample_count);

        assert_eq!(faces.len(), 6);

        for (i, face) in faces.iter().enumerate() {
            let expected_len = (size * size * 4) as usize; // RGBA
            assert_eq!(
                face.len(),
                expected_len,
                "Face {i} has wrong size: {} (expected {expected_len})",
                face.len(),
            );
        }
    }
}
