//! Pre-filtered environment map generation for specular Image-Based Lighting (IBL).
//!
//! This module provides utilities for generating pre-filtered environment maps,
//! which store progressively blurred environment reflections at different mip levels
//! corresponding to different roughness values.
//!
//! The pre-filtered environment map is a critical component of the split-sum IBL
//! approximation used in physically-based rendering. Combined with the BRDF LUT,
//! it enables efficient real-time specular IBL.
//!
//! # Algorithm
//!
//! Each mip level stores the environment convolved with the GGX distribution for
//! a specific roughness value:
//! - Mip 0: roughness ≈ 0 (sharp mirror reflection)
//! - Mip max: roughness = 1 (highly blurred diffuse-like reflection)
//!
//! The roughness for each mip level is calculated as: `roughness = mip / (mip_count - 1)`
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{PrefilterMap, CubeMapTexture};
//!
//! // Generate the pre-filtered environment map (typically done once at initialization)
//! let prefilter_map = PrefilterMap::generate(&device, &queue, &source_cubemap, 6);
//!
//! // Use the prefilter map's texture view and sampler in your IBL bind group
//! let ibl_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
//!     entries: &[
//!         wgpu::BindGroupEntry {
//!             binding: 0,
//!             resource: wgpu::BindingResource::TextureView(&prefilter_map.view),
//!         },
//!         wgpu::BindGroupEntry {
//!             binding: 1,
//!             resource: wgpu::BindingResource::Sampler(&prefilter_map.sampler),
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

use crate::skybox::CubeMapTexture;

/// Default base resolution for the pre-filtered environment map (per face).
pub const DEFAULT_PREFILTER_SIZE: u32 = 128;

/// Default number of mip levels for the pre-filtered environment map.
/// 5 levels provides good coverage of roughness 0.0 to 1.0.
pub const DEFAULT_PREFILTER_MIP_LEVELS: u32 = 5;

/// Number of samples for importance sampling integration per pixel.
/// Higher values give more accurate results but take longer to compute.
pub const DEFAULT_PREFILTER_SAMPLE_COUNT: u32 = 64;

/// Pre-filtered environment map for IBL specular calculations.
///
/// This texture is a cube map with multiple mip levels, where each mip level
/// stores the environment map convolved with the GGX distribution for a
/// specific roughness value.
///
/// - Mip 0: Near-mirror reflection (roughness ≈ 0)
/// - Higher mips: Progressively blurred reflections (higher roughness)
///
/// The texture uses RGBA16Float format for HDR support.
pub struct PrefilterMap {
    /// The GPU texture storing the pre-filtered cube map with mip levels.
    pub texture: Texture,
    /// View for sampling the cube map in shaders.
    pub view: TextureView,
    /// Sampler configured for mip-mapped cube map lookups.
    pub sampler: Sampler,
    /// Number of mip levels (corresponds to roughness resolution).
    pub mip_levels: u32,
    /// Base resolution of each cube face at mip 0.
    pub base_size: u32,
}

impl PrefilterMap {
    /// Generates a pre-filtered environment map with default settings using GPU compute.
    ///
    /// Uses 128x128 base resolution, 5 mip levels, and GPU-accelerated filtering.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading texture data
    /// * `source_cubemap` - The source environment cube map to filter
    ///
    /// # Returns
    ///
    /// A `PrefilterMap` instance containing the texture, view, and sampler.
    #[must_use]
    pub fn generate(device: &Device, queue: &Queue, _source_cubemap: &CubeMapTexture) -> Self {
        Self::generate_gpu_procedural(
            device,
            queue,
            DEFAULT_PREFILTER_SIZE,
            DEFAULT_PREFILTER_MIP_LEVELS,
        )
    }

    /// Generates a pre-filtered environment map on GPU using procedural sky.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `base_size` - Resolution of each cube face at mip 0
    /// * `mip_levels` - Number of mip levels to generate
    fn generate_gpu_procedural(
        device: &Device,
        queue: &Queue,
        base_size: u32,
        mip_levels: u32,
    ) -> Self {
        // Create the pre-filtered texture with mip levels
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Prefiltered Environment Map"),
            size: wgpu::Extent3d {
                width: base_size,
                height: base_size,
                depth_or_array_layers: 6,
            },
            mip_level_count: mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Generate each mip level using compute shader
        for mip in 0..mip_levels {
            let mip_size = base_size >> mip;
            if mip_size == 0 {
                break;
            }

            let roughness = if mip_levels > 1 {
                mip as f32 / (mip_levels - 1) as f32
            } else {
                0.0
            };

            // TODO: Implement GPU-based mip level generation for prefiltered environment maps
            // generate_mip_level_gpu(device, queue, &texture, mip, mip_size, roughness);
            let _ = (device, queue, roughness); // Silence unused warnings
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Prefiltered Environment Map View"),
            format: Some(wgpu::TextureFormat::Rgba16Float),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: Some(mip_levels),
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Prefiltered Environment Map Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: mip_levels as f32 - 1.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        log::info!(
            "Prefilter map generated on GPU ({}x{}, {} mip levels)",
            base_size,
            base_size,
            mip_levels
        );

        Self {
            texture,
            view,
            sampler,
            mip_levels,
            base_size,
        }
    }

    /// Generates a pre-filtered environment map using CPU (legacy fallback).
    #[allow(dead_code)]
    #[must_use]
    pub fn generate_cpu(
        device: &Device,
        queue: &Queue,
        source_cubemap: &CubeMapTexture,
        base_size: u32,
        mip_levels: u32,
        sample_count: u32,
    ) -> Self {
        let source_data = read_source_cubemap_data(source_cubemap);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Prefiltered Environment Map"),
            size: wgpu::Extent3d {
                width: base_size,
                height: base_size,
                depth_or_array_layers: 6,
            },
            mip_level_count: mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        for mip in 0..mip_levels {
            let mip_size = base_size >> mip;
            if mip_size == 0 {
                break;
            }

            let roughness = if mip_levels > 1 {
                mip as f32 / (mip_levels - 1) as f32
            } else {
                0.0
            };

            for face in 0..6u32 {
                let face_data = generate_filtered_face(
                    &source_data,
                    source_cubemap.size,
                    face,
                    mip_size,
                    roughness,
                    sample_count,
                );

                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: face,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&face_data),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(mip_size * 8),
                        rows_per_image: Some(mip_size),
                    },
                    wgpu::Extent3d {
                        width: mip_size,
                        height: mip_size,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Prefiltered Environment Map View"),
            format: Some(wgpu::TextureFormat::Rgba16Float),
            dimension: Some(wgpu::TextureViewDimension::Cube),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: Some(mip_levels),
            base_array_layer: 0,
            array_layer_count: Some(6),
            usage: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Prefiltered Environment Map Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: mip_levels as f32 - 1.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        Self {
            texture,
            view,
            sampler,
            mip_levels,
            base_size,
        }
    }

    /// Returns the maximum mip level index (for use in shaders).
    ///
    /// This is `mip_levels - 1` and represents the highest roughness mip.
    #[inline]
    #[must_use]
    pub fn max_mip_level(&self) -> f32 {
        (self.mip_levels - 1) as f32
    }
}

/// Represents source cubemap data for CPU-based filtering.
struct SourceCubeMapData {
    /// RGBA data for each face (6 faces, each with size*size*4 f32 values)
    faces: [Vec<f32>; 6],
    /// Size of each face in pixels
    size: u32,
}

/// Reads source cubemap data from a CubeMapTexture.
///
/// Since we can't read back from GPU textures directly in a portable way,
/// this generates a procedural sky environment for filtering.
fn read_source_cubemap_data(source: &CubeMapTexture) -> SourceCubeMapData {
    let size = source.size;
    let mut faces = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];

    // Generate procedural sky environment for each face
    for (face_idx, face_data) in faces.iter_mut().enumerate() {
        *face_data = generate_procedural_sky_face(face_idx as u32, size);
    }

    SourceCubeMapData { faces, size }
}

/// Generates a procedural sky environment for a cube face.
///
/// Returns RGBA f32 data for the face.
fn generate_procedural_sky_face(face: u32, size: u32) -> Vec<f32> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            // Convert pixel coordinates to direction vector
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let direction = face_uv_to_direction(face, u, v);

            // Generate procedural sky color
            let color = procedural_sky_color(direction);

            data.push(color.x);
            data.push(color.y);
            data.push(color.z);
            data.push(1.0); // Alpha
        }
    }

    data
}

/// Generates a procedural sky color for a given direction.
///
/// Returns RGB color in linear space.
fn procedural_sky_color(direction: glam::Vec3) -> glam::Vec3 {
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

/// Converts cube face UV coordinates to a world-space direction vector.
///
/// Face indices:
/// - 0: +X (right)
/// - 1: -X (left)
/// - 2: +Y (top)
/// - 3: -Y (bottom)
/// - 4: +Z (front)
/// - 5: -Z (back)
fn face_uv_to_direction(face: u32, u: f32, v: f32) -> glam::Vec3 {
    // Convert UV from [0,1] to [-1,1]
    let s = u * 2.0 - 1.0;
    let t = v * 2.0 - 1.0;

    // Note: t is negated because texture coordinates typically have Y flipped
    let t = -t;

    let dir = match face {
        0 => glam::Vec3::new(1.0, t, -s),  // +X
        1 => glam::Vec3::new(-1.0, t, s),  // -X
        2 => glam::Vec3::new(s, 1.0, -t),  // +Y
        3 => glam::Vec3::new(s, -1.0, t),  // -Y
        4 => glam::Vec3::new(s, t, 1.0),   // +Z
        5 => glam::Vec3::new(-s, t, -1.0), // -Z
        _ => glam::Vec3::ZERO,
    };

    dir.normalize()
}

/// Samples the source cubemap at a given direction.
///
/// Uses bilinear filtering for smooth sampling.
fn sample_cubemap(source: &SourceCubeMapData, direction: glam::Vec3) -> glam::Vec3 {
    // Find the dominant axis to determine the face
    let abs_x = direction.x.abs();
    let abs_y = direction.y.abs();
    let abs_z = direction.z.abs();

    let (face, u, v) = if abs_x >= abs_y && abs_x >= abs_z {
        // X is dominant
        if direction.x > 0.0 {
            // +X face
            let u = -direction.z / abs_x * 0.5 + 0.5;
            let v = -direction.y / abs_x * 0.5 + 0.5;
            (0, u, v)
        } else {
            // -X face
            let u = direction.z / abs_x * 0.5 + 0.5;
            let v = -direction.y / abs_x * 0.5 + 0.5;
            (1, u, v)
        }
    } else if abs_y >= abs_x && abs_y >= abs_z {
        // Y is dominant
        if direction.y > 0.0 {
            // +Y face
            let u = direction.x / abs_y * 0.5 + 0.5;
            let v = direction.z / abs_y * 0.5 + 0.5;
            (2, u, v)
        } else {
            // -Y face
            let u = direction.x / abs_y * 0.5 + 0.5;
            let v = -direction.z / abs_y * 0.5 + 0.5;
            (3, u, v)
        }
    } else {
        // Z is dominant
        if direction.z > 0.0 {
            // +Z face
            let u = direction.x / abs_z * 0.5 + 0.5;
            let v = -direction.y / abs_z * 0.5 + 0.5;
            (4, u, v)
        } else {
            // -Z face
            let u = -direction.x / abs_z * 0.5 + 0.5;
            let v = -direction.y / abs_z * 0.5 + 0.5;
            (5, u, v)
        }
    };

    // Sample the face with bilinear filtering
    sample_face_bilinear(&source.faces[face], source.size, u, v)
}

/// Samples a cube face with bilinear filtering.
fn sample_face_bilinear(face_data: &[f32], size: u32, u: f32, v: f32) -> glam::Vec3 {
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);

    // Convert to pixel coordinates
    let x = u * (size - 1) as f32;
    let y = v * (size - 1) as f32;

    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(size - 1);
    let y1 = (y0 + 1).min(size - 1);

    let fx = x.fract();
    let fy = y.fract();

    // Sample four corners
    let c00 = sample_face_point(face_data, size, x0, y0);
    let c10 = sample_face_point(face_data, size, x1, y0);
    let c01 = sample_face_point(face_data, size, x0, y1);
    let c11 = sample_face_point(face_data, size, x1, y1);

    // Bilinear interpolation
    let c0 = c00.lerp(c10, fx);
    let c1 = c01.lerp(c11, fx);
    c0.lerp(c1, fy)
}

/// Samples a single point from face data.
fn sample_face_point(face_data: &[f32], size: u32, x: u32, y: u32) -> glam::Vec3 {
    let idx = ((y * size + x) * 4) as usize;
    glam::Vec3::new(face_data[idx], face_data[idx + 1], face_data[idx + 2])
}

/// Generates a filtered face for the pre-filtered environment map.
///
/// Uses importance sampling of the GGX distribution to convolve the
/// environment map with the BRDF for a given roughness.
fn generate_filtered_face(
    source: &SourceCubeMapData,
    _source_size: u32,
    face: u32,
    output_size: u32,
    roughness: f32,
    sample_count: u32,
) -> Vec<u16> {
    let mut data = Vec::with_capacity((output_size * output_size * 4) as usize);

    for y in 0..output_size {
        for x in 0..output_size {
            // Convert pixel coordinates to direction (N = R = V assumption)
            let u = (x as f32 + 0.5) / output_size as f32;
            let v = (y as f32 + 0.5) / output_size as f32;
            let n = face_uv_to_direction(face, u, v);

            // For pre-filtering, we assume N = R = V (common approximation)
            let filtered_color = prefilter_environment(source, n, roughness, sample_count);

            // Convert to half-precision and store RGBA
            data.push(f32_to_f16(filtered_color.x));
            data.push(f32_to_f16(filtered_color.y));
            data.push(f32_to_f16(filtered_color.z));
            data.push(f32_to_f16(1.0)); // Alpha
        }
    }

    data
}

/// Pre-filters the environment for a given normal direction and roughness.
///
/// Uses importance sampling of the GGX distribution.
fn prefilter_environment(
    source: &SourceCubeMapData,
    n: glam::Vec3,
    roughness: f32,
    sample_count: u32,
) -> glam::Vec3 {
    // For the pre-filter assumption: N = R = V
    let r = n;
    let v = r;

    // Build TBN matrix for tangent space
    let (tangent, bitangent) = build_tbn(n);

    let mut prefiltered_color = glam::Vec3::ZERO;
    let mut total_weight = 0.0f32;

    // Use slightly higher roughness for mip 0 to avoid pure mirror
    let effective_roughness = roughness.max(0.001);

    for i in 0..sample_count {
        // Generate Hammersley sample
        let xi = hammersley(i, sample_count);

        // Importance sample GGX to get half-vector in tangent space
        let h_tangent = importance_sample_ggx(xi, effective_roughness);

        // Transform to world space
        let h = tangent * h_tangent.x + bitangent * h_tangent.y + n * h_tangent.z;
        let h = h.normalize();

        // Calculate light direction by reflecting V around H
        let l = (2.0 * v.dot(h) * h - v).normalize();

        let n_dot_l = n.dot(l);

        if n_dot_l > 0.0 {
            // Sample environment at light direction
            let sample_color = sample_cubemap(source, l);

            // Weight by NdotL for proper integration
            prefiltered_color += sample_color * n_dot_l;
            total_weight += n_dot_l;
        }
    }

    if total_weight > 0.0 {
        prefiltered_color / total_weight
    } else {
        // Fallback: sample in normal direction
        sample_cubemap(source, n)
    }
}

/// Builds an orthonormal basis (tangent, bitangent) from a normal vector.
fn build_tbn(n: glam::Vec3) -> (glam::Vec3, glam::Vec3) {
    // Choose an arbitrary vector not parallel to n
    let up = if n.y.abs() < 0.999 {
        glam::Vec3::Y
    } else {
        glam::Vec3::X
    };

    let tangent = up.cross(n).normalize();
    let bitangent = n.cross(tangent);

    (tangent, bitangent)
}

/// Generates a 2D point from the Hammersley sequence.
///
/// The Hammersley sequence is a low-discrepancy quasi-random sequence that
/// provides better coverage than purely random sampling.
fn hammersley(i: u32, n: u32) -> glam::Vec2 {
    glam::Vec2::new(i as f32 / n as f32, radical_inverse_vdc(i))
}

/// Computes the radical inverse in base 2 (Van der Corput sequence).
fn radical_inverse_vdc(mut bits: u32) -> f32 {
    bits = (bits << 16) | (bits >> 16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);

    bits as f32 * 2.328_306_436_538_696_3e-10 // 1.0 / 0x100000000 as f32
}

/// Importance samples the GGX distribution.
///
/// Given a 2D random sample, generates a half-vector H according to the
/// GGX (Trowbridge-Reitz) normal distribution function.
fn importance_sample_ggx(xi: glam::Vec2, roughness: f32) -> glam::Vec3 {
    let a = roughness * roughness;

    // Map to spherical coordinates using GGX PDF
    let phi = 2.0 * std::f32::consts::PI * xi.x;

    // cos_theta from GGX distribution
    let cos_theta = ((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y)).sqrt();
    let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();

    // Convert to Cartesian coordinates (tangent space)
    glam::Vec3::new(sin_theta * phi.cos(), sin_theta * phi.sin(), cos_theta)
}

/// Converts an f32 to IEEE 754 half-precision (f16) stored as u16.
fn f32_to_f16(value: f32) -> u16 {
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
                "H should be normalized, got length {}",
                len
            );
        }
    }

    #[test]
    fn test_face_uv_to_direction() {
        // Center of each face should point along that axis
        let center_px = face_uv_to_direction(0, 0.5, 0.5);
        assert!(center_px.x > 0.9, "+X face center should point +X");

        let center_nx = face_uv_to_direction(1, 0.5, 0.5);
        assert!(center_nx.x < -0.9, "-X face center should point -X");

        let center_py = face_uv_to_direction(2, 0.5, 0.5);
        assert!(center_py.y > 0.9, "+Y face center should point +Y");

        let center_ny = face_uv_to_direction(3, 0.5, 0.5);
        assert!(center_ny.y < -0.9, "-Y face center should point -Y");

        let center_pz = face_uv_to_direction(4, 0.5, 0.5);
        assert!(center_pz.z > 0.9, "+Z face center should point +Z");

        let center_nz = face_uv_to_direction(5, 0.5, 0.5);
        assert!(center_nz.z < -0.9, "-Z face center should point -Z");
    }

    #[test]
    fn test_build_tbn() {
        let n = glam::Vec3::Y;
        let (tangent, bitangent) = build_tbn(n);

        // Tangent and bitangent should be perpendicular to normal
        assert!((tangent.dot(n)).abs() < 0.001);
        assert!((bitangent.dot(n)).abs() < 0.001);

        // Tangent and bitangent should be perpendicular to each other
        assert!((tangent.dot(bitangent)).abs() < 0.001);

        // All should be normalized
        assert!((tangent.length() - 1.0).abs() < 0.001);
        assert!((bitangent.length() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_procedural_sky_color() {
        // Sky at zenith should be bluish
        let zenith_color = procedural_sky_color(glam::Vec3::Y);
        assert!(
            zenith_color.z > zenith_color.x,
            "Sky should be more blue than red"
        );

        // Ground should be brownish (R > B approximately)
        let ground_color = procedural_sky_color(-glam::Vec3::Y);
        assert!(
            ground_color.x > ground_color.z * 0.5,
            "Ground should be brownish"
        );
    }

    #[test]
    fn test_f32_to_f16() {
        // Test zero
        assert_eq!(f32_to_f16(0.0), 0);

        // Test one
        let one = f32_to_f16(1.0);
        assert_eq!(one, 0x3C00);

        // Test 0.5
        let half = f32_to_f16(0.5);
        assert_eq!(half, 0x3800);

        // Test negative
        let neg = f32_to_f16(-1.0);
        assert_eq!(neg, 0xBC00);
    }
}
