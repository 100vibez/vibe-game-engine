//! Render and compute pass definitions for the render graph.
//!
//! This module provides builders and context types for constructing render and
//! compute passes within the render graph system.
//!
//! # Pass Types
//!
//! - [`RenderPassBuilder`]: Fluent builder for render passes with color/depth attachments
//! - [`ComputePassBuilder`]: Fluent builder for compute shader dispatch
//! - [`RenderPassContext`]: Runtime context provided to render pass execution
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::{RenderPassBuilder, TextureHandle};
//!
//! let pass = RenderPassBuilder::new("Main Pass")
//!     .add_color_attachment(color_target, Some([0.0, 0.0, 0.0, 1.0]))
//!     .set_depth_attachment(depth_target, true)
//!     .read(input_texture)
//!     .write(output_texture)
//!     .build();
//! ```

use std::borrow::Cow;

use wgpu::{
    Buffer, Color, CommandEncoder, Device, LoadOp, Operations, Queue, RenderPass,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp,
    TextureView,
};

use super::handle::{BufferHandle, TextureHandle};
use super::resource::ResourceRegistry;

/// Unique identifier for a render pass.
///
/// Pass IDs are used to reference passes when building the render graph
/// and establishing dependencies between passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PassId(pub u32);

impl PassId {
    /// Creates a new pass ID with the given value.
    #[inline]
    #[must_use]
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the underlying ID value.
    #[inline]
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.0
    }
}

impl From<u32> for PassId {
    fn from(id: u32) -> Self {
        Self(id)
    }
}

/// Describes how a color attachment should be loaded and stored.
#[derive(Clone, Debug)]
pub struct ColorAttachmentDesc {
    /// Handle to the texture to use as color attachment.
    pub texture: TextureHandle,
    /// Optional resolve target for MSAA.
    pub resolve_target: Option<TextureHandle>,
    /// Clear color if loading with clear, None for load.
    pub clear_color: Option<[f32; 4]>,
    /// Whether to store the result.
    pub store: bool,
}

impl ColorAttachmentDesc {
    /// Creates a new color attachment that clears with the given color.
    #[must_use]
    pub fn clear(texture: TextureHandle, color: [f32; 4]) -> Self {
        Self {
            texture,
            resolve_target: None,
            clear_color: Some(color),
            store: true,
        }
    }

    /// Creates a new color attachment that loads existing content.
    #[must_use]
    pub fn load(texture: TextureHandle) -> Self {
        Self {
            texture,
            resolve_target: None,
            clear_color: None,
            store: true,
        }
    }

    /// Creates a new color attachment that loads and doesn't store (write-only).
    #[must_use]
    pub fn discard(texture: TextureHandle) -> Self {
        Self {
            texture,
            resolve_target: None,
            clear_color: None,
            store: false,
        }
    }

    /// Sets the MSAA resolve target.
    #[must_use]
    pub fn with_resolve_target(mut self, target: TextureHandle) -> Self {
        self.resolve_target = Some(target);
        self
    }
}

/// Describes how a depth/stencil attachment should be loaded and stored.
#[derive(Clone, Debug)]
pub struct DepthAttachmentDesc {
    /// Handle to the depth texture.
    pub texture: TextureHandle,
    /// Whether to clear the depth buffer.
    pub clear: bool,
    /// Clear value (typically 1.0).
    pub clear_value: f32,
    /// Whether to store the depth result.
    pub store: bool,
    /// Whether depth is read-only (for depth testing without writing).
    pub read_only: bool,
}

impl DepthAttachmentDesc {
    /// Creates a depth attachment that clears to 1.0.
    #[must_use]
    pub fn clear(texture: TextureHandle) -> Self {
        Self {
            texture,
            clear: true,
            clear_value: 1.0,
            store: true,
            read_only: false,
        }
    }

    /// Creates a depth attachment that loads existing content.
    #[must_use]
    pub fn load(texture: TextureHandle) -> Self {
        Self {
            texture,
            clear: false,
            clear_value: 1.0,
            store: true,
            read_only: false,
        }
    }

    /// Creates a read-only depth attachment for depth testing.
    #[must_use]
    pub fn read_only(texture: TextureHandle) -> Self {
        Self {
            texture,
            clear: false,
            clear_value: 1.0,
            store: false,
            read_only: true,
        }
    }

    /// Sets a custom clear value.
    #[must_use]
    pub fn with_clear_value(mut self, value: f32) -> Self {
        self.clear_value = value;
        self
    }
}

/// Builder for constructing render passes with a fluent API.
///
/// This builder allows you to declaratively specify the inputs and outputs
/// of a render pass, which the render graph uses to determine execution order
/// and resource barriers.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::RenderPassBuilder;
///
/// let pass = RenderPassBuilder::new("Shadow Pass")
///     .set_depth_attachment(shadow_map, true)
///     .read(scene_data)
///     .build();
/// ```
#[derive(Clone, Debug)]
pub struct RenderPassBuilder {
    /// Name of the pass for debugging.
    name: Cow<'static, str>,
    /// Color attachments for this pass.
    color_attachments: Vec<ColorAttachmentDesc>,
    /// Depth/stencil attachment.
    depth_attachment: Option<DepthAttachmentDesc>,
    /// Textures read by this pass.
    read_textures: Vec<TextureHandle>,
    /// Textures written by this pass (in addition to attachments).
    write_textures: Vec<TextureHandle>,
    /// Buffers read by this pass.
    read_buffers: Vec<BufferHandle>,
    /// Buffers written by this pass.
    write_buffers: Vec<BufferHandle>,
    /// Textures created by this pass.
    created_textures: Vec<TextureHandle>,
}

impl RenderPassBuilder {
    /// Creates a new render pass builder with the given name.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the pass
    ///
    /// # Returns
    ///
    /// A new `RenderPassBuilder` with no attachments or dependencies.
    #[must_use]
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            color_attachments: Vec::new(),
            depth_attachment: None,
            read_textures: Vec::new(),
            write_textures: Vec::new(),
            read_buffers: Vec::new(),
            write_buffers: Vec::new(),
            created_textures: Vec::new(),
        }
    }

    /// Returns the name of this pass.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Adds a color attachment to the pass.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the color texture
    /// * `clear_color` - Optional clear color (RGBA), None to load existing content
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn add_color_attachment(
        mut self,
        texture: TextureHandle,
        clear_color: Option<[f32; 4]>,
    ) -> Self {
        self.color_attachments.push(ColorAttachmentDesc {
            texture,
            resolve_target: None,
            clear_color,
            store: true,
        });
        self
    }

    /// Adds a color attachment with full configuration.
    ///
    /// # Arguments
    ///
    /// * `desc` - Full color attachment descriptor
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn add_color_attachment_desc(mut self, desc: ColorAttachmentDesc) -> Self {
        self.color_attachments.push(desc);
        self
    }

    /// Sets the depth/stencil attachment for the pass.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the depth texture
    /// * `clear` - Whether to clear the depth buffer
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn set_depth_attachment(mut self, texture: TextureHandle, clear: bool) -> Self {
        self.depth_attachment = Some(if clear {
            DepthAttachmentDesc::clear(texture)
        } else {
            DepthAttachmentDesc::load(texture)
        });
        self
    }

    /// Sets the depth attachment with full configuration.
    ///
    /// # Arguments
    ///
    /// * `desc` - Full depth attachment descriptor
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn set_depth_attachment_desc(mut self, desc: DepthAttachmentDesc) -> Self {
        self.depth_attachment = Some(desc);
        self
    }

    /// Declares that this pass reads from a texture.
    ///
    /// This creates a dependency ensuring the texture is ready before this pass.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the texture being read
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn read(mut self, texture: TextureHandle) -> Self {
        self.read_textures.push(texture);
        self
    }

    /// Declares that this pass reads from multiple textures.
    ///
    /// # Arguments
    ///
    /// * `textures` - Handles to the textures being read
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn read_many(mut self, textures: impl IntoIterator<Item = TextureHandle>) -> Self {
        self.read_textures.extend(textures);
        self
    }

    /// Declares that this pass writes to a texture (in addition to attachments).
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the texture being written
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn write(mut self, texture: TextureHandle) -> Self {
        self.write_textures.push(texture);
        self
    }

    /// Declares that this pass writes to multiple textures.
    ///
    /// # Arguments
    ///
    /// * `textures` - Handles to the textures being written
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn write_many(mut self, textures: impl IntoIterator<Item = TextureHandle>) -> Self {
        self.write_textures.extend(textures);
        self
    }

    /// Declares that this pass reads from a buffer.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Handle to the buffer being read
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn read_buffer(mut self, buffer: BufferHandle) -> Self {
        self.read_buffers.push(buffer);
        self
    }

    /// Declares that this pass writes to a buffer.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Handle to the buffer being written
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn write_buffer(mut self, buffer: BufferHandle) -> Self {
        self.write_buffers.push(buffer);
        self
    }

    /// Records a texture that is created by this pass.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the texture being created
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn create_texture(mut self, texture: TextureHandle) -> Self {
        self.created_textures.push(texture);
        self
    }

    /// Builds the render pass descriptor.
    ///
    /// # Returns
    ///
    /// A `RenderPassDesc` containing all the configured pass information.
    #[must_use]
    pub fn build(self) -> RenderPassDesc {
        RenderPassDesc {
            name: self.name,
            color_attachments: self.color_attachments,
            depth_attachment: self.depth_attachment,
            read_textures: self.read_textures,
            write_textures: self.write_textures,
            read_buffers: self.read_buffers,
            write_buffers: self.write_buffers,
            created_textures: self.created_textures,
        }
    }

    /// Returns the color attachments.
    #[must_use]
    pub fn color_attachments(&self) -> &[ColorAttachmentDesc] {
        &self.color_attachments
    }

    /// Returns the depth attachment.
    #[must_use]
    pub fn depth_attachment(&self) -> Option<&DepthAttachmentDesc> {
        self.depth_attachment.as_ref()
    }
}

/// Completed render pass description.
///
/// This is the output of [`RenderPassBuilder`] and contains all the
/// information needed to execute a render pass.
#[derive(Clone, Debug)]
pub struct RenderPassDesc {
    /// Name of the pass.
    pub name: Cow<'static, str>,
    /// Color attachments.
    pub color_attachments: Vec<ColorAttachmentDesc>,
    /// Depth/stencil attachment.
    pub depth_attachment: Option<DepthAttachmentDesc>,
    /// Textures read by this pass.
    pub read_textures: Vec<TextureHandle>,
    /// Textures written by this pass.
    pub write_textures: Vec<TextureHandle>,
    /// Buffers read by this pass.
    pub read_buffers: Vec<BufferHandle>,
    /// Buffers written by this pass.
    pub write_buffers: Vec<BufferHandle>,
    /// Textures created by this pass.
    pub created_textures: Vec<TextureHandle>,
}

impl RenderPassDesc {
    /// Returns all textures that this pass outputs to.
    ///
    /// This includes color attachments, depth attachment, and explicit write textures.
    #[must_use]
    pub fn output_textures(&self) -> Vec<TextureHandle> {
        let mut outputs = Vec::new();
        for attachment in &self.color_attachments {
            outputs.push(attachment.texture);
            if let Some(resolve) = attachment.resolve_target {
                outputs.push(resolve);
            }
        }
        if let Some(depth) = &self.depth_attachment {
            if !depth.read_only && depth.store {
                outputs.push(depth.texture);
            }
        }
        outputs.extend(&self.write_textures);
        outputs
    }

    /// Returns all textures that this pass reads from.
    #[must_use]
    pub fn input_textures(&self) -> &[TextureHandle] {
        &self.read_textures
    }
}

/// Builder for constructing compute passes with a fluent API.
///
/// Compute passes execute compute shaders and can read/write to buffers
/// and storage textures.
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::graph::ComputePassBuilder;
///
/// let pass = ComputePassBuilder::new("Particle Update")
///     .read_buffer(particle_data)
///     .write_buffer(particle_output)
///     .set_dispatch(64, 1, 1)
///     .build();
/// ```
#[derive(Clone, Debug)]
pub struct ComputePassBuilder {
    /// Name of the pass.
    name: Cow<'static, str>,
    /// Textures read by this pass.
    read_textures: Vec<TextureHandle>,
    /// Textures written by this pass (storage textures).
    write_textures: Vec<TextureHandle>,
    /// Buffers read by this pass.
    read_buffers: Vec<BufferHandle>,
    /// Buffers written by this pass.
    write_buffers: Vec<BufferHandle>,
    /// Dispatch size (workgroups).
    dispatch: [u32; 3],
}

impl ComputePassBuilder {
    /// Creates a new compute pass builder.
    ///
    /// # Arguments
    ///
    /// * `name` - Debug name for the pass
    ///
    /// # Returns
    ///
    /// A new `ComputePassBuilder` with no dependencies.
    #[must_use]
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            read_textures: Vec::new(),
            write_textures: Vec::new(),
            read_buffers: Vec::new(),
            write_buffers: Vec::new(),
            dispatch: [1, 1, 1],
        }
    }

    /// Returns the name of this pass.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Declares that this pass reads from a texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the texture being read
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn read(mut self, texture: TextureHandle) -> Self {
        self.read_textures.push(texture);
        self
    }

    /// Declares that this pass writes to a storage texture.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the storage texture being written
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn write(mut self, texture: TextureHandle) -> Self {
        self.write_textures.push(texture);
        self
    }

    /// Declares that this pass reads from a buffer.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Handle to the buffer being read
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn read_buffer(mut self, buffer: BufferHandle) -> Self {
        self.read_buffers.push(buffer);
        self
    }

    /// Declares that this pass writes to a buffer.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Handle to the buffer being written
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn write_buffer(mut self, buffer: BufferHandle) -> Self {
        self.write_buffers.push(buffer);
        self
    }

    /// Sets the dispatch size in workgroups.
    ///
    /// # Arguments
    ///
    /// * `x` - Number of workgroups in X
    /// * `y` - Number of workgroups in Y
    /// * `z` - Number of workgroups in Z
    ///
    /// # Returns
    ///
    /// Self for method chaining.
    #[must_use]
    pub fn set_dispatch(mut self, x: u32, y: u32, z: u32) -> Self {
        self.dispatch = [x, y, z];
        self
    }

    /// Builds the compute pass descriptor.
    ///
    /// # Returns
    ///
    /// A `ComputePassDesc` containing all the configured pass information.
    #[must_use]
    pub fn build(self) -> ComputePassDesc {
        ComputePassDesc {
            name: self.name,
            read_textures: self.read_textures,
            write_textures: self.write_textures,
            read_buffers: self.read_buffers,
            write_buffers: self.write_buffers,
            dispatch: self.dispatch,
        }
    }
}

/// Completed compute pass description.
#[derive(Clone, Debug)]
pub struct ComputePassDesc {
    /// Name of the pass.
    pub name: Cow<'static, str>,
    /// Textures read by this pass.
    pub read_textures: Vec<TextureHandle>,
    /// Textures written by this pass.
    pub write_textures: Vec<TextureHandle>,
    /// Buffers read by this pass.
    pub read_buffers: Vec<BufferHandle>,
    /// Buffers written by this pass.
    pub write_buffers: Vec<BufferHandle>,
    /// Dispatch size.
    pub dispatch: [u32; 3],
}

/// Context provided to render pass execution.
///
/// This context gives the pass implementation access to GPU resources
/// and provides methods for beginning wgpu render passes.
///
/// # Example
///
/// ```ignore
/// fn execute_pass(ctx: &mut RenderPassContext) {
///     let mut pass = ctx.begin_render_pass();
///     pass.set_pipeline(&my_pipeline);
///     pass.draw(0..3, 0..1);
/// }
/// ```
pub struct RenderPassContext<'a> {
    /// The wgpu device.
    device: &'a Device,
    /// The wgpu queue.
    queue: &'a Queue,
    /// Command encoder for recording commands.
    encoder: &'a mut CommandEncoder,
    /// Resource registry for looking up handles.
    registry: &'a ResourceRegistry,
    /// Current frame index (for double/triple buffering).
    frame_index: u32,
    /// Render target dimensions.
    target_size: (u32, u32),
}

impl<'a> RenderPassContext<'a> {
    /// Creates a new render pass context.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `encoder` - Command encoder for recording
    /// * `registry` - Resource registry for handle lookups
    /// * `frame_index` - Current frame index
    /// * `target_size` - Render target dimensions (width, height)
    #[must_use]
    pub fn new(
        device: &'a Device,
        queue: &'a Queue,
        encoder: &'a mut CommandEncoder,
        registry: &'a ResourceRegistry,
        frame_index: u32,
        target_size: (u32, u32),
    ) -> Self {
        Self {
            device,
            queue,
            encoder,
            registry,
            frame_index,
            target_size,
        }
    }

    /// Returns the wgpu device.
    #[must_use]
    pub fn device(&self) -> &Device {
        self.device
    }

    /// Returns the wgpu queue.
    #[must_use]
    pub fn queue(&self) -> &Queue {
        self.queue
    }

    /// Returns the current frame index.
    #[must_use]
    pub fn frame_index(&self) -> u32 {
        self.frame_index
    }

    /// Returns the render target dimensions.
    #[must_use]
    pub fn target_size(&self) -> (u32, u32) {
        self.target_size
    }

    /// Returns the render target width.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.target_size.0
    }

    /// Returns the render target height.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.target_size.1
    }

    /// Gets a texture view by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the texture
    ///
    /// # Returns
    ///
    /// The texture view if the handle is valid.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<&TextureView> {
        self.registry.get_texture_view(handle)
    }

    /// Gets a buffer by handle.
    ///
    /// # Arguments
    ///
    /// * `handle` - Handle to the buffer
    ///
    /// # Returns
    ///
    /// The buffer if the handle is valid.
    #[must_use]
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&Buffer> {
        self.registry.get_buffer(handle)
    }

    /// Begins a render pass with the specified configuration.
    ///
    /// This creates a wgpu `RenderPass` with the given color and depth attachments.
    ///
    /// # Arguments
    ///
    /// * `desc` - The render pass descriptor
    ///
    /// # Returns
    ///
    /// A wgpu `RenderPass` ready for drawing commands, or None if resources are missing.
    pub fn begin_render_pass(&mut self, desc: &RenderPassDesc) -> Option<RenderPass<'_>> {
        // Build color attachments
        let color_attachments: Vec<Option<RenderPassColorAttachment<'_>>> = desc
            .color_attachments
            .iter()
            .filter_map(|attachment| {
                let view = self.registry.get_texture_view(attachment.texture)?;
                let resolve_target = attachment
                    .resolve_target
                    .and_then(|h| self.registry.get_texture_view(h));

                Some(Some(RenderPassColorAttachment {
                    view,
                    resolve_target,
                    ops: Operations {
                        load: match attachment.clear_color {
                            Some(c) => LoadOp::Clear(Color {
                                r: f64::from(c[0]),
                                g: f64::from(c[1]),
                                b: f64::from(c[2]),
                                a: f64::from(c[3]),
                            }),
                            None => LoadOp::Load,
                        },
                        store: if attachment.store {
                            StoreOp::Store
                        } else {
                            StoreOp::Discard
                        },
                    },
                    depth_slice: None,
                }))
            })
            .collect();

        // Build depth attachment
        let depth_stencil_attachment = desc.depth_attachment.as_ref().and_then(|depth| {
            let view = self.registry.get_texture_view(depth.texture)?;
            Some(RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load: if depth.clear {
                        LoadOp::Clear(depth.clear_value)
                    } else {
                        LoadOp::Load
                    },
                    store: if depth.store {
                        StoreOp::Store
                    } else {
                        StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            })
        });

        let pass = self.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some(&desc.name),
            color_attachments: &color_attachments,
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        Some(pass)
    }

    /// Begins a render pass with explicit wgpu texture views.
    ///
    /// This is a lower-level method for when you have direct access to wgpu views.
    ///
    /// # Arguments
    ///
    /// * `label` - Debug label for the pass
    /// * `color_views` - Color attachment views with clear colors
    /// * `depth_view` - Optional depth attachment view
    ///
    /// # Returns
    ///
    /// A wgpu `RenderPass` ready for drawing commands.
    pub fn begin_render_pass_raw<'b>(
        encoder: &'b mut CommandEncoder,
        label: &str,
        color_attachments: &'b [Option<RenderPassColorAttachment<'b>>],
        depth_stencil_attachment: Option<RenderPassDepthStencilAttachment<'b>>,
    ) -> RenderPass<'b> {
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            color_attachments,
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Returns a mutable reference to the command encoder.
    ///
    /// Use this for operations that don't go through the render pass abstraction.
    #[must_use]
    pub fn encoder_mut(&mut self) -> &mut CommandEncoder {
        self.encoder
    }
}

/// Context provided to compute pass execution.
///
/// Similar to `RenderPassContext` but for compute shaders.
pub struct ComputePassContext<'a> {
    /// The wgpu device.
    device: &'a Device,
    /// The wgpu queue.
    queue: &'a Queue,
    /// Command encoder for recording commands.
    encoder: &'a mut CommandEncoder,
    /// Resource registry for looking up handles.
    registry: &'a ResourceRegistry,
}

impl<'a> ComputePassContext<'a> {
    /// Creates a new compute pass context.
    #[must_use]
    pub fn new(
        device: &'a Device,
        queue: &'a Queue,
        encoder: &'a mut CommandEncoder,
        registry: &'a ResourceRegistry,
    ) -> Self {
        Self {
            device,
            queue,
            encoder,
            registry,
        }
    }

    /// Returns the wgpu device.
    #[must_use]
    pub fn device(&self) -> &Device {
        self.device
    }

    /// Returns the wgpu queue.
    #[must_use]
    pub fn queue(&self) -> &Queue {
        self.queue
    }

    /// Gets a texture view by handle.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<&TextureView> {
        self.registry.get_texture_view(handle)
    }

    /// Gets a buffer by handle.
    #[must_use]
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&Buffer> {
        self.registry.get_buffer(handle)
    }

    /// Begins a compute pass.
    ///
    /// # Arguments
    ///
    /// * `label` - Debug label for the pass
    ///
    /// # Returns
    ///
    /// A wgpu `ComputePass` ready for dispatch commands.
    pub fn begin_compute_pass(&mut self, label: &str) -> wgpu::ComputePass<'_> {
        self.encoder
            .begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(label),
                timestamp_writes: None,
            })
    }

    /// Returns a mutable reference to the command encoder.
    #[must_use]
    pub fn encoder_mut(&mut self) -> &mut CommandEncoder {
        self.encoder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pass_id() {
        let id = PassId::new(42);
        assert_eq!(id.value(), 42);

        let id_from: PassId = 10.into();
        assert_eq!(id_from.value(), 10);
    }

    #[test]
    fn test_color_attachment_desc() {
        let handle = TextureHandle::new(0, 1);

        let clear = ColorAttachmentDesc::clear(handle, [1.0, 0.0, 0.0, 1.0]);
        assert!(clear.clear_color.is_some());
        assert!(clear.store);

        let load = ColorAttachmentDesc::load(handle);
        assert!(load.clear_color.is_none());
        assert!(load.store);

        let discard = ColorAttachmentDesc::discard(handle);
        assert!(!discard.store);
    }

    #[test]
    fn test_depth_attachment_desc() {
        let handle = TextureHandle::new(0, 1);

        let clear = DepthAttachmentDesc::clear(handle);
        assert!(clear.clear);
        assert_eq!(clear.clear_value, 1.0);
        assert!(clear.store);
        assert!(!clear.read_only);

        let load = DepthAttachmentDesc::load(handle);
        assert!(!load.clear);
        assert!(load.store);

        let read_only = DepthAttachmentDesc::read_only(handle);
        assert!(read_only.read_only);
        assert!(!read_only.store);
    }

    #[test]
    fn test_render_pass_builder() {
        let color = TextureHandle::new(0, 1);
        let depth = TextureHandle::new(1, 1);
        let input = TextureHandle::new(2, 1);
        let output = TextureHandle::new(3, 1);
        let buffer = BufferHandle::new(0, 1);

        let pass = RenderPassBuilder::new("Test Pass")
            .add_color_attachment(color, Some([0.0, 0.0, 0.0, 1.0]))
            .set_depth_attachment(depth, true)
            .read(input)
            .write(output)
            .read_buffer(buffer)
            .build();

        assert_eq!(pass.name, "Test Pass");
        assert_eq!(pass.color_attachments.len(), 1);
        assert!(pass.depth_attachment.is_some());
        assert_eq!(pass.read_textures.len(), 1);
        assert_eq!(pass.write_textures.len(), 1);
        assert_eq!(pass.read_buffers.len(), 1);
    }

    #[test]
    fn test_render_pass_desc_outputs() {
        let color = TextureHandle::new(0, 1);
        let depth = TextureHandle::new(1, 1);
        let extra = TextureHandle::new(2, 1);

        let pass = RenderPassBuilder::new("Test")
            .add_color_attachment(color, None)
            .set_depth_attachment(depth, true)
            .write(extra)
            .build();

        let outputs = pass.output_textures();
        assert_eq!(outputs.len(), 3);
        assert!(outputs.contains(&color));
        assert!(outputs.contains(&depth));
        assert!(outputs.contains(&extra));
    }

    #[test]
    fn test_compute_pass_builder() {
        let input = TextureHandle::new(0, 1);
        let output = TextureHandle::new(1, 1);
        let buffer = BufferHandle::new(0, 1);

        let pass = ComputePassBuilder::new("Compute Test")
            .read(input)
            .write(output)
            .read_buffer(buffer)
            .set_dispatch(64, 64, 1)
            .build();

        assert_eq!(pass.name, "Compute Test");
        assert_eq!(pass.read_textures.len(), 1);
        assert_eq!(pass.write_textures.len(), 1);
        assert_eq!(pass.dispatch, [64, 64, 1]);
    }
}
