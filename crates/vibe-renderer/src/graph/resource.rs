//! Resource descriptors and registry for the render graph.
//!
//! This module provides descriptor types for GPU resources and a registry
//! for managing resources within the render graph.
//!
//! # Descriptors
//!
//! - [`TextureDesc`]: Describes a texture resource
//! - [`BufferDesc`]: Describes a buffer resource
//! - [`SamplerDesc`]: Describes a sampler resource
//!
//! # Registry
//!
//! The [`ResourceRegistry`] manages the lifecycle of render graph resources,
//! handling allocation, deallocation, and access to GPU resources.
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::{ResourceRegistry, TextureDesc, BufferDesc};
//! use wgpu::TextureFormat;
//!
//! let mut registry = ResourceRegistry::new();
//!
//! // Create a texture
//! let texture = registry.create_texture(&device, TextureDesc {
//!     label: Some("My Texture"),
//!     width: 1024,
//!     height: 1024,
//!     format: TextureFormat::Rgba8Unorm,
//!     ..Default::default()
//! });
//!
//! // Create a buffer
//! let buffer = registry.create_buffer(&device, BufferDesc {
//!     label: Some("My Buffer"),
//!     size: 1024,
//!     usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
//! });
//! ```

use std::borrow::Cow;

use wgpu::{
    AddressMode, Buffer, BufferDescriptor, BufferUsages, CompareFunction, Device, FilterMode,
    MipmapFilterMode, Sampler, SamplerDescriptor, Texture, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension,
};

use super::handle::{BufferHandle, Generation, SamplerHandle, TextureHandle};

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

/// Describes a sampler resource for the render graph.
///
/// This descriptor provides filtering and addressing modes for texture sampling.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::SamplerDesc;
/// use wgpu::{FilterMode, AddressMode};
///
/// let desc = SamplerDesc::linear_clamp();
/// ```
#[derive(Clone, Debug)]
pub struct SamplerDesc<'a> {
    /// Debug label for the sampler.
    pub label: Option<&'a str>,
    /// Magnification filter mode.
    pub mag_filter: FilterMode,
    /// Minification filter mode.
    pub min_filter: FilterMode,
    /// Mipmap filter mode.
    pub mipmap_filter: MipmapFilterMode,
    /// Address mode for U coordinate.
    pub address_mode_u: AddressMode,
    /// Address mode for V coordinate.
    pub address_mode_v: AddressMode,
    /// Address mode for W coordinate.
    pub address_mode_w: AddressMode,
    /// LOD clamp minimum.
    pub lod_min_clamp: f32,
    /// LOD clamp maximum.
    pub lod_max_clamp: f32,
    /// Comparison function for depth samplers.
    pub compare: Option<CompareFunction>,
    /// Anisotropic filtering level.
    pub anisotropy_clamp: u16,
}

impl Default for SamplerDesc<'_> {
    fn default() -> Self {
        Self {
            label: None,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 1,
        }
    }
}

impl SamplerDesc<'_> {
    /// Creates a sampler with linear filtering and clamp-to-edge addressing.
    #[must_use]
    pub fn linear_clamp() -> Self {
        Self::default()
    }

    /// Creates a sampler with linear filtering and repeat addressing.
    #[must_use]
    pub fn linear_repeat() -> Self {
        Self {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            address_mode_w: AddressMode::Repeat,
            ..Default::default()
        }
    }

    /// Creates a sampler with nearest (point) filtering.
    #[must_use]
    pub fn nearest() -> Self {
        Self {
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            ..Default::default()
        }
    }

    /// Creates a depth comparison sampler for shadow mapping.
    #[must_use]
    pub fn depth_compare() -> Self {
        Self {
            label: Some("Depth Compare Sampler"),
            compare: Some(CompareFunction::LessEqual),
            ..Default::default()
        }
    }

    /// Converts this descriptor to a wgpu `SamplerDescriptor`.
    #[must_use]
    pub fn to_wgpu(&self) -> SamplerDescriptor<'_> {
        SamplerDescriptor {
            label: self.label,
            address_mode_u: self.address_mode_u,
            address_mode_v: self.address_mode_v,
            address_mode_w: self.address_mode_w,
            mag_filter: self.mag_filter,
            min_filter: self.min_filter,
            mipmap_filter: self.mipmap_filter,
            lod_min_clamp: self.lod_min_clamp,
            lod_max_clamp: self.lod_max_clamp,
            compare: self.compare,
            anisotropy_clamp: self.anisotropy_clamp,
            border_color: None,
        }
    }

    /// Sets the label for this descriptor.
    #[must_use]
    pub fn with_label(mut self, label: &'static str) -> Self {
        self.label = Some(label);
        self
    }

    /// Sets anisotropic filtering level.
    #[must_use]
    pub fn with_anisotropy(mut self, level: u16) -> Self {
        self.anisotropy_clamp = level;
        self
    }
}

/// Internal storage for a texture resource.
#[derive(Debug)]
struct TextureEntry {
    /// The GPU texture.
    texture: Texture,
    /// Default view for the texture.
    view: TextureView,
    /// Current generation for this slot.
    generation: Generation,
    /// Whether this slot is currently in use.
    in_use: bool,
    /// Debug label.
    label: Cow<'static, str>,
}

/// Internal storage for a buffer resource.
#[derive(Debug)]
struct BufferEntry {
    /// The GPU buffer.
    buffer: Buffer,
    /// Current generation for this slot.
    generation: Generation,
    /// Whether this slot is currently in use.
    in_use: bool,
    /// Debug label.
    label: Cow<'static, str>,
}

/// Internal storage for a sampler resource.
#[derive(Debug)]
struct SamplerEntry {
    /// The GPU sampler.
    sampler: Sampler,
    /// Current generation for this slot.
    generation: Generation,
    /// Whether this slot is currently in use.
    in_use: bool,
    /// Debug label.
    label: Cow<'static, str>,
}

/// Registry for managing render graph resources.
///
/// The registry handles the allocation, deallocation, and access to GPU
/// resources used by the render graph. It uses generation counters to
/// safely detect stale handles.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::{ResourceRegistry, TextureDesc};
///
/// let mut registry = ResourceRegistry::new();
///
/// // Create a texture
/// let handle = registry.create_texture(&device, TextureDesc::hdr_target(1920, 1080));
///
/// // Access the texture
/// if let Some((texture, view)) = registry.get_texture(handle) {
///     // Use the texture
/// }
///
/// // Release when done
/// registry.release_texture(handle);
/// ```
#[derive(Debug, Default)]
pub struct ResourceRegistry {
    /// Stored textures.
    textures: Vec<TextureEntry>,
    /// Free texture slots.
    free_textures: Vec<u32>,
    /// Stored buffers.
    buffers: Vec<BufferEntry>,
    /// Free buffer slots.
    free_buffers: Vec<u32>,
    /// Stored samplers.
    samplers: Vec<SamplerEntry>,
    /// Free sampler slots.
    free_samplers: Vec<u32>,
}

impl ResourceRegistry {
    /// Creates a new empty resource registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new texture resource and returns a handle.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Texture descriptor
    ///
    /// # Returns
    ///
    /// A handle to the created texture.
    pub fn create_texture(&mut self, device: &Device, desc: TextureDesc<'_>) -> TextureHandle {
        let texture = device.create_texture(&desc.to_wgpu());
        let view = texture.create_view(&TextureViewDescriptor::default());
        let label: Cow<'static, str> = desc
            .label
            .map(|s| Cow::Owned(s.to_string()))
            .unwrap_or(Cow::Borrowed("Unnamed Texture"));

        if let Some(free_index) = self.free_textures.pop() {
            let entry = &mut self.textures[free_index as usize];
            entry.texture = texture;
            entry.view = view;
            entry.generation = entry.generation.wrapping_add(1);
            entry.in_use = true;
            entry.label = label;
            TextureHandle::new(free_index, entry.generation)
        } else {
            let index = self.textures.len() as u32;
            let generation = 1;
            self.textures.push(TextureEntry {
                texture,
                view,
                generation,
                in_use: true,
                label,
            });
            TextureHandle::new(index, generation)
        }
    }

    /// Creates a texture with a custom view descriptor.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Texture descriptor
    /// * `view_desc` - View descriptor for custom view configuration
    ///
    /// # Returns
    ///
    /// A handle to the created texture.
    pub fn create_texture_with_view(
        &mut self,
        device: &Device,
        desc: TextureDesc<'_>,
        view_desc: &TextureViewDescriptor<'_>,
    ) -> TextureHandle {
        let texture = device.create_texture(&desc.to_wgpu());
        let view = texture.create_view(view_desc);
        let label: Cow<'static, str> = desc
            .label
            .map(|s| Cow::Owned(s.to_string()))
            .unwrap_or(Cow::Borrowed("Unnamed Texture"));

        if let Some(free_index) = self.free_textures.pop() {
            let entry = &mut self.textures[free_index as usize];
            entry.texture = texture;
            entry.view = view;
            entry.generation = entry.generation.wrapping_add(1);
            entry.in_use = true;
            entry.label = label;
            TextureHandle::new(free_index, entry.generation)
        } else {
            let index = self.textures.len() as u32;
            let generation = 1;
            self.textures.push(TextureEntry {
                texture,
                view,
                generation,
                in_use: true,
                label,
            });
            TextureHandle::new(index, generation)
        }
    }

    /// Gets a texture and its view by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the texture
    ///
    /// # Returns
    ///
    /// The texture and view if the handle is valid, `None` otherwise.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<(&Texture, &TextureView)> {
        let entry = self.textures.get(handle.index() as usize)?;
        if entry.in_use && entry.generation == handle.generation() {
            Some((&entry.texture, &entry.view))
        } else {
            None
        }
    }

    /// Gets only the texture view by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the texture
    ///
    /// # Returns
    ///
    /// The texture view if the handle is valid, `None` otherwise.
    #[must_use]
    pub fn get_texture_view(&self, handle: TextureHandle) -> Option<&TextureView> {
        self.get_texture(handle).map(|(_, view)| view)
    }

    /// Releases a texture resource.
    ///
    /// The slot will be reused for future textures with an incremented generation.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the texture to release
    ///
    /// # Returns
    ///
    /// `true` if the texture was released, `false` if the handle was invalid.
    pub fn release_texture(&mut self, handle: TextureHandle) -> bool {
        if let Some(entry) = self.textures.get_mut(handle.index() as usize) {
            if entry.in_use && entry.generation == handle.generation() {
                entry.in_use = false;
                self.free_textures.push(handle.index());
                return true;
            }
        }
        false
    }

    /// Creates a new buffer resource and returns a handle.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Buffer descriptor
    ///
    /// # Returns
    ///
    /// A handle to the created buffer.
    pub fn create_buffer(&mut self, device: &Device, desc: BufferDesc<'_>) -> BufferHandle {
        let buffer = device.create_buffer(&desc.to_wgpu());
        let label: Cow<'static, str> = desc
            .label
            .map(|s| Cow::Owned(s.to_string()))
            .unwrap_or(Cow::Borrowed("Unnamed Buffer"));

        if let Some(free_index) = self.free_buffers.pop() {
            let entry = &mut self.buffers[free_index as usize];
            entry.buffer = buffer;
            entry.generation = entry.generation.wrapping_add(1);
            entry.in_use = true;
            entry.label = label;
            BufferHandle::new(free_index, entry.generation)
        } else {
            let index = self.buffers.len() as u32;
            let generation = 1;
            self.buffers.push(BufferEntry {
                buffer,
                generation,
                in_use: true,
                label,
            });
            BufferHandle::new(index, generation)
        }
    }

    /// Gets a buffer by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the buffer
    ///
    /// # Returns
    ///
    /// The buffer if the handle is valid, `None` otherwise.
    #[must_use]
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&Buffer> {
        let entry = self.buffers.get(handle.index() as usize)?;
        if entry.in_use && entry.generation == handle.generation() {
            Some(&entry.buffer)
        } else {
            None
        }
    }

    /// Releases a buffer resource.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the buffer to release
    ///
    /// # Returns
    ///
    /// `true` if the buffer was released, `false` if the handle was invalid.
    pub fn release_buffer(&mut self, handle: BufferHandle) -> bool {
        if let Some(entry) = self.buffers.get_mut(handle.index() as usize) {
            if entry.in_use && entry.generation == handle.generation() {
                entry.in_use = false;
                self.free_buffers.push(handle.index());
                return true;
            }
        }
        false
    }

    /// Creates a new sampler resource and returns a handle.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Sampler descriptor
    ///
    /// # Returns
    ///
    /// A handle to the created sampler.
    pub fn create_sampler(&mut self, device: &Device, desc: SamplerDesc<'_>) -> SamplerHandle {
        let sampler = device.create_sampler(&desc.to_wgpu());
        let label: Cow<'static, str> = desc
            .label
            .map(|s| Cow::Owned(s.to_string()))
            .unwrap_or(Cow::Borrowed("Unnamed Sampler"));

        if let Some(free_index) = self.free_samplers.pop() {
            let entry = &mut self.samplers[free_index as usize];
            entry.sampler = sampler;
            entry.generation = entry.generation.wrapping_add(1);
            entry.in_use = true;
            entry.label = label;
            SamplerHandle::new(free_index, entry.generation)
        } else {
            let index = self.samplers.len() as u32;
            let generation = 1;
            self.samplers.push(SamplerEntry {
                sampler,
                generation,
                in_use: true,
                label,
            });
            SamplerHandle::new(index, generation)
        }
    }

    /// Gets a sampler by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the sampler
    ///
    /// # Returns
    ///
    /// The sampler if the handle is valid, `None` otherwise.
    #[must_use]
    pub fn get_sampler(&self, handle: SamplerHandle) -> Option<&Sampler> {
        let entry = self.samplers.get(handle.index() as usize)?;
        if entry.in_use && entry.generation == handle.generation() {
            Some(&entry.sampler)
        } else {
            None
        }
    }

    /// Releases a sampler resource.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the sampler to release
    ///
    /// # Returns
    ///
    /// `true` if the sampler was released, `false` if the handle was invalid.
    pub fn release_sampler(&mut self, handle: SamplerHandle) -> bool {
        if let Some(entry) = self.samplers.get_mut(handle.index() as usize) {
            if entry.in_use && entry.generation == handle.generation() {
                entry.in_use = false;
                self.free_samplers.push(handle.index());
                return true;
            }
        }
        false
    }

    /// Returns the number of active textures.
    #[must_use]
    pub fn texture_count(&self) -> usize {
        self.textures.iter().filter(|e| e.in_use).count()
    }

    /// Returns the number of active buffers.
    #[must_use]
    pub fn buffer_count(&self) -> usize {
        self.buffers.iter().filter(|e| e.in_use).count()
    }

    /// Returns the number of active samplers.
    #[must_use]
    pub fn sampler_count(&self) -> usize {
        self.samplers.iter().filter(|e| e.in_use).count()
    }

    /// Clears all resources from the registry.
    ///
    /// This releases all GPU resources and resets the registry to an empty state.
    pub fn clear(&mut self) {
        self.textures.clear();
        self.free_textures.clear();
        self.buffers.clear();
        self.free_buffers.clear();
        self.samplers.clear();
        self.free_samplers.clear();
    }
}

/// Describes a texture view to be created from a texture.
///
/// This is used when passes need specific views into textures,
/// such as specific mip levels or array layers.
#[derive(Clone, Debug)]
pub struct TextureViewDesc<'a> {
    /// Debug label.
    pub label: Option<&'a str>,
    /// Format of the view (can differ from texture for reinterpretation).
    pub format: Option<TextureFormat>,
    /// View dimension.
    pub dimension: Option<TextureViewDimension>,
    /// Base mip level.
    pub base_mip_level: u32,
    /// Number of mip levels.
    pub mip_level_count: Option<u32>,
    /// Base array layer.
    pub base_array_layer: u32,
    /// Number of array layers.
    pub array_layer_count: Option<u32>,
}

impl Default for TextureViewDesc<'_> {
    fn default() -> Self {
        Self {
            label: None,
            format: None,
            dimension: None,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        }
    }
}

impl TextureViewDesc<'_> {
    /// Converts to a wgpu TextureViewDescriptor.
    #[must_use]
    pub fn to_wgpu(&self) -> TextureViewDescriptor<'_> {
        TextureViewDescriptor {
            label: self.label,
            format: self.format,
            dimension: self.dimension,
            aspect: wgpu::TextureAspect::All,
            base_mip_level: self.base_mip_level,
            mip_level_count: self.mip_level_count,
            base_array_layer: self.base_array_layer,
            array_layer_count: self.array_layer_count,
            usage: None,
        }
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

    #[test]
    fn test_sampler_desc_linear_clamp() {
        let desc = SamplerDesc::linear_clamp();
        assert_eq!(desc.mag_filter, FilterMode::Linear);
        assert_eq!(desc.address_mode_u, AddressMode::ClampToEdge);
    }

    #[test]
    fn test_sampler_desc_nearest() {
        let desc = SamplerDesc::nearest();
        assert_eq!(desc.mag_filter, FilterMode::Nearest);
        assert_eq!(desc.min_filter, FilterMode::Nearest);
    }

    #[test]
    fn test_sampler_desc_depth_compare() {
        let desc = SamplerDesc::depth_compare();
        assert!(desc.compare.is_some());
        assert_eq!(desc.compare, Some(CompareFunction::LessEqual));
    }

    #[test]
    fn test_resource_registry_new() {
        let registry = ResourceRegistry::new();
        assert_eq!(registry.texture_count(), 0);
        assert_eq!(registry.buffer_count(), 0);
        assert_eq!(registry.sampler_count(), 0);
    }
}
