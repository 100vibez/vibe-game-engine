//! Render Graph main struct and builder API.
//!
//! This module provides the [`RenderGraph`] type, which is the main entry point
//! for building render graphs. A render graph describes how rendering passes
//! connect through resources, enabling automatic dependency resolution and
//! efficient execution.
//!
//! # Overview
//!
//! The render graph system allows you to:
//! - Import external textures and buffers for use in passes
//! - Add render passes that draw to textures
//! - Add compute passes that process data
//! - Compile the graph for efficient execution
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::{RenderGraph, RenderPassBuilder, TextureDesc};
//!
//! let mut graph = RenderGraph::new();
//!
//! // Import external resources
//! let swapchain = graph.import_texture("swapchain", Arc::new(swapchain_view.clone()));
//! let depth = graph.create_texture("depth", TextureDesc::depth_buffer(1920, 1080));
//!
//! // Add render passes
//! let main_pass = graph.add_render_pass(
//!     RenderPassBuilder::new("Main Pass")
//!         .add_color_attachment(swapchain, Some([0.0, 0.0, 0.0, 1.0]))
//!         .set_depth_attachment(depth, true)
//!         .build(),
//!     |ctx| {
//!         // Render scene
//!     },
//! );
//!
//! // Compile and execute
//! let compiled = graph.compile()?;
//! compiled.execute(&device, &queue);
//! ```

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{Buffer, Device, Queue, Texture, TextureView};

use super::compiler::{CompileError, CompiledGraph};
use super::handle::{BufferHandle, Generation, TextureHandle};
use super::pass::{ComputePassDesc, PassId, RenderPassDesc};
use super::resource::{BufferDesc, TextureDesc};

/// Callback type for render pass execution.
///
/// This function is called when the pass is executed and receives a context
/// with access to GPU resources and the command encoder.
pub type RenderPassCallback =
    Box<dyn Fn(&mut RenderPassExecutionContext<'_>) + Send + Sync + 'static>;

/// Callback type for compute pass execution.
pub type ComputePassCallback =
    Box<dyn Fn(&mut ComputePassExecutionContext<'_>) + Send + Sync + 'static>;

/// Texture resource entry used during graph execution.
#[derive(Clone, Debug)]
pub struct TextureResource {
    /// Underlying texture (available for transient resources).
    pub texture: Option<Arc<Texture>>,
    /// Default view for the texture.
    pub view: Arc<TextureView>,
}

/// A pass in the render graph.
#[derive(Debug)]
pub enum PassNode {
    /// A render pass that draws to color/depth attachments.
    Render(RenderPassNode),
    /// A compute pass that dispatches compute shaders.
    Compute(ComputePassNode),
}

impl PassNode {
    /// Returns the name of this pass.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            PassNode::Render(node) => &node.desc.name,
            PassNode::Compute(node) => &node.desc.name,
        }
    }

    /// Returns all textures read by this pass.
    #[must_use]
    pub fn read_textures(&self) -> &[TextureHandle] {
        match self {
            PassNode::Render(node) => &node.desc.read_textures,
            PassNode::Compute(node) => &node.desc.read_textures,
        }
    }

    /// Returns all textures written by this pass.
    #[must_use]
    pub fn write_textures(&self) -> Vec<TextureHandle> {
        match self {
            PassNode::Render(node) => node.desc.output_textures(),
            PassNode::Compute(node) => node.desc.write_textures.clone(),
        }
    }

    /// Returns all buffers read by this pass.
    #[must_use]
    pub fn read_buffers(&self) -> &[BufferHandle] {
        match self {
            PassNode::Render(node) => &node.desc.read_buffers,
            PassNode::Compute(node) => &node.desc.read_buffers,
        }
    }

    /// Returns all buffers written by this pass.
    #[must_use]
    pub fn write_buffers(&self) -> &[BufferHandle] {
        match self {
            PassNode::Render(node) => &node.desc.write_buffers,
            PassNode::Compute(node) => &node.desc.write_buffers,
        }
    }
}

/// A render pass node in the graph.
pub struct RenderPassNode {
    /// Pass descriptor.
    pub desc: RenderPassDesc,
    /// Execution callback.
    pub callback: Option<RenderPassCallback>,
}

impl std::fmt::Debug for RenderPassNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderPassNode")
            .field("desc", &self.desc)
            .field("has_callback", &self.callback.is_some())
            .finish()
    }
}

/// A compute pass node in the graph.
pub struct ComputePassNode {
    /// Pass descriptor.
    pub desc: ComputePassDesc,
    /// Execution callback.
    pub callback: Option<ComputePassCallback>,
}

impl std::fmt::Debug for ComputePassNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComputePassNode")
            .field("desc", &self.desc)
            .field("has_callback", &self.callback.is_some())
            .finish()
    }
}

/// Information about an imported texture.
#[derive(Clone, Debug)]
pub struct ImportedTexture {
    /// Debug name for the texture.
    pub name: Cow<'static, str>,
    /// The external texture view.
    pub view: Option<Arc<TextureView>>,
}

/// Information about an imported buffer.
#[derive(Clone, Debug)]
pub struct ImportedBuffer {
    /// Debug name for the buffer.
    pub name: Cow<'static, str>,
    /// The external buffer.
    pub buffer: Option<Arc<Buffer>>,
}

/// Information about a transient texture (created by the graph).
#[derive(Clone, Debug)]
pub struct TransientTexture {
    /// Debug name for the texture.
    pub name: Cow<'static, str>,
    /// Texture descriptor.
    pub desc: TextureDesc<'static>,
}

/// Information about a transient buffer (created by the graph).
#[derive(Clone, Debug)]
pub struct TransientBuffer {
    /// Debug name for the buffer.
    pub name: Cow<'static, str>,
    /// Buffer descriptor.
    pub desc: BufferDesc<'static>,
}

/// The main render graph structure.
///
/// A render graph describes how rendering passes connect through resources.
/// It supports importing external resources, creating transient resources,
/// and adding render/compute passes.
///
/// # Lifecycle
///
/// 1. Create a new graph with [`RenderGraph::new()`]
/// 2. Import external textures/buffers with [`import_texture()`](Self::import_texture)/[`import_buffer()`](Self::import_buffer)
/// 3. Create transient resources with [`create_texture()`](Self::create_texture)/[`create_buffer()`](Self::create_buffer)
/// 4. Add passes with [`add_render_pass()`](Self::add_render_pass)/[`add_compute_pass()`](Self::add_compute_pass)
/// 5. Compile with [`compile()`](Self::compile)
/// 6. Execute the compiled graph
///
/// # Example
///
/// ```ignore
/// let mut graph = RenderGraph::new();
///
/// // Import swapchain texture
/// let output = graph.import_texture("output", Arc::new(swapchain_view.clone()));
///
/// // Create depth buffer
/// let depth = graph.create_texture("depth", TextureDesc::depth_buffer(1920, 1080));
///
/// // Add main render pass
/// graph.add_render_pass(
///     RenderPassBuilder::new("Main")
///         .add_color_attachment(output, Some([0.0, 0.0, 0.0, 1.0]))
///         .set_depth_attachment(depth, true)
///         .build(),
///     |ctx| { /* render scene */ },
/// );
///
/// // Compile and execute
/// let compiled = graph.compile()?;
/// compiled.execute(&device, &queue);
/// ```
#[derive(Debug, Default)]
pub struct RenderGraph {
    /// All passes in the graph.
    passes: Vec<PassNode>,
    /// Imported textures (external resources).
    imported_textures: HashMap<TextureHandle, ImportedTexture>,
    /// Imported buffers (external resources).
    imported_buffers: HashMap<BufferHandle, ImportedBuffer>,
    /// Transient textures (created by the graph).
    transient_textures: HashMap<TextureHandle, TransientTexture>,
    /// Transient buffers (created by the graph).
    transient_buffers: HashMap<BufferHandle, TransientBuffer>,
    /// Next texture handle index.
    next_texture_index: u32,
    /// Next buffer handle index.
    next_buffer_index: u32,
    /// Current generation (incremented on clear).
    generation: Generation,
}

impl RenderGraph {
    /// Creates a new empty render graph.
    ///
    /// # Returns
    ///
    /// A new `RenderGraph` with no passes or resources.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let graph = RenderGraph::new();
    /// assert_eq!(graph.pass_count(), 0);
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self {
            passes: Vec::new(),
            imported_textures: HashMap::new(),
            imported_buffers: HashMap::new(),
            transient_textures: HashMap::new(),
            transient_buffers: HashMap::new(),
            next_texture_index: 0,
            next_buffer_index: 0,
            generation: 1,
        }
    }

    /// Imports an external texture into the graph.
    ///
    /// Imported textures are owned externally (e.g., swapchain images) and
    /// their lifetime is managed by the caller. The graph will not create
    /// or destroy these textures.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the texture
    /// * `view` - The external texture view to import
    ///
    /// # Returns
    ///
    /// A [`TextureHandle`] that can be used to reference the texture in passes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let swapchain = graph.import_texture("swapchain", Arc::new(swapchain_view.clone()));
    /// ```
    pub fn import_texture(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        view: Arc<TextureView>,
    ) -> TextureHandle {
        let handle = TextureHandle::new(self.next_texture_index, self.generation);
        self.next_texture_index += 1;

        self.imported_textures.insert(
            handle,
            ImportedTexture {
                name: name.into(),
                view: Some(view),
            },
        );

        handle
    }

    /// Declares an external texture without providing a view yet.
    ///
    /// Use this when the actual texture view is only known at execution time
    /// (for example, the swapchain view for the current frame). The view must
    /// be supplied via execution-time imports.
    pub fn import_texture_placeholder(
        &mut self,
        name: impl Into<Cow<'static, str>>,
    ) -> TextureHandle {
        let handle = TextureHandle::new(self.next_texture_index, self.generation);
        self.next_texture_index += 1;

        self.imported_textures.insert(
            handle,
            ImportedTexture {
                name: name.into(),
                view: None,
            },
        );

        handle
    }

    /// Imports an external buffer into the graph.
    ///
    /// Imported buffers are owned externally and their lifetime is managed
    /// by the caller. The graph will not create or destroy these buffers.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the buffer
    /// * `buffer` - The external buffer to import
    ///
    /// # Returns
    ///
    /// A [`BufferHandle`] that can be used to reference the buffer in passes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let camera_buffer = graph.import_buffer("camera", Arc::new(camera_uniform.clone()));
    /// ```
    pub fn import_buffer(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        buffer: Arc<Buffer>,
    ) -> BufferHandle {
        let handle = BufferHandle::new(self.next_buffer_index, self.generation);
        self.next_buffer_index += 1;

        self.imported_buffers.insert(
            handle,
            ImportedBuffer {
                name: name.into(),
                buffer: Some(buffer),
            },
        );

        handle
    }

    /// Declares an external buffer without providing the buffer yet.
    ///
    /// Use this for resources that are supplied at execution time.
    pub fn import_buffer_placeholder(
        &mut self,
        name: impl Into<Cow<'static, str>>,
    ) -> BufferHandle {
        let handle = BufferHandle::new(self.next_buffer_index, self.generation);
        self.next_buffer_index += 1;

        self.imported_buffers.insert(
            handle,
            ImportedBuffer {
                name: name.into(),
                buffer: None,
            },
        );

        handle
    }

    /// Creates a transient texture managed by the graph.
    ///
    /// Transient textures are created and destroyed by the graph. They are
    /// typically used for intermediate render targets that are only needed
    /// during a single frame.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the texture
    /// * `desc` - Texture descriptor specifying format, size, etc.
    ///
    /// # Returns
    ///
    /// A [`TextureHandle`] that can be used to reference the texture in passes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let hdr_target = graph.create_texture("HDR Target", TextureDesc::hdr_target(1920, 1080));
    /// ```
    pub fn create_texture(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        desc: TextureDesc<'static>,
    ) -> TextureHandle {
        let handle = TextureHandle::new(self.next_texture_index, self.generation);
        self.next_texture_index += 1;

        self.transient_textures.insert(
            handle,
            TransientTexture {
                name: name.into(),
                desc,
            },
        );

        handle
    }

    /// Creates a transient buffer managed by the graph.
    ///
    /// Transient buffers are created and destroyed by the graph. They are
    /// typically used for intermediate data that is only needed during
    /// a single frame.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the buffer
    /// * `desc` - Buffer descriptor specifying size and usage
    ///
    /// # Returns
    ///
    /// A [`BufferHandle`] that can be used to reference the buffer in passes.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let staging = graph.create_buffer("staging", BufferDesc::storage(1024));
    /// ```
    pub fn create_buffer(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        desc: BufferDesc<'static>,
    ) -> BufferHandle {
        let handle = BufferHandle::new(self.next_buffer_index, self.generation);
        self.next_buffer_index += 1;

        self.transient_buffers.insert(
            handle,
            TransientBuffer {
                name: name.into(),
                desc,
            },
        );

        handle
    }

    /// Adds a render pass to the graph.
    ///
    /// Render passes draw to color and/or depth attachments. The graph
    /// automatically determines execution order based on resource dependencies.
    ///
    /// # Arguments
    ///
    /// * `desc` - The render pass descriptor (from `RenderPassBuilder`)
    /// * `callback` - Function called to execute the pass
    ///
    /// # Returns
    ///
    /// A [`PassId`] that can be used to reference the pass.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let main_pass = graph.add_render_pass(
    ///     RenderPassBuilder::new("Main Pass")
    ///         .add_color_attachment(hdr_target, Some([0.0, 0.0, 0.0, 1.0]))
    ///         .set_depth_attachment(depth, true)
    ///         .read(shadow_map)
    ///         .build(),
    ///     |ctx| {
    ///         // Render the scene
    ///     },
    /// );
    /// ```
    pub fn add_render_pass<F>(&mut self, desc: RenderPassDesc, callback: F) -> PassId
    where
        F: Fn(&mut RenderPassExecutionContext<'_>) + Send + Sync + 'static,
    {
        let id = PassId::new(self.passes.len() as u32);
        self.passes.push(PassNode::Render(RenderPassNode {
            desc,
            callback: Some(Box::new(callback)),
        }));
        id
    }

    /// Adds a render pass without a callback.
    ///
    /// This is useful when you want to manually execute passes or when
    /// the pass is only used to establish dependencies.
    ///
    /// # Arguments
    ///
    /// * `desc` - The render pass descriptor
    ///
    /// # Returns
    ///
    /// A [`PassId`] that can be used to reference the pass.
    pub fn add_render_pass_no_callback(&mut self, desc: RenderPassDesc) -> PassId {
        let id = PassId::new(self.passes.len() as u32);
        self.passes.push(PassNode::Render(RenderPassNode {
            desc,
            callback: None,
        }));
        id
    }

    /// Adds a compute pass to the graph.
    ///
    /// Compute passes dispatch compute shaders. The graph automatically
    /// determines execution order based on resource dependencies.
    ///
    /// # Arguments
    ///
    /// * `desc` - The compute pass descriptor (from `ComputePassBuilder`)
    /// * `callback` - Function called to execute the pass
    ///
    /// # Returns
    ///
    /// A [`PassId`] that can be used to reference the pass.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let compute_pass = graph.add_compute_pass(
    ///     ComputePassBuilder::new("Particle Update")
    ///         .read_buffer(particle_input)
    ///         .write_buffer(particle_output)
    ///         .set_dispatch(64, 1, 1)
    ///         .build(),
    ///     |ctx| {
    ///         // Dispatch compute shader
    ///     },
    /// );
    /// ```
    pub fn add_compute_pass<F>(&mut self, desc: ComputePassDesc, callback: F) -> PassId
    where
        F: Fn(&mut ComputePassExecutionContext<'_>) + Send + Sync + 'static,
    {
        let id = PassId::new(self.passes.len() as u32);
        self.passes.push(PassNode::Compute(ComputePassNode {
            desc,
            callback: Some(Box::new(callback)),
        }));
        id
    }

    /// Adds a compute pass without a callback.
    ///
    /// # Arguments
    ///
    /// * `desc` - The compute pass descriptor
    ///
    /// # Returns
    ///
    /// A [`PassId`] that can be used to reference the pass.
    pub fn add_compute_pass_no_callback(&mut self, desc: ComputePassDesc) -> PassId {
        let id = PassId::new(self.passes.len() as u32);
        self.passes.push(PassNode::Compute(ComputePassNode {
            desc,
            callback: None,
        }));
        id
    }

    /// Compiles the render graph for execution.
    ///
    /// Compilation performs the following steps:
    /// 1. Builds a dependency graph from resource read/write declarations
    /// 2. Performs topological sort to determine execution order
    /// 3. Detects cycles and reports errors
    /// 4. Analyzes resource lifetimes for aliasing opportunities
    ///
    /// # Returns
    ///
    /// A [`CompiledGraph`] ready for execution, or a [`CompileError`] if
    /// compilation fails.
    ///
    /// # Errors
    ///
    /// - [`CompileError::CyclicDependency`] - The graph contains cycles
    /// - [`CompileError::MissingResource`] - A pass references a non-existent resource
    ///
    /// # Example
    ///
    /// ```ignore
    /// let compiled = graph.compile()?;
    /// compiled.execute(&device, &queue);
    /// ```
    pub fn compile(self) -> Result<CompiledGraph, CompileError> {
        super::compiler::compile(self)
    }

    /// Returns the number of passes in the graph.
    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Returns a reference to all passes.
    #[must_use]
    pub fn passes(&self) -> &[PassNode] {
        &self.passes
    }

    /// Consumes the graph and returns all passes.
    #[must_use]
    pub fn into_passes(self) -> Vec<PassNode> {
        self.passes
    }

    /// Returns the imported textures.
    #[must_use]
    pub fn imported_textures(&self) -> &HashMap<TextureHandle, ImportedTexture> {
        &self.imported_textures
    }

    /// Returns the imported buffers.
    #[must_use]
    pub fn imported_buffers(&self) -> &HashMap<BufferHandle, ImportedBuffer> {
        &self.imported_buffers
    }

    /// Returns the transient textures.
    #[must_use]
    pub fn transient_textures(&self) -> &HashMap<TextureHandle, TransientTexture> {
        &self.transient_textures
    }

    /// Returns the transient buffers.
    #[must_use]
    pub fn transient_buffers(&self) -> &HashMap<BufferHandle, TransientBuffer> {
        &self.transient_buffers
    }

    /// Clears the graph, removing all passes and resources.
    ///
    /// This also increments the generation counter, invalidating all
    /// existing handles.
    pub fn clear(&mut self) {
        self.passes.clear();
        self.imported_textures.clear();
        self.imported_buffers.clear();
        self.transient_textures.clear();
        self.transient_buffers.clear();
        self.next_texture_index = 0;
        self.next_buffer_index = 0;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Checks if a texture handle is valid.
    #[must_use]
    pub fn is_texture_valid(&self, handle: TextureHandle) -> bool {
        self.imported_textures.contains_key(&handle)
            || self.transient_textures.contains_key(&handle)
    }

    /// Checks if a buffer handle is valid.
    #[must_use]
    pub fn is_buffer_valid(&self, handle: BufferHandle) -> bool {
        self.imported_buffers.contains_key(&handle) || self.transient_buffers.contains_key(&handle)
    }

    /// Gets the name of a texture by handle.
    #[must_use]
    pub fn get_texture_name(&self, handle: TextureHandle) -> Option<&str> {
        self.imported_textures
            .get(&handle)
            .map(|t| t.name.as_ref())
            .or_else(|| {
                self.transient_textures
                    .get(&handle)
                    .map(|t| t.name.as_ref())
            })
    }

    /// Gets the name of a buffer by handle.
    #[must_use]
    pub fn get_buffer_name(&self, handle: BufferHandle) -> Option<&str> {
        self.imported_buffers
            .get(&handle)
            .map(|b| b.name.as_ref())
            .or_else(|| self.transient_buffers.get(&handle).map(|b| b.name.as_ref()))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::pass::RenderPassBuilder;

    #[test]
    fn test_render_graph_new() {
        let graph = RenderGraph::new();
        assert_eq!(graph.pass_count(), 0);
    }

    #[test]
    fn test_create_transient_texture() {
        let mut graph = RenderGraph::new();

        let hdr = graph.create_texture("HDR Target", TextureDesc::hdr_target(1920, 1080));
        let depth = graph.create_texture("Depth", TextureDesc::depth_buffer(1920, 1080));

        assert!(graph.is_texture_valid(hdr));
        assert!(graph.is_texture_valid(depth));
        assert_ne!(hdr, depth);

        assert_eq!(graph.get_texture_name(hdr), Some("HDR Target"));
        assert_eq!(graph.get_texture_name(depth), Some("Depth"));
    }

    #[test]
    fn test_create_transient_buffer() {
        let mut graph = RenderGraph::new();

        let uniform = graph.create_buffer("Uniform", BufferDesc::uniform(256));
        let storage = graph.create_buffer("Storage", BufferDesc::storage(1024));

        assert!(graph.is_buffer_valid(uniform));
        assert!(graph.is_buffer_valid(storage));
        assert_ne!(uniform, storage);
    }

    #[test]
    fn test_add_render_pass() {
        let mut graph = RenderGraph::new();

        let color = graph.create_texture("Color", TextureDesc::hdr_target(1920, 1080));
        let depth = graph.create_texture("Depth", TextureDesc::depth_buffer(1920, 1080));

        let pass_id = graph.add_render_pass(
            RenderPassBuilder::new("Test Pass")
                .add_color_attachment(color, Some([0.0, 0.0, 0.0, 1.0]))
                .set_depth_attachment(depth, true)
                .build(),
            |_ctx| {},
        );

        assert_eq!(pass_id.value(), 0);
        assert_eq!(graph.pass_count(), 1);
    }

    #[test]
    fn test_graph_clear() {
        let mut graph = RenderGraph::new();

        let _texture = graph.create_texture("Test", TextureDesc::hdr_target(100, 100));
        let _buffer = graph.create_buffer("Test", BufferDesc::uniform(64));

        graph.add_render_pass_no_callback(RenderPassBuilder::new("Pass").build());

        assert_eq!(graph.pass_count(), 1);

        graph.clear();

        assert_eq!(graph.pass_count(), 0);
        assert_eq!(graph.transient_textures.len(), 0);
        assert_eq!(graph.transient_buffers.len(), 0);
    }

    #[test]
    fn test_handle_invalidation_after_clear() {
        let mut graph = RenderGraph::new();

        let texture = graph.create_texture("Test", TextureDesc::hdr_target(100, 100));
        assert!(graph.is_texture_valid(texture));

        graph.clear();

        // Handle should now be invalid due to generation change
        assert!(!graph.is_texture_valid(texture));
    }
}
