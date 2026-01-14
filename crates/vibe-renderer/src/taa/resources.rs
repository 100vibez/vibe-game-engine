//! TAA texture and resource management.
//!
//! This module provides texture creation helpers and format definitions for TAA.

use wgpu::{Device, Queue, Sampler, Texture};

/// Texture formats for AAA-style TAA infrastructure.
///
/// These formats are chosen for maximum compatibility across GPUs:
/// - Storage textures require specific format support (not all formats work)
/// - `Rgba16Float` is widely supported for storage binding
/// - `Rg16Float` is NOT guaranteed for storage (use as render attachment only)
pub mod texture_formats {
    use wgpu::TextureFormat;

    /// HDR color texture format (history and output).
    /// `Rgba16Float` is widely supported for both storage and render attachment.
    pub const COLOR_HDR: TextureFormat = TextureFormat::Rgba16Float;

    /// Linear depth texture format (`R32Float` for precision).
    /// Used as render attachment, read as sampled texture.
    pub const DEPTH_LINEAR: TextureFormat = TextureFormat::R32Float;

    /// Normal buffer format (xyz in [-1,1]).
    /// Used as render attachment, read as sampled texture.
    pub const NORMAL: TextureFormat = TextureFormat::Rgba16Float;

    /// Motion vectors format (2D UV-space motion).
    /// Written as render attachment in `GBuffer` pass, read as sampled texture in TAA.
    /// `Rg16Float` is fine here since we don't need storage binding for motion vectors.
    pub const MOTION: TextureFormat = TextureFormat::Rg16Float;

    /// Moments texture format (E\[Y\], E\[Y^2\] for variance tracking).
    /// Uses `Rgba16Float` for guaranteed storage texture compatibility.
    /// Stores moments in .xy channels, .zw unused.
    pub const MOMENTS: TextureFormat = TextureFormat::Rgba16Float;

    /// Reactive mask format (single channel, 0-1).
    /// Used as render attachment, read as sampled texture.
    pub const REACTIVE: TextureFormat = TextureFormat::R8Unorm;

    /// Checks if a texture format supports storage write on this device.
    ///
    /// Use this for runtime format selection when optimal formats may not be available.
    ///
    /// # Example
    /// ```ignore
    /// if texture_formats::supports_storage_write(&device, TextureFormat::Rg16Float) {
    ///     // Use optimal Rg16Float
    /// } else {
    ///     // Fall back to Rgba16Float
    /// }
    /// ```
    #[inline]
    #[must_use]
    pub fn supports_storage_write(device: &wgpu::Device, format: TextureFormat) -> bool {
        let features = device.features();
        let format_features = format.guaranteed_format_features(features);
        format_features
            .allowed_usages
            .contains(wgpu::TextureUsages::STORAGE_BINDING)
    }
}

use crate::hdr_target::HDR_TEXTURE_FORMAT;

/// Creates a history texture for TAA accumulation.
pub fn create_history_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("TAA History Texture {index}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING // For compute shader output
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Creates a motion vectors texture.
pub fn create_motion_texture(device: &Device, width: u32, height: u32) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("TAA Motion Vectors Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture_formats::MOTION,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST, // Allow clearing to zero
        view_formats: &[],
    })
}

/// Creates a linear depth texture (`R32Float`).
///
/// Used for depth-based disocclusion detection in AAA-style TAA.
pub fn create_depth_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("TAA Linear Depth Texture {index}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture_formats::DEPTH_LINEAR,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Creates a normal texture (`Rgba16Float`).
///
/// Stores view-space normals xyz in [-1,1] for disocclusion detection.
pub fn create_normal_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("TAA Normal Texture {index}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture_formats::NORMAL,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Creates a moments texture (`Rgba16Float` for storage compatibility).
///
/// Stores temporal moments (E[Y], E[Y^2]) in .xy for variance-guided clamping.
pub fn create_moments_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("TAA Moments Texture {index}")),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture_formats::MOMENTS,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING // For compute shader output
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Creates a reactive mask texture (`R8Unorm`).
///
/// Used to mark pixels that should bypass TAA (particles, transparents).
pub fn create_reactive_texture(device: &Device, width: u32, height: u32) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("TAA Reactive Mask Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture_formats::REACTIVE,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Creates a point (nearest) sampler for motion/depth/normal.
///
/// Using nearest sampling for these textures prevents edge bleeding.
pub fn create_point_sampler(device: &Device) -> Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("TAA Point Sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        lod_min_clamp: 0.0,
        lod_max_clamp: 0.0,
        compare: None,
        anisotropy_clamp: 1,
        border_color: None,
    })
}

/// Creates a linear sampler for color history sampling.
pub fn create_linear_sampler(device: &Device) -> Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("TAA Linear Sampler"),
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
    })
}

// =============================================================================
// Texture Clearing Helpers
// =============================================================================

/// Clears the motion vectors texture to zero.
///
/// This should be called when no motion vectors are available (static scene).
/// Zero motion vectors mean history is sampled at the same UV.
pub fn clear_motion_texture(queue: &Queue, texture: &Texture, width: u32, height: u32) {
    clear_texture_rg16(queue, texture, width, height);
}

/// Clears a texture with `Rg16Float` or similar 4-byte-per-pixel format to zero.
pub fn clear_texture_rg16(queue: &Queue, texture: &Texture, width: u32, height: u32) {
    let bytes_per_pixel = 4u32;
    let row_bytes = width * bytes_per_pixel;
    // WebGPU requires rows to be aligned to 256 bytes
    let aligned_row_bytes = (row_bytes + 255) & !255;
    let total_size = (aligned_row_bytes * height) as usize;

    let zeros = vec![0u8; total_size];

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zeros,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(aligned_row_bytes),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// Clears a texture with `R32Float` format to zero.
pub fn clear_texture_r32(queue: &Queue, texture: &Texture, width: u32, height: u32) {
    let bytes_per_pixel = 4u32; // R32Float = 4 bytes
    let row_bytes = width * bytes_per_pixel;
    let aligned_row_bytes = (row_bytes + 255) & !255;
    let total_size = (aligned_row_bytes * height) as usize;

    let zeros = vec![0u8; total_size];

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zeros,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(aligned_row_bytes),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// Clears a texture with `Rgba16Float` format to zero.
pub fn clear_texture_rgba16(queue: &Queue, texture: &Texture, width: u32, height: u32) {
    let bytes_per_pixel = 8u32; // Rgba16Float = 8 bytes
    let row_bytes = width * bytes_per_pixel;
    let aligned_row_bytes = (row_bytes + 255) & !255;
    let total_size = (aligned_row_bytes * height) as usize;

    let zeros = vec![0u8; total_size];

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zeros,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(aligned_row_bytes),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// Clears a texture with `R8Unorm` format to zero.
pub fn clear_texture_r8(queue: &Queue, texture: &Texture, width: u32, height: u32) {
    let bytes_per_pixel = 1u32; // R8Unorm = 1 byte
    let row_bytes = width * bytes_per_pixel;
    let aligned_row_bytes = (row_bytes + 255) & !255;
    let total_size = (aligned_row_bytes * height) as usize;

    let zeros = vec![0u8; total_size];

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &zeros,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(aligned_row_bytes),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}
