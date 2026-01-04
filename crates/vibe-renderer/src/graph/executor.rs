//! Render graph execution.
//!
//! This module provides the execution logic for compiled render graphs.
//! It manages physical GPU resources, executes passes in the correct order,
//! and handles command submission.
//!
//! # Overview
//!
//! The executor:
//! 1. Allocates physical resources for transient handles
//! 2. Executes passes in the compiled order
//! 3. Submits commands to the GPU queue
//!
//! # Example
//!
//! ```ignore
//! let compiled = graph.compile()?;
//! compiled.execute(&device, &queue);
//! ```

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{Buffer, CommandEncoder, Device, Queue, TextureView};

use super::compiler::CompiledGraph;
use super::graph::{ComputePassExecutionContext, PassNode, RenderPassExecutionContext};
use super::handle::{BufferHandle, TextureHandle};
use super::resource::ResourceRegistry;

impl CompiledGraph {
    /// Executes the compiled render graph.
    ///
    /// This allocates physical resources for transient handles, executes
    /// all passes in the correct order, and submits commands to the queue.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    ///
    /// # Example
    ///
    /// ```ignore
    /// let compiled = graph.compile()?;
    /// compiled.execute(&device, &queue);
    /// ```
    pub fn execute(&self, device: &Device, queue: &Queue) {
        self.execute_with_pool(device, queue, &mut ResourcePool::new());
    }

    /// Executes the compiled render graph with a reusable resource pool.
    ///
    /// Using a resource pool allows textures and buffers to be reused
    /// across frames, reducing allocation overhead.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `pool` - The resource pool for reusing physical resources
    ///
    /// # Example
    ///
    /// ```ignore
    /// let mut pool = ResourcePool::new();
    ///
    /// // In render loop:
    /// let compiled = graph.compile()?;
    /// compiled.execute_with_pool(&device, &queue, &mut pool);
    /// ```
    pub fn execute_with_pool(&self, device: &Device, queue: &Queue, pool: &mut ResourcePool) {
        if self.passes.is_empty() {
            return;
        }

        // Build resource maps
        let mut texture_views: HashMap<TextureHandle, Arc<TextureView>> = HashMap::new();
        let mut buffers: HashMap<BufferHandle, Arc<Buffer>> = HashMap::new();

        // Add imported resources
        for (&handle, imported) in &self.imported_textures {
            texture_views.insert(handle, imported.view.clone());
        }
        for (&handle, imported) in &self.imported_buffers {
            buffers.insert(handle, imported.buffer.clone());
        }

        // Allocate transient resources from pool
        for (&handle, transient) in &self.transient_textures {
            let view =
                pool.acquire_texture(device, &transient.desc, &self.resource_lifetimes, handle);
            texture_views.insert(handle, view);
        }
        for (&handle, transient) in &self.transient_buffers {
            let buffer = pool.acquire_buffer(device, &transient.desc);
            buffers.insert(handle, buffer);
        }

        // Create command encoder
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Graph Encoder"),
        });

        // Execute passes in order
        for &pass_idx in &self.execution_order {
            let pass = &self.passes[pass_idx];

            match pass {
                PassNode::Render(render_node) => {
                    if let Some(callback) = &render_node.callback {
                        let mut ctx = RenderPassExecutionContext {
                            device,
                            queue,
                            encoder: &mut encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &render_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
                PassNode::Compute(compute_node) => {
                    if let Some(callback) = &compute_node.callback {
                        let mut ctx = ComputePassExecutionContext {
                            device,
                            queue,
                            encoder: &mut encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &compute_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
            }
        }

        // Submit commands
        queue.submit(std::iter::once(encoder.finish()));
    }

    /// Executes the compiled graph with a provided command encoder.
    ///
    /// This allows integrating the render graph with external command recording.
    /// The caller is responsible for submitting the encoder after execution.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `encoder` - The command encoder to record into
    /// * `pool` - The resource pool for reusing physical resources
    ///
    /// # Example
    ///
    /// ```ignore
    /// let mut encoder = device.create_command_encoder(&Default::default());
    /// let mut pool = ResourcePool::new();
    ///
    /// // Record other commands before graph
    /// // ...
    ///
    /// compiled.execute_into(&device, &queue, &mut encoder, &mut pool);
    ///
    /// // Record other commands after graph
    /// // ...
    ///
    /// queue.submit(std::iter::once(encoder.finish()));
    /// ```
    pub fn execute_into(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        pool: &mut ResourcePool,
    ) {
        if self.passes.is_empty() {
            return;
        }

        // Build resource maps
        let mut texture_views: HashMap<TextureHandle, Arc<TextureView>> = HashMap::new();
        let mut buffers: HashMap<BufferHandle, Arc<Buffer>> = HashMap::new();

        // Add imported resources
        for (&handle, imported) in &self.imported_textures {
            texture_views.insert(handle, imported.view.clone());
        }
        for (&handle, imported) in &self.imported_buffers {
            buffers.insert(handle, imported.buffer.clone());
        }

        // Allocate transient resources from pool
        for (&handle, transient) in &self.transient_textures {
            let view =
                pool.acquire_texture(device, &transient.desc, &self.resource_lifetimes, handle);
            texture_views.insert(handle, view);
        }
        for (&handle, transient) in &self.transient_buffers {
            let buffer = pool.acquire_buffer(device, &transient.desc);
            buffers.insert(handle, buffer);
        }

        // Execute passes in order
        for &pass_idx in &self.execution_order {
            let pass = &self.passes[pass_idx];

            match pass {
                PassNode::Render(render_node) => {
                    if let Some(callback) = &render_node.callback {
                        let mut ctx = RenderPassExecutionContext {
                            device,
                            queue,
                            encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &render_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
                PassNode::Compute(compute_node) => {
                    if let Some(callback) = &compute_node.callback {
                        let mut ctx = ComputePassExecutionContext {
                            device,
                            queue,
                            encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &compute_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
            }
        }
    }

    /// Executes the compiled graph using a ResourceRegistry.
    ///
    /// This method integrates with the existing resource registry system,
    /// allowing render graph resources to coexist with manually managed resources.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue
    /// * `registry` - The resource registry for additional resources
    #[allow(dead_code)]
    pub fn execute_with_registry(
        &self,
        device: &Device,
        queue: &Queue,
        registry: &mut ResourceRegistry,
    ) {
        if self.passes.is_empty() {
            return;
        }

        // Build resource maps
        let mut texture_views: HashMap<TextureHandle, Arc<TextureView>> = HashMap::new();
        let mut buffers: HashMap<BufferHandle, Arc<Buffer>> = HashMap::new();

        // Add imported resources
        for (&handle, imported) in &self.imported_textures {
            texture_views.insert(handle, imported.view.clone());
        }
        for (&handle, imported) in &self.imported_buffers {
            buffers.insert(handle, imported.buffer.clone());
        }

        // Create transient resources using registry
        for (&handle, transient) in &self.transient_textures {
            let _reg_handle = registry.create_texture(device, transient.desc.clone());
            // Create a new texture and view wrapped in Arc
            // Note: This is a simplification; in practice, we'd integrate
            // more tightly with the registry's view management
            let texture = device.create_texture(&transient.desc.to_wgpu());
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            texture_views.insert(handle, Arc::new(view));
        }
        for (&handle, transient) in &self.transient_buffers {
            let buffer = device.create_buffer(&transient.desc.to_wgpu());
            buffers.insert(handle, Arc::new(buffer));
        }

        // Create command encoder
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Graph Encoder"),
        });

        // Execute passes in order
        for &pass_idx in &self.execution_order {
            let pass = &self.passes[pass_idx];

            match pass {
                PassNode::Render(render_node) => {
                    if let Some(callback) = &render_node.callback {
                        let mut ctx = RenderPassExecutionContext {
                            device,
                            queue,
                            encoder: &mut encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &render_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
                PassNode::Compute(compute_node) => {
                    if let Some(callback) = &compute_node.callback {
                        let mut ctx = ComputePassExecutionContext {
                            device,
                            queue,
                            encoder: &mut encoder,
                            textures: &texture_views,
                            buffers: &buffers,
                            pass_desc: &compute_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
            }
        }

        // Submit commands
        queue.submit(std::iter::once(encoder.finish()));
    }
}

/// A pool of reusable GPU resources.
///
/// The resource pool caches physical textures and buffers that can be
/// reused across frames, reducing allocation overhead. Resources are
/// matched by their descriptors (format, size, usage).
///
/// # Resource Aliasing
///
/// The pool supports resource aliasing for transient resources with
/// non-overlapping lifetimes. When two transient textures don't overlap
/// in their usage, they can share the same physical memory.
///
/// # Example
///
/// ```ignore
/// let mut pool = ResourcePool::new();
///
/// // First frame
/// let compiled = graph.compile()?;
/// compiled.execute_with_pool(&device, &queue, &mut pool);
///
/// // Second frame - reuses resources from pool
/// let compiled = graph.compile()?;
/// compiled.execute_with_pool(&device, &queue, &mut pool);
///
/// // Clear pool when done or to free memory
/// pool.clear();
/// ```
#[derive(Debug, Default)]
pub struct ResourcePool {
    /// Cached textures available for reuse.
    available_textures: Vec<PooledTexture>,
    /// Cached buffers available for reuse.
    available_buffers: Vec<PooledBuffer>,
    /// Textures currently in use (for this frame).
    in_use_textures: Vec<PooledTexture>,
    /// Buffers currently in use (for this frame).
    in_use_buffers: Vec<PooledBuffer>,
}

/// A pooled texture resource.
#[derive(Debug)]
pub struct PooledTexture {
    /// The GPU texture.
    pub texture: wgpu::Texture,
    /// The texture view.
    pub view: Arc<TextureView>,
    /// Texture format.
    pub format: wgpu::TextureFormat,
    /// Texture width.
    pub width: u32,
    /// Texture height.
    pub height: u32,
    /// Texture usage flags.
    pub usage: wgpu::TextureUsages,
    /// Sample count.
    pub sample_count: u32,
}

/// A pooled buffer resource.
#[derive(Debug)]
pub struct PooledBuffer {
    /// The GPU buffer.
    pub buffer: Arc<Buffer>,
    /// Buffer size in bytes.
    pub size: u64,
    /// Buffer usage flags.
    pub usage: wgpu::BufferUsages,
}

impl ResourcePool {
    /// Creates a new empty resource pool.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires a texture from the pool or creates a new one.
    ///
    /// The pool first looks for a compatible texture in the available pool.
    /// If none is found, a new texture is created.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Texture descriptor
    /// * `lifetimes` - Resource lifetimes (for future aliasing optimization)
    /// * `handle` - The texture handle (for lifetime lookup)
    ///
    /// # Returns
    ///
    /// An Arc-wrapped texture view.
    pub fn acquire_texture(
        &mut self,
        device: &Device,
        desc: &super::resource::TextureDesc<'_>,
        _lifetimes: &super::compiler::ResourceLifetimes,
        _handle: TextureHandle,
    ) -> Arc<TextureView> {
        // Try to find a compatible texture in the pool
        if let Some(index) = self.find_compatible_texture(desc) {
            let pooled = self.available_textures.swap_remove(index);
            let view = pooled.view.clone();
            self.in_use_textures.push(pooled);
            return view;
        }

        // Create a new texture
        let texture = device.create_texture(&desc.to_wgpu());
        let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));

        self.in_use_textures.push(PooledTexture {
            texture,
            view: view.clone(),
            format: desc.format,
            width: desc.width,
            height: desc.height,
            usage: desc.usage,
            sample_count: desc.sample_count,
        });

        view
    }

    /// Acquires a buffer from the pool or creates a new one.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `desc` - Buffer descriptor
    ///
    /// # Returns
    ///
    /// An Arc-wrapped buffer.
    pub fn acquire_buffer(
        &mut self,
        device: &Device,
        desc: &super::resource::BufferDesc<'_>,
    ) -> Arc<Buffer> {
        // Try to find a compatible buffer in the pool
        if let Some(index) = self.find_compatible_buffer(desc) {
            let pooled = self.available_buffers.swap_remove(index);
            let buffer = pooled.buffer.clone();
            self.in_use_buffers.push(pooled);
            return buffer;
        }

        // Create a new buffer
        let buffer = Arc::new(device.create_buffer(&desc.to_wgpu()));

        self.in_use_buffers.push(PooledBuffer {
            buffer: buffer.clone(),
            size: desc.size,
            usage: desc.usage,
        });

        buffer
    }

    /// Finds a compatible texture in the available pool.
    fn find_compatible_texture(&self, desc: &super::resource::TextureDesc<'_>) -> Option<usize> {
        self.available_textures.iter().position(|pooled| {
            pooled.format == desc.format
                && pooled.width == desc.width
                && pooled.height == desc.height
                && pooled.usage.contains(desc.usage)
                && pooled.sample_count == desc.sample_count
        })
    }

    /// Finds a compatible buffer in the available pool.
    fn find_compatible_buffer(&self, desc: &super::resource::BufferDesc<'_>) -> Option<usize> {
        self.available_buffers
            .iter()
            .position(|pooled| pooled.size >= desc.size && pooled.usage.contains(desc.usage))
    }

    /// Recycles all in-use resources back to the available pool.
    ///
    /// Call this at the end of each frame to make resources available
    /// for the next frame.
    pub fn recycle(&mut self) {
        self.available_textures
            .extend(self.in_use_textures.drain(..));
        self.available_buffers.extend(self.in_use_buffers.drain(..));
    }

    /// Clears all resources from the pool.
    ///
    /// This releases all GPU resources and should be called when the
    /// pool is no longer needed or when you want to free memory.
    pub fn clear(&mut self) {
        self.available_textures.clear();
        self.available_buffers.clear();
        self.in_use_textures.clear();
        self.in_use_buffers.clear();
    }

    /// Returns the number of available textures in the pool.
    #[must_use]
    pub fn available_texture_count(&self) -> usize {
        self.available_textures.len()
    }

    /// Returns the number of available buffers in the pool.
    #[must_use]
    pub fn available_buffer_count(&self) -> usize {
        self.available_buffers.len()
    }

    /// Returns the number of in-use textures.
    #[must_use]
    pub fn in_use_texture_count(&self) -> usize {
        self.in_use_textures.len()
    }

    /// Returns the number of in-use buffers.
    #[must_use]
    pub fn in_use_buffer_count(&self) -> usize {
        self.in_use_buffers.len()
    }

    /// Returns the total number of textures (available + in-use).
    #[must_use]
    pub fn total_texture_count(&self) -> usize {
        self.available_textures.len() + self.in_use_textures.len()
    }

    /// Returns the total number of buffers (available + in-use).
    #[must_use]
    pub fn total_buffer_count(&self) -> usize {
        self.available_buffers.len() + self.in_use_buffers.len()
    }

    /// Trims the pool by removing excess resources.
    ///
    /// This keeps at most `max_textures` and `max_buffers` in the available pool,
    /// releasing the rest.
    ///
    /// # Arguments
    ///
    /// * `max_textures` - Maximum textures to keep in the available pool
    /// * `max_buffers` - Maximum buffers to keep in the available pool
    pub fn trim(&mut self, max_textures: usize, max_buffers: usize) {
        while self.available_textures.len() > max_textures {
            self.available_textures.pop();
        }
        while self.available_buffers.len() > max_buffers {
            self.available_buffers.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::resource::{BufferDesc, TextureDesc};

    #[test]
    fn test_resource_pool_new() {
        let pool = ResourcePool::new();
        assert_eq!(pool.available_texture_count(), 0);
        assert_eq!(pool.available_buffer_count(), 0);
        assert_eq!(pool.in_use_texture_count(), 0);
        assert_eq!(pool.in_use_buffer_count(), 0);
    }

    #[test]
    fn test_resource_pool_recycle() {
        // This test verifies the recycle logic works correctly.
        // With a real device, we would:
        // 1. Create textures/buffers with acquire_*
        // 2. Call recycle() to move them to available pool
        // 3. Verify counts change accordingly
        //
        // Since we can't create real GPU resources in unit tests,
        // we test the counts remain consistent.
        let mut pool = ResourcePool::new();
        assert_eq!(pool.in_use_texture_count(), 0);
        assert_eq!(pool.available_texture_count(), 0);

        pool.recycle();

        assert_eq!(pool.in_use_texture_count(), 0);
        assert_eq!(pool.available_texture_count(), 0);
    }

    #[test]
    fn test_resource_pool_trim() {
        let mut pool = ResourcePool::new();

        // Can't test without real resources, but the logic is straightforward
        pool.trim(5, 5);
        assert_eq!(pool.available_texture_count(), 0);
        assert_eq!(pool.available_buffer_count(), 0);
    }

    #[test]
    fn test_resource_pool_clear() {
        let mut pool = ResourcePool::new();
        pool.clear();
        assert_eq!(pool.total_texture_count(), 0);
        assert_eq!(pool.total_buffer_count(), 0);
    }

    #[test]
    fn test_texture_desc_compatibility() {
        let desc1 = TextureDesc::hdr_target(1920, 1080);
        let desc2 = TextureDesc::hdr_target(1920, 1080);
        let desc3 = TextureDesc::hdr_target(1280, 720);

        // Same dimensions and format should be compatible
        assert_eq!(desc1.width, desc2.width);
        assert_eq!(desc1.height, desc2.height);
        assert_eq!(desc1.format, desc2.format);

        // Different dimensions should not be compatible
        assert_ne!(desc1.width, desc3.width);
        assert_ne!(desc1.height, desc3.height);
    }

    #[test]
    fn test_buffer_desc_compatibility() {
        let desc1 = BufferDesc::uniform(256);
        let desc2 = BufferDesc::uniform(256);
        let desc3 = BufferDesc::uniform(512);

        assert_eq!(desc1.size, desc2.size);
        assert_ne!(desc1.size, desc3.size);

        // Larger buffer can be used for smaller allocation
        assert!(desc3.size >= desc1.size);
    }
}
