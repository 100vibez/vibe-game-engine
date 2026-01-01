//! WebGPU-based 3D rendering for Vibe.
//!
//! This crate provides rendering capabilities including:
//! - WebGPU initialization and management
//! - Camera and viewport handling
//! - Mesh and material systems
//! - Forward rendering pipeline
//! - Shader compilation and management
//!
//! # High-Level API
//!
//! For most users, the high-level types are recommended:
//! - [`RenderWorld`] - Manages GPU resources with opaque handles
//! - [`MeshHandle`] / [`TextureHandle`] - Opaque resource references
//! - [`Renderable`] - Marks entities for automatic rendering
//!
//! # Low-Level API
//!
//! For advanced use cases, direct wgpu access is available through:
//! - [`RenderContext`] - Direct wgpu state access

// Module declarations
mod camera;
mod context;
mod error;
mod pipeline;
mod plugin;
mod render_world;

pub mod material;
pub mod mesh;
pub mod shader;
pub mod systems;
pub mod vertex;

// High-level exports (recommended)
pub use render_world::{MeshHandle, RenderWorld, Renderable, TextureHandle};

// Component/resource exports
pub use camera::{Camera, CameraUniform, Projection};
pub use error::RenderError;
pub use material::{Material, ModelUniform};
pub use mesh::{GpuMesh, Mesh, MeshData, MeshSource, PrimitiveType};
pub use plugin::RenderPlugin;
pub use vertex::Vertex;

// Low-level exports (for advanced use)
pub use context::RenderContext;
pub use pipeline::{TexturedPipeline, UnlitPipeline};

/// Version information for the renderer crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Placeholder struct to ensure the crate compiles.
pub struct Renderer;

impl Renderer {
    /// Creates a new renderer instance.
    pub fn new() -> Self {
        Self
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}
