//! What a pass is given while it runs: the device, the encoder and the resources of the graph.

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{Buffer, Device, Queue, Texture, TextureView};

use super::handle::{BufferHandle, TextureHandle};
use super::pass::{ComputePassDesc, RenderPassDesc};

/// Texture resource entry used during graph execution.
#[derive(Clone, Debug)]
pub struct TextureResource {
    /// Underlying texture (available for transient resources).
    pub texture: Option<Arc<Texture>>,
    /// Default view for the texture.
    pub view: Arc<TextureView>,
}

/// Execution context for render passes.
///
/// This context is provided to render pass callbacks and gives access to
/// GPU resources needed for rendering.
pub struct RenderPassExecutionContext<'a> {
    /// The WebGPU device.
    pub device: &'a Device,
    /// The WebGPU queue.
    pub queue: &'a Queue,
    /// The command encoder.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Texture views indexed by handle.
    pub textures: &'a HashMap<TextureHandle, TextureResource>,
    /// Buffers indexed by handle.
    pub buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
    /// The render pass descriptor.
    pub pass_desc: &'a RenderPassDesc,
}

impl<'a> RenderPassExecutionContext<'a> {
    /// Gets a texture view by handle.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<&TextureView> {
        self.textures
            .get(&handle)
            .map(|resource| resource.view.as_ref())
    }

    /// Gets the texture resource by handle.
    #[must_use]
    pub fn get_texture_resource(&self, handle: TextureHandle) -> Option<&TextureResource> {
        self.textures.get(&handle)
    }

    /// Gets the underlying texture by handle if available.
    #[must_use]
    pub fn get_texture_object(&self, handle: TextureHandle) -> Option<&Texture> {
        self.textures
            .get(&handle)
            .and_then(|resource| resource.texture.as_deref())
    }

    /// Gets a buffer by handle.
    #[must_use]
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&Buffer> {
        self.buffers.get(&handle).map(|b| b.as_ref())
    }
}

/// Execution context for compute passes.
///
/// This context is provided to compute pass callbacks and gives access to
/// GPU resources needed for compute operations.
pub struct ComputePassExecutionContext<'a> {
    /// The WebGPU device.
    pub device: &'a Device,
    /// The WebGPU queue.
    pub queue: &'a Queue,
    /// The command encoder.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Texture views indexed by handle.
    pub textures: &'a HashMap<TextureHandle, TextureResource>,
    /// Buffers indexed by handle.
    pub buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
    /// The compute pass descriptor.
    pub pass_desc: &'a ComputePassDesc,
}

impl<'a> ComputePassExecutionContext<'a> {
    /// Gets a texture view by handle.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<&TextureView> {
        self.textures
            .get(&handle)
            .map(|resource| resource.view.as_ref())
    }

    /// Gets the texture resource by handle.
    #[must_use]
    pub fn get_texture_resource(&self, handle: TextureHandle) -> Option<&TextureResource> {
        self.textures.get(&handle)
    }

    /// Gets the underlying texture by handle if available.
    #[must_use]
    pub fn get_texture_object(&self, handle: TextureHandle) -> Option<&Texture> {
        self.textures
            .get(&handle)
            .and_then(|resource| resource.texture.as_deref())
    }

    /// Gets a buffer by handle.
    #[must_use]
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&Buffer> {
        self.buffers.get(&handle).map(|b| b.as_ref())
    }
}
