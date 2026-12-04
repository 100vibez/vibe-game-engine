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
use std::time::{Duration, Instant};

use thiserror::Error;
use wgpu::{Buffer, CommandEncoder, Device, Queue, Texture, TextureView};

use super::compiler::CompiledGraph;
use super::graph::{
    ComputePassExecutionContext, PassNode, RenderPassExecutionContext, TextureResource,
};
use super::handle::{BufferHandle, TextureHandle};
use super::resource::ResourceRegistry;

/// Imported resources supplied at execution time.
#[derive(Debug)]
pub struct GraphImports<'a> {
    pub textures: &'a HashMap<TextureHandle, Arc<TextureView>>,
    pub buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
}

impl<'a> GraphImports<'a> {
    #[must_use]
    pub fn new(
        textures: &'a HashMap<TextureHandle, Arc<TextureView>>,
        buffers: &'a HashMap<BufferHandle, Arc<Buffer>>,
    ) -> Self {
        Self { textures, buffers }
    }
}

/// Time of one pass that was run on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct PassTime {
    /// Name of the pass.
    pub name: String,
    /// Time that the CPU took to record it.
    pub record: Duration,
    /// Time from the beginning of recording until the GPU was done.
    pub total: Duration,
}

/// Runs what was recorded, waits for the GPU, and starts a new recording.
fn finish_and_wait(device: &Device, queue: &Queue, encoder: &mut CommandEncoder) {
    let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Measured Pass"),
    });
    queue.submit([std::mem::replace(encoder, next).finish()]);
    if let Err(err) = device.poll(wgpu::PollType::wait_indefinitely()) {
        log::warn!("The GPU did not finish a measured pass: {err}");
    }
}

/// Errors that can occur while executing a compiled graph.
#[derive(Debug, Error)]
pub enum GraphExecuteError {
    #[error("missing imported texture: {name} ({handle:?})")]
    MissingImportedTexture { handle: TextureHandle, name: String },
    #[error("missing imported buffer: {name} ({handle:?})")]
    MissingImportedBuffer { handle: BufferHandle, name: String },
}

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
        let mut pool = ResourcePool::new();
        let empty_textures = HashMap::new();
        let empty_buffers = HashMap::new();
        let imports = GraphImports::new(&empty_textures, &empty_buffers);

        if let Err(err) = self.execute_with_pool_and_imports(device, queue, &mut pool, &imports) {
            log::error!("Render graph execution failed: {}", err);
        }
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
        let empty_textures = HashMap::new();
        let empty_buffers = HashMap::new();
        let imports = GraphImports::new(&empty_textures, &empty_buffers);

        if let Err(err) = self.execute_with_pool_and_imports(device, queue, pool, &imports) {
            log::error!("Render graph execution failed: {}", err);
        }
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
        let empty_textures = HashMap::new();
        let empty_buffers = HashMap::new();
        let imports = GraphImports::new(&empty_textures, &empty_buffers);

        if let Err(err) = self.execute_into_with_imports(device, queue, encoder, pool, &imports) {
            log::error!("Render graph execution failed: {}", err);
        }
    }

    /// Executes the compiled graph with execution-time imports.
    pub fn execute_with_imports(
        &self,
        device: &Device,
        queue: &Queue,
        imports: &GraphImports<'_>,
    ) -> Result<(), GraphExecuteError> {
        self.execute_with_pool_and_imports(device, queue, &mut ResourcePool::new(), imports)
    }

    /// Executes the compiled graph with a resource pool and execution-time imports.
    pub fn execute_with_pool_and_imports(
        &self,
        device: &Device,
        queue: &Queue,
        pool: &mut ResourcePool,
        imports: &GraphImports<'_>,
    ) -> Result<(), GraphExecuteError> {
        if self.passes.is_empty() {
            return Ok(());
        }

        let (textures, buffers) = self.build_resource_maps(device, pool, imports)?;

        // Create command encoder
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Graph Encoder"),
        });

        self.execute_passes(device, queue, &mut encoder, &textures, &buffers, None);

        // Submit commands
        queue.submit(std::iter::once(encoder.finish()));
        Ok(())
    }

    /// Executes the compiled graph into a provided command encoder with imports.
    pub fn execute_into_with_imports(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        pool: &mut ResourcePool,
        imports: &GraphImports<'_>,
    ) -> Result<(), GraphExecuteError> {
        if self.passes.is_empty() {
            return Ok(());
        }

        let (textures, buffers) = self.build_resource_maps(device, pool, imports)?;
        self.execute_passes(device, queue, encoder, &textures, &buffers, None);
        Ok(())
    }

    fn build_resource_maps(
        &self,
        device: &Device,
        pool: &mut ResourcePool,
        imports: &GraphImports<'_>,
    ) -> Result<
        (
            HashMap<TextureHandle, TextureResource>,
            HashMap<BufferHandle, Arc<Buffer>>,
        ),
        GraphExecuteError,
    > {
        let mut textures: HashMap<TextureHandle, TextureResource> = HashMap::new();
        let mut buffers: HashMap<BufferHandle, Arc<Buffer>> = HashMap::new();

        // Add imported resources (execution-time imports override stored imports).
        for (&handle, imported) in &self.imported_textures {
            if let Some(view) = imports.textures.get(&handle) {
                textures.insert(
                    handle,
                    TextureResource {
                        texture: None,
                        view: view.clone(),
                    },
                );
                continue;
            }

            if let Some(view) = imported.view.as_ref() {
                textures.insert(
                    handle,
                    TextureResource {
                        texture: None,
                        view: view.clone(),
                    },
                );
                continue;
            }

            return Err(GraphExecuteError::MissingImportedTexture {
                handle,
                name: imported.name.to_string(),
            });
        }

        for (&handle, imported) in &self.imported_buffers {
            if let Some(buffer) = imports.buffers.get(&handle) {
                buffers.insert(handle, buffer.clone());
                continue;
            }

            if let Some(buffer) = imported.buffer.as_ref() {
                buffers.insert(handle, buffer.clone());
                continue;
            }

            return Err(GraphExecuteError::MissingImportedBuffer {
                handle,
                name: imported.name.to_string(),
            });
        }

        // Allocate transient resources from pool.
        for (&handle, transient) in &self.transient_textures {
            let resource =
                pool.acquire_texture(device, &transient.desc, &self.resource_lifetimes, handle);
            textures.insert(handle, resource);
        }

        for (&handle, transient) in &self.transient_buffers {
            let buffer = pool.acquire_buffer(device, &transient.desc);
            buffers.insert(handle, buffer);
        }

        Ok((textures, buffers))
    }

    fn execute_passes(
        &self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        textures: &HashMap<TextureHandle, TextureResource>,
        buffers: &HashMap<BufferHandle, Arc<Buffer>>,
        mut times: Option<&mut Vec<PassTime>>,
    ) {
        if times.is_some() {
            // What was recorded before the first pass does not belong to it.
            finish_and_wait(device, queue, encoder);
        }
        for &pass_idx in &self.execution_order {
            let pass = &self.passes[pass_idx];
            let start = Instant::now();

            match pass {
                PassNode::Render(render_node) => {
                    if let Some(callback) = &render_node.callback {
                        let mut ctx = RenderPassExecutionContext {
                            device,
                            queue,
                            encoder,
                            textures,
                            buffers,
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
                            textures,
                            buffers,
                            pass_desc: &compute_node.desc,
                        };
                        callback(&mut ctx);
                    }
                }
            }

            if let Some(times) = times.as_deref_mut() {
                let recorded = start.elapsed();
                finish_and_wait(device, queue, encoder);
                times.push(PassTime {
                    name: pass.name().to_string(),
                    record: recorded,
                    total: start.elapsed(),
                });
            }
        }
    }

    /// Executes the compiled graph using a `ResourceRegistry`.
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
        let mut textures: HashMap<TextureHandle, TextureResource> = HashMap::new();
        let mut buffers: HashMap<BufferHandle, Arc<Buffer>> = HashMap::new();

        // Add imported resources
        for (&handle, imported) in &self.imported_textures {
            let Some(view) = imported.view.as_ref() else {
                log::error!(
                    "Render graph execute_with_registry missing imported texture: {} ({:?})",
                    imported.name,
                    handle
                );
                return;
            };
            textures.insert(
                handle,
                TextureResource {
                    texture: None,
                    view: view.clone(),
                },
            );
        }
        for (&handle, imported) in &self.imported_buffers {
            let Some(buffer) = imported.buffer.as_ref() else {
                log::error!(
                    "Render graph execute_with_registry missing imported buffer: {} ({:?})",
                    imported.name,
                    handle
                );
                return;
            };
            buffers.insert(handle, buffer.clone());
        }

        // Create transient resources using registry
        for (&handle, transient) in &self.transient_textures {
            let _reg_handle = registry.create_texture(device, transient.desc.clone());
            // Create a new texture and view wrapped in Arc
            // Note: This is a simplification; in practice, we'd integrate
            // more tightly with the registry's view management
            let texture = Arc::new(device.create_texture(&transient.desc.to_wgpu()));
            let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));
            textures.insert(
                handle,
                TextureResource {
                    texture: Some(texture),
                    view,
                },
            );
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
                            textures: &textures,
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
                            textures: &textures,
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

/// Wrapper that executes a compiled render graph with a persistent resource pool.
///
/// This keeps transient resources alive across frames and handles pool recycling
/// after each execution. It is the recommended way to run a compiled graph in
/// a real-time render loop.
#[derive(Debug)]
pub struct GraphExecutor {
    compiled: CompiledGraph,
    pool: ResourcePool,
    frame_index: u64,
}

impl GraphExecutor {
    /// Creates a new graph executor with a fresh resource pool.
    #[must_use]
    pub fn new(compiled: CompiledGraph) -> Self {
        Self {
            compiled,
            pool: ResourcePool::new(),
            frame_index: 0,
        }
    }

    /// Returns the compiled graph.
    #[must_use]
    pub fn compiled(&self) -> &CompiledGraph {
        &self.compiled
    }

    /// Replaces the compiled graph and clears pooled resources.
    pub fn replace_graph(&mut self, compiled: CompiledGraph) {
        self.compiled = compiled;
        self.pool.clear();
        self.frame_index = 0;
    }

    /// Returns the number of passes in the compiled graph.
    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.compiled.pass_count()
    }

    /// Returns true when the graph has passes to execute.
    #[must_use]
    pub fn should_execute(&self) -> bool {
        self.compiled.pass_count() > 0
    }

    /// Executes the compiled graph and recycles pooled resources.
    pub fn execute(&mut self, device: &Device, queue: &Queue) {
        if !self.should_execute() {
            return;
        }

        let empty_textures = HashMap::new();
        let empty_buffers = HashMap::new();
        let imports = GraphImports::new(&empty_textures, &empty_buffers);

        if let Err(err) =
            self.compiled
                .execute_with_pool_and_imports(device, queue, &mut self.pool, &imports)
        {
            log::error!("Render graph execution failed: {}", err);
        }
        self.pool.recycle();
        self.frame_index = self.frame_index.wrapping_add(1);
    }

    /// Executes the compiled graph into an external command encoder.
    pub fn execute_into(&mut self, device: &Device, queue: &Queue, encoder: &mut CommandEncoder) {
        if !self.should_execute() {
            return;
        }

        let empty_textures = HashMap::new();
        let empty_buffers = HashMap::new();
        let imports = GraphImports::new(&empty_textures, &empty_buffers);

        if let Err(err) = self.compiled.execute_into_with_imports(
            device,
            queue,
            encoder,
            &mut self.pool,
            &imports,
        ) {
            log::error!("Render graph execution failed: {}", err);
        }
        self.pool.recycle();
        self.frame_index = self.frame_index.wrapping_add(1);
    }

    /// Executes the compiled graph with execution-time imports.
    pub fn execute_with_imports(
        &mut self,
        device: &Device,
        queue: &Queue,
        imports: &GraphImports<'_>,
    ) -> Result<(), GraphExecuteError> {
        if !self.should_execute() {
            return Ok(());
        }

        self.compiled
            .execute_with_pool_and_imports(device, queue, &mut self.pool, imports)?;
        self.pool.recycle();
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(())
    }

    /// Executes the compiled graph one pass at a time, and measures each.
    ///
    /// Waiting for the GPU after each pass takes time itself, and passes cannot
    /// overlap. The sum is therefore larger than the time of a normal frame.
    pub fn measure_with_imports(
        &mut self,
        device: &Device,
        queue: &Queue,
        imports: &GraphImports<'_>,
    ) -> Result<Vec<PassTime>, GraphExecuteError> {
        let mut times = Vec::new();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (textures, buffers) =
            self.compiled
                .build_resource_maps(device, &mut self.pool, imports)?;
        self.compiled.execute_passes(
            device,
            queue,
            &mut encoder,
            &textures,
            &buffers,
            Some(&mut times),
        );
        queue.submit([encoder.finish()]);
        self.pool.recycle();
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(times)
    }

    /// Returns the current frame index for the executor.
    #[must_use]
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// Clears all pooled resources.
    pub fn clear_pool(&mut self) {
        self.pool.clear();
    }

    /// Trims pooled resources to the specified limits.
    pub fn trim_pool(&mut self, max_textures: usize, max_buffers: usize) {
        self.pool.trim(max_textures, max_buffers);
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
    pub texture: Arc<Texture>,
    /// The texture view.
    pub view: Arc<TextureView>,
    /// Texture format.
    pub format: wgpu::TextureFormat,
    /// Texture width.
    pub width: u32,
    /// Texture height.
    pub height: u32,
    /// Number of mip levels.
    pub mip_level_count: u32,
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
    /// A texture resource with view and optional texture handle.
    pub fn acquire_texture(
        &mut self,
        device: &Device,
        desc: &super::resource::TextureDesc<'_>,
        _lifetimes: &super::compiler::ResourceLifetimes,
        _handle: TextureHandle,
    ) -> TextureResource {
        // Try to find a compatible texture in the pool
        if let Some(index) = self.find_compatible_texture(desc) {
            let pooled = self.available_textures.swap_remove(index);
            let resource = TextureResource {
                texture: Some(pooled.texture.clone()),
                view: pooled.view.clone(),
            };
            self.in_use_textures.push(pooled);
            return resource;
        }

        // Create a new texture
        let texture = Arc::new(device.create_texture(&desc.to_wgpu()));
        let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));

        self.in_use_textures.push(PooledTexture {
            texture: texture.clone(),
            view: view.clone(),
            format: desc.format,
            width: desc.width,
            height: desc.height,
            mip_level_count: desc.mip_level_count,
            usage: desc.usage,
            sample_count: desc.sample_count,
        });

        TextureResource {
            texture: Some(texture),
            view,
        }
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
                && pooled.mip_level_count == desc.mip_level_count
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
        self.available_textures.append(&mut self.in_use_textures);
        self.available_buffers.append(&mut self.in_use_buffers);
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
    use crate::graph::{RenderGraph, RenderPassBuilder};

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

    #[test]
    fn graph_executor_tracks_pass_count() {
        let mut graph = RenderGraph::new();
        graph.add_render_pass_no_callback(RenderPassBuilder::new("Empty").build());
        let compiled = graph.compile().expect("graph compiles");

        let executor = GraphExecutor::new(compiled);
        assert_eq!(executor.pass_count(), 1);
        assert!(executor.should_execute());
    }

    #[test]
    fn graph_executor_reset_clears_pool_and_frame_index() {
        let graph = RenderGraph::new();
        let compiled = graph.compile().expect("graph compiles");

        let mut executor = GraphExecutor::new(compiled);
        executor.replace_graph(RenderGraph::new().compile().expect("graph compiles"));

        assert_eq!(executor.frame_index(), 0);
        assert_eq!(executor.pass_count(), 0);
        assert!(!executor.should_execute());
    }
}
