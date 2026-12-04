//! Render Graph core module for Vibe renderer.
//!
//! This module provides a render graph abstraction for organizing and executing
//! GPU rendering operations. The render graph automatically handles resource
//! dependencies, synchronization, and efficient execution ordering.
//!
//! # Overview
//!
//! A render graph consists of:
//! - **Resources**: Textures and buffers used during rendering
//! - **Passes**: Render or compute operations that read/write resources
//! - **Dependencies**: Automatically determined from resource usage
//!
//! # Architecture
//!
//! The render graph module is organized into:
//! - `handle`: Type-safe resource handles with generation counters
//! - `resource`: Resource descriptors and the resource registry
//! - `pass`: Render and compute pass builders
//! - `graph`: Main `RenderGraph` struct for building graphs
//! - `compiler`: Graph compilation with topological sorting
//! - `executor`: Graph execution with resource pooling
//! - [`aliasing`]: Resource aliasing for memory optimization
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::graph::{
//!     RenderGraph, RenderPassBuilder, TextureDesc, BufferDesc,
//! };
//!
//! // Create a render graph
//! let mut graph = RenderGraph::new();
//!
//! // Create transient resources
//! let hdr_target = graph.create_texture("HDR Target", TextureDesc::hdr_target(1920, 1080));
//! let depth = graph.create_texture("Depth", TextureDesc::depth_buffer(1920, 1080));
//!
//! // Add a render pass
//! graph.add_render_pass(
//!     RenderPassBuilder::new("Main Pass")
//!         .add_color_attachment(hdr_target, Some([0.0, 0.0, 0.0, 1.0]))
//!         .set_depth_attachment(depth, true)
//!         .build(),
//!     |ctx| {
//!         // Render the scene
//!     },
//! );
//!
//! // Compile and execute
//! let compiled = graph.compile().expect("Graph compilation failed");
//! compiled.execute(&device, &queue);
//! ```
//!
//! # Resource Handles
//!
//! Resources are referenced through type-safe handles that include generation
//! counters to detect stale references:
//!
//! ```ignore
//! use vibe_renderer::graph::{TextureHandle, BufferHandle};
//!
//! // Handles are Copy and can be freely stored
//! let texture: TextureHandle = registry.create_texture(&device, desc);
//!
//! // Handles can be validated
//! if let Some(view) = registry.get_texture_view(texture) {
//!     // Use the view
//! }
//!
//! // Releasing a resource invalidates the handle
//! registry.release_texture(texture);
//! assert!(registry.get_texture_view(texture).is_none());
//! ```
//!
//! # Pass Builders
//!
//! Passes are constructed using fluent builders that declare resource dependencies:
//!
//! ```ignore
//! use vibe_renderer::graph::RenderPassBuilder;
//!
//! let shadow_pass = RenderPassBuilder::new("Shadow Pass")
//!     .set_depth_attachment(shadow_map, true)
//!     .read_buffer(transform_buffer)
//!     .build();
//!
//! let lighting_pass = RenderPassBuilder::new("Lighting Pass")
//!     .add_color_attachment(hdr_target, Some([0.0, 0.0, 0.0, 1.0]))
//!     .set_depth_attachment(depth, true)
//!     .read(shadow_map)  // Creates dependency on shadow_pass
//!     .read(gbuffer_albedo)
//!     .read(gbuffer_normal)
//!     .build();
//! ```
//!
//! # Graph Compilation
//!
//! The render graph is compiled before execution, which performs:
//! - Dependency analysis from resource read/write declarations
//! - Topological sorting for correct execution order
//! - Cycle detection with clear error messages
//! - Resource lifetime analysis for aliasing optimization
//!
//! ```ignore
//! let compiled = graph.compile()?;
//!
//! // Check execution order
//! for pass in compiled.execution_order() {
//!     println!("Pass: {}", pass.name());
//! }
//! ```
//!
//! # Resource Pooling
//!
//! The executor uses a resource pool to reuse GPU resources across frames:
//!
//! ```ignore
//! let mut pool = ResourcePool::new();
//!
//! // In render loop:
//! let compiled = graph.compile()?;
//! compiled.execute_with_pool(&device, &queue, &mut pool);
//! pool.recycle(); // Return resources to pool for next frame
//! ```
//!
//! # Design Goals
//!
//! - **Type Safety**: Handles prevent mixing up different resource types
//! - **Automatic Synchronization**: Dependencies are inferred from resource usage
//! - **Efficient Execution**: Passes can be reordered and parallelized where possible
//! - **Memory Optimization**: Resource aliasing reduces VRAM usage
//! - **Debugging**: Named resources and passes for easy debugging

pub mod aliasing;
mod compiler;
mod executor;
mod graph;
mod handle;
mod pass;
mod resource;

// Re-export handle types
pub use handle::{
    BufferHandle, BufferMarker, Generation, ResourceHandle, SamplerHandle, SamplerMarker,
    TextureHandle, TextureMarker,
};

// Re-export resource types
pub use resource::{BufferDesc, ResourceRegistry, SamplerDesc, TextureDesc, TextureViewDesc};

// Re-export pass types
pub use pass::{
    ColorAttachmentDesc, ComputePassBuilder, ComputePassContext, ComputePassDesc,
    DepthAttachmentDesc, PassId, RenderPassBuilder, RenderPassContext, RenderPassDesc,
};

// Re-export graph types
pub use graph::{
    ComputePassCallback, ComputePassExecutionContext, ComputePassNode, ImportedBuffer,
    ImportedTexture, PassNode, RenderGraph, RenderPassCallback, RenderPassExecutionContext,
    RenderPassNode, TextureResource, TransientBuffer, TransientTexture,
};

// Re-export compiler types
pub use compiler::{compile, CompileError, CompiledGraph, ResourceAllocations, ResourceLifetimes};

// Re-export executor types
pub use executor::{
    GraphExecuteError, GraphExecutor, GraphImports, PassTime, PooledBuffer, PooledTexture,
    ResourcePool,
};

// Re-export aliasing types
pub use aliasing::{
    combine_buffer_usages, combine_texture_usages, AliasingOptimizer, AliasingStats,
    BufferCompatibility, TextureCompatibility,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify that key types are accessible
        let _: TextureHandle = TextureHandle::new(0, 1);
        let _: BufferHandle = BufferHandle::new(0, 1);
        let _: SamplerHandle = SamplerHandle::new(0, 1);
        let _: PassId = PassId::new(0);

        // Verify descriptors have defaults
        let _texture_desc = TextureDesc::default();
        let _buffer_desc = BufferDesc::default();
        let _sampler_desc = SamplerDesc::default();

        // Verify builders can be created
        let _ = RenderPassBuilder::new("Test");
        let _ = ComputePassBuilder::new("Test");
    }

    #[test]
    fn test_texture_desc_factories() {
        let hdr = TextureDesc::hdr_target(1920, 1080);
        assert_eq!(hdr.width, 1920);
        assert_eq!(hdr.height, 1080);
        assert_eq!(hdr.format, wgpu::TextureFormat::Rgba16Float);

        let depth = TextureDesc::depth_buffer(1920, 1080);
        assert_eq!(depth.format, wgpu::TextureFormat::Depth32Float);

        let storage = TextureDesc::storage(256, 256, wgpu::TextureFormat::Rgba8Unorm);
        assert!(storage.usage.contains(wgpu::TextureUsages::STORAGE_BINDING));
    }

    #[test]
    fn test_buffer_desc_factories() {
        let uniform = BufferDesc::uniform(256);
        assert!(uniform.usage.contains(wgpu::BufferUsages::UNIFORM));

        let storage = BufferDesc::storage(1024);
        assert!(storage.usage.contains(wgpu::BufferUsages::STORAGE));

        let vertex = BufferDesc::vertex(4096);
        assert!(vertex.usage.contains(wgpu::BufferUsages::VERTEX));

        let index = BufferDesc::index(2048);
        assert!(index.usage.contains(wgpu::BufferUsages::INDEX));
    }

    #[test]
    fn test_sampler_desc_factories() {
        let linear_clamp = SamplerDesc::linear_clamp();
        assert_eq!(linear_clamp.mag_filter, wgpu::FilterMode::Linear);
        assert_eq!(linear_clamp.address_mode_u, wgpu::AddressMode::ClampToEdge);

        let linear_repeat = SamplerDesc::linear_repeat();
        assert_eq!(linear_repeat.address_mode_u, wgpu::AddressMode::Repeat);

        let nearest = SamplerDesc::nearest();
        assert_eq!(nearest.mag_filter, wgpu::FilterMode::Nearest);

        let depth = SamplerDesc::depth_compare();
        assert!(depth.compare.is_some());
    }

    #[test]
    fn test_pass_builder_chain() {
        let color = TextureHandle::new(0, 1);
        let depth = TextureHandle::new(1, 1);
        let shadow_map = TextureHandle::new(2, 1);
        let uniform = BufferHandle::new(0, 1);

        let pass = RenderPassBuilder::new("Deferred Lighting")
            .add_color_attachment(color, Some([0.0, 0.0, 0.0, 1.0]))
            .set_depth_attachment(depth, false)
            .read(shadow_map)
            .read_buffer(uniform)
            .build();

        assert_eq!(pass.name, "Deferred Lighting");
        assert_eq!(pass.color_attachments.len(), 1);
        assert!(pass.depth_attachment.is_some());
        assert_eq!(pass.read_textures.len(), 1);
        assert_eq!(pass.read_buffers.len(), 1);

        // Verify outputs
        let outputs = pass.output_textures();
        assert!(outputs.contains(&color));
        // Depth with load (clear=false) and store still outputs
        assert!(outputs.contains(&depth));
    }

    #[test]
    fn test_resource_registry_empty() {
        let registry = ResourceRegistry::new();
        assert_eq!(registry.texture_count(), 0);
        assert_eq!(registry.buffer_count(), 0);
        assert_eq!(registry.sampler_count(), 0);
    }

    #[test]
    fn test_handle_type_safety() {
        // These are different types and cannot be mixed
        let texture: TextureHandle = TextureHandle::new(0, 1);
        let buffer: BufferHandle = BufferHandle::new(0, 1);
        let sampler: SamplerHandle = SamplerHandle::new(0, 1);

        // Each has the same index/generation but they're different types
        assert_eq!(texture.index(), buffer.index());
        assert_eq!(texture.generation(), sampler.generation());

        // Type system prevents mixing:
        // let _: TextureHandle = buffer; // This would not compile
    }
}
