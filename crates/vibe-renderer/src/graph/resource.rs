//! Resource descriptors for the render graph.
//!
//! - [`TextureDesc`]: Describes a texture resource
//! - [`BufferDesc`]: Describes a buffer resource

use wgpu::{
    BufferDescriptor, BufferUsages, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages,
};

/// Describes a texture resource for the render graph.
///
/// This descriptor mirrors wgpu's `TextureDescriptor` but uses simpler types
/// for easier construction. It provides all the information needed to create
/// a GPU texture.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::TextureDesc;
/// use wgpu::TextureFormat;
///
/// let desc = TextureDesc {
///     label: Some("HDR Target"),
///     width: 1920,
///     height: 1080,
///     depth_or_array_layers: 1,
///     format: TextureFormat::Rgba16Float,
///     usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
///     mip_level_count: 1,
///     sample_count: 1,
///     dimension: wgpu::TextureDimension::D2,
/// };
/// ```
#[derive(Clone, Debug)]
pub struct TextureDesc<'a> {
    /// Debug label for the texture.
    pub label: Option<&'a str>,
    /// Width of the texture in pixels.
    pub width: u32,
    /// Height of the texture in pixels.
    pub height: u32,
    /// Depth or number of array layers.
    pub depth_or_array_layers: u32,
    /// Texture format.
    pub format: TextureFormat,
    /// Texture usage flags.
    pub usage: TextureUsages,
    /// Number of mip levels.
    pub mip_level_count: u32,
    /// Number of samples for multisampling.
    pub sample_count: u32,
    /// Texture dimension (1D, 2D, 3D).
    pub dimension: TextureDimension,
}

impl Default for TextureDesc<'_> {
    fn default() -> Self {
        Self {
            label: None,
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
        }
    }
}

impl TextureDesc<'_> {
    /// Creates a new 2D texture descriptor with common defaults.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels
    /// * `height` - Height in pixels
    /// * `format` - Texture format
    ///
    /// # Returns
    ///
    /// A texture descriptor with default usage flags for render attachment and sampling.
    #[must_use]
    pub fn new_2d(width: u32, height: u32, format: TextureFormat) -> Self {
        Self {
            width,
            height,
            format,
            ..Default::default()
        }
    }

    /// Creates a descriptor for an HDR render target.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels
    /// * `height` - Height in pixels
    ///
    /// # Returns
    ///
    /// A texture descriptor configured for HDR rendering (`Rgba16Float`).
    #[must_use]
    pub fn hdr_target(width: u32, height: u32) -> Self {
        Self {
            label: Some("HDR Render Target"),
            width,
            height,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            ..Default::default()
        }
    }

    /// Creates a descriptor for a depth buffer.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels
    /// * `height` - Height in pixels
    ///
    /// # Returns
    ///
    /// A texture descriptor configured for depth testing (`Depth32Float`).
    #[must_use]
    pub fn depth_buffer(width: u32, height: u32) -> Self {
        Self {
            label: Some("Depth Buffer"),
            width,
            height,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            ..Default::default()
        }
    }

    /// Creates a descriptor for a storage texture (compute shader output).
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels
    /// * `height` - Height in pixels
    /// * `format` - Texture format
    ///
    /// # Returns
    ///
    /// A texture descriptor configured for storage usage.
    #[must_use]
    pub fn storage(width: u32, height: u32, format: TextureFormat) -> Self {
        Self {
            width,
            height,
            format,
            usage: TextureUsages::STORAGE_BINDING
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
            ..Default::default()
        }
    }

    /// Converts this descriptor to a wgpu `TextureDescriptor`.
    #[must_use]
    pub fn to_wgpu(&self) -> TextureDescriptor<'_> {
        TextureDescriptor {
            label: self.label,
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: self.depth_or_array_layers,
            },
            mip_level_count: self.mip_level_count,
            sample_count: self.sample_count,
            dimension: self.dimension,
            format: self.format,
            usage: self.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }
    }

    /// Sets the label for this descriptor.
    #[must_use]
    pub fn with_label(mut self, label: &'static str) -> Self {
        self.label = Some(label);
        self
    }

    /// Sets the usage flags for this descriptor.
    #[must_use]
    pub fn with_usage(mut self, usage: TextureUsages) -> Self {
        self.usage = usage;
        self
    }

    /// Sets the mip level count for this descriptor.
    #[must_use]
    pub fn with_mip_levels(mut self, count: u32) -> Self {
        self.mip_level_count = count;
        self
    }

    /// Sets the sample count for multisampling.
    #[must_use]
    pub fn with_sample_count(mut self, count: u32) -> Self {
        self.sample_count = count;
        self
    }
}

/// Describes a buffer resource for the render graph.
///
/// This descriptor provides all the information needed to create a GPU buffer.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::BufferDesc;
/// use wgpu::BufferUsages;
///
/// let desc = BufferDesc {
///     label: Some("Camera Uniform"),
///     size: 256,
///     usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
/// };
/// ```
#[derive(Clone, Debug)]
pub struct BufferDesc<'a> {
    /// Debug label for the buffer.
    pub label: Option<&'a str>,
    /// Size of the buffer in bytes.
    pub size: u64,
    /// Buffer usage flags.
    pub usage: BufferUsages,
}

impl Default for BufferDesc<'_> {
    fn default() -> Self {
        Self {
            label: None,
            size: 0,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        }
    }
}

impl BufferDesc<'_> {
    /// Creates a new uniform buffer descriptor.
    ///
    /// # Arguments
    ///
    /// * `size` - Size in bytes
    ///
    /// # Returns
    ///
    /// A buffer descriptor configured for uniform usage.
    #[must_use]
    pub fn uniform(size: u64) -> Self {
        Self {
            label: Some("Uniform Buffer"),
            size,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        }
    }

    /// Creates a new storage buffer descriptor.
    ///
    /// # Arguments
    ///
    /// * `size` - Size in bytes
    ///
    /// # Returns
    ///
    /// A buffer descriptor configured for storage usage.
    #[must_use]
    pub fn storage(size: u64) -> Self {
        Self {
            label: Some("Storage Buffer"),
            size,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
        }
    }

    /// Creates a new vertex buffer descriptor.
    ///
    /// # Arguments
    ///
    /// * `size` - Size in bytes
    ///
    /// # Returns
    ///
    /// A buffer descriptor configured for vertex usage.
    #[must_use]
    pub fn vertex(size: u64) -> Self {
        Self {
            label: Some("Vertex Buffer"),
            size,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        }
    }

    /// Creates a new index buffer descriptor.
    ///
    /// # Arguments
    ///
    /// * `size` - Size in bytes
    ///
    /// # Returns
    ///
    /// A buffer descriptor configured for index usage.
    #[must_use]
    pub fn index(size: u64) -> Self {
        Self {
            label: Some("Index Buffer"),
            size,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
        }
    }

    /// Converts this descriptor to a wgpu `BufferDescriptor`.
    #[must_use]
    pub fn to_wgpu(&self) -> BufferDescriptor<'_> {
        BufferDescriptor {
            label: self.label,
            size: self.size,
            usage: self.usage,
            mapped_at_creation: false,
        }
    }

    /// Sets the label for this descriptor.
    #[must_use]
    pub fn with_label(mut self, label: &'static str) -> Self {
        self.label = Some(label);
        self
    }

    /// Sets the usage flags for this descriptor.
    #[must_use]
    pub fn with_usage(mut self, usage: BufferUsages) -> Self {
        self.usage = usage;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_desc_defaults() {
        let desc = TextureDesc::default();
        assert_eq!(desc.width, 1);
        assert_eq!(desc.height, 1);
        assert_eq!(desc.depth_or_array_layers, 1);
        assert_eq!(desc.format, TextureFormat::Rgba8Unorm);
        assert_eq!(desc.mip_level_count, 1);
        assert_eq!(desc.sample_count, 1);
    }

    #[test]
    fn test_texture_desc_new_2d() {
        let desc = TextureDesc::new_2d(1920, 1080, TextureFormat::Rgba16Float);
        assert_eq!(desc.width, 1920);
        assert_eq!(desc.height, 1080);
        assert_eq!(desc.format, TextureFormat::Rgba16Float);
    }

    #[test]
    fn test_texture_desc_hdr_target() {
        let desc = TextureDesc::hdr_target(1920, 1080);
        assert_eq!(desc.format, TextureFormat::Rgba16Float);
        assert!(desc.usage.contains(TextureUsages::RENDER_ATTACHMENT));
        assert!(desc.usage.contains(TextureUsages::TEXTURE_BINDING));
    }

    #[test]
    fn test_texture_desc_depth_buffer() {
        let desc = TextureDesc::depth_buffer(1920, 1080);
        assert_eq!(desc.format, TextureFormat::Depth32Float);
    }

    #[test]
    fn test_buffer_desc_uniform() {
        let desc = BufferDesc::uniform(256);
        assert_eq!(desc.size, 256);
        assert!(desc.usage.contains(BufferUsages::UNIFORM));
        assert!(desc.usage.contains(BufferUsages::COPY_DST));
    }

    #[test]
    fn test_buffer_desc_storage() {
        let desc = BufferDesc::storage(1024);
        assert_eq!(desc.size, 1024);
        assert!(desc.usage.contains(BufferUsages::STORAGE));
    }
}
