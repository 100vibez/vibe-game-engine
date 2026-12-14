//! Texture utility functions for creating default and fallback textures.
//!
//! This module provides utilities for creating simple GPU textures used as
//! fallbacks when actual textures are not available. These are essential for
//! PBR rendering pipelines that expect certain texture slots to be bound.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::texture_utils::{create_solid_color_texture, create_default_normal_texture};
//!
//! // Create a white fallback texture
//! let white_texture = create_solid_color_texture(&device, &queue, [255, 255, 255, 255]);
//!
//! // Create a flat normal map fallback
//! let normal_texture = create_default_normal_texture(&device, &queue);
//! ```

use crate::work::{CountedDevice, CountedQueue};
use wgpu::{Device, Queue, Texture, TextureDescriptor, TextureView};

/// Creates a 1x1 solid color texture.
///
/// This is useful as a fallback texture when a material doesn't have a specific
/// texture assigned. For example, a white texture can be multiplied with the
/// material's base color to get the correct result.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `queue` - The WebGPU queue for uploading texture data
/// * `color` - RGBA color values (0-255 each)
///
/// # Returns
///
/// A tuple containing the texture and its default view.
///
/// # Example
///
/// ```ignore
/// // White fallback for base color
/// let (white_tex, white_view) = create_solid_color_texture(
///     &device,
///     &queue,
///     [255, 255, 255, 255],
/// );
///
/// // Black fallback for emissive (no emission)
/// let (black_tex, black_view) = create_solid_color_texture(
///     &device,
///     &queue,
///     [0, 0, 0, 255],
/// );
/// ```
#[must_use]
pub fn create_solid_color_texture(
    device: &Device,
    queue: &Queue,
    color: [u8; 4],
) -> (Texture, TextureView) {
    let texture = device.make_texture(&TextureDescriptor {
        label: Some("Solid Color Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    queue.upload_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &color,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Creates a default 1x1 normal map texture representing a flat surface.
///
/// The color (128, 128, 255) in tangent-space normal mapping represents a
/// normal pointing straight up (0, 0, 1) after the conversion from \[0,1\] to \[-1,1\]:
/// - R: 128/255 * 2 - 1 = ~0 (X component)
/// - G: 128/255 * 2 - 1 = ~0 (Y component)
/// - B: 255/255 * 2 - 1 = 1 (Z component, pointing up)
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `queue` - The WebGPU queue for uploading texture data
///
/// # Returns
///
/// A tuple containing the normal texture and its default view.
///
/// # Example
///
/// ```ignore
/// let (normal_tex, normal_view) = create_default_normal_texture(&device, &queue);
/// ```
#[must_use]
pub fn create_default_normal_texture(device: &Device, queue: &Queue) -> (Texture, TextureView) {
    // Normal maps should be stored in linear space, not sRGB
    let texture = device.make_texture(&TextureDescriptor {
        label: Some("Default Normal Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm, // Linear, not sRGB
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    // (0.5, 0.5, 1.0) normalized = (128, 128, 255) in bytes
    // This represents a flat normal pointing straight up in tangent space
    let normal_color: [u8; 4] = [128, 128, 255, 255];

    queue.upload_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &normal_color,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Creates a default 1x1 metallic-roughness texture.
///
/// - R channel: roughness (0.5 = medium roughness)
/// - G channel: metalness (0.0 = dielectric)
/// - B and A channels: unused
///
/// Files have roughness in green and metalness in blue. Both are moved when a texture is
/// loaded, so that two channels are enough.
///
/// # Arguments
///
/// * `device` - The WebGPU device
/// * `queue` - The WebGPU queue for uploading texture data
///
/// # Returns
///
/// A tuple containing the metallic-roughness texture and its default view.
#[must_use]
pub fn create_default_metallic_roughness_texture(
    device: &Device,
    queue: &Queue,
) -> (Texture, TextureView) {
    let texture = device.make_texture(&TextureDescriptor {
        label: Some("Default Metallic-Roughness Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm, // Linear, not sRGB
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    // R: roughness (0.5 = 128), G: metalness (0.0 = 0), B and A: unused
    let mr_color: [u8; 4] = [128, 0, 0, 255];

    queue.upload_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &mr_color,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Creates a sampler for textures of materials.
///
/// With [`wgpu::FilterMode::Linear`], colours between texels are mixed, also between two sizes
/// of the texture, and surfaces that are seen at a flat angle stay sharp. With
/// [`wgpu::FilterMode::Nearest`], every colour is that of one texel. `edges` says what is
/// outside the texture, in both directions.
#[must_use]
pub fn create_material_sampler(
    device: &Device,
    filter: wgpu::FilterMode,
    edges: wgpu::AddressMode,
) -> wgpu::Sampler {
    // More than one sample along a flat angle is for linear filters only.
    let (mipmap_filter, anisotropy_clamp) = match filter {
        wgpu::FilterMode::Linear => (wgpu::MipmapFilterMode::Linear, 16),
        wgpu::FilterMode::Nearest => (wgpu::MipmapFilterMode::Nearest, 1),
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Material Sampler"),
        address_mode_u: edges,
        address_mode_v: edges,
        address_mode_w: edges,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter,
        lod_min_clamp: 0.0,
        lod_max_clamp: 100.0,
        compare: None,
        anisotropy_clamp,
        border_color: None,
    })
}

/// Holds the default fallback textures used when materials don't have textures assigned.
///
/// This struct is typically created once during renderer initialization and reused
/// for all materials that lack specific texture bindings.
pub struct DefaultTextures {
    /// White 1x1 texture for base color fallback.
    pub white_texture: Texture,
    /// View for the white texture.
    pub white_view: TextureView,
    /// Flat normal map (0, 0, 1) for normal fallback.
    pub normal_texture: Texture,
    /// View for the normal texture.
    pub normal_view: TextureView,
    /// Default metallic-roughness texture (metallic=0, roughness=0.5).
    pub metallic_roughness_texture: Texture,
    /// View for the metallic-roughness texture.
    pub metallic_roughness_view: TextureView,
    /// The sampler of textures without settings: linear, and repeating.
    pub sampler: wgpu::Sampler,
}

impl DefaultTextures {
    /// Returns the fallback views for a material without textures.
    #[must_use]
    pub fn material_views(&self) -> crate::pbr::MaterialTextureViews<'_> {
        let sampled = |view| crate::pbr::SampledView {
            view,
            sampler: &self.sampler,
        };
        crate::pbr::MaterialTextureViews {
            base_color: sampled(&self.white_view),
            metallic_roughness: sampled(&self.metallic_roughness_view),
            normal: sampled(&self.normal_view),
            emissive: sampled(&self.white_view),
            occlusion: sampled(&self.white_view),
        }
    }

    /// Creates all default fallback textures.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue for uploading texture data
    ///
    /// # Returns
    ///
    /// A `DefaultTextures` instance containing all fallback textures and sampler.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let (white_texture, white_view) =
            create_solid_color_texture(device, queue, [255, 255, 255, 255]);
        let (normal_texture, normal_view) = create_default_normal_texture(device, queue);
        let (metallic_roughness_texture, metallic_roughness_view) =
            create_default_metallic_roughness_texture(device, queue);
        let sampler =
            create_material_sampler(device, wgpu::FilterMode::Linear, wgpu::AddressMode::Repeat);

        Self {
            white_texture,
            white_view,
            normal_texture,
            normal_view,
            metallic_roughness_texture,
            metallic_roughness_view,
            sampler,
        }
    }
}

#[cfg(test)]
mod tests {
    // Note: These tests require a GPU device which isn't available in unit tests.
    // Integration tests should be added to verify texture creation works correctly.

    #[test]
    fn test_normal_color_values() {
        // Verify the normal color math:
        // (128, 128, 255) should decode to approximately (0, 0, 1)
        let r = 128u8 as f32 / 255.0 * 2.0 - 1.0;
        let g = 128u8 as f32 / 255.0 * 2.0 - 1.0;
        let b = 255u8 as f32 / 255.0 * 2.0 - 1.0;

        assert!((r - 0.0).abs() < 0.01, "X component should be ~0");
        assert!((g - 0.0).abs() < 0.01, "Y component should be ~0");
        assert!((b - 1.0).abs() < 0.01, "Z component should be ~1");
    }
}
