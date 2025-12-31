//! WebGPU-based 3D rendering for Vibe.
//!
//! This crate provides rendering capabilities including:
//! - WebGPU initialization and management
//! - Camera and viewport handling
//! - Mesh and material systems
//! - Forward rendering pipeline
//! - Shader compilation and management

// Module declarations
mod camera;
mod context;
mod error;
mod pipeline;
mod plugin;

pub mod material;
pub mod mesh;
pub mod shader;
pub mod systems;
pub mod vertex;

// Public exports
pub use camera::{Camera, CameraUniform, Projection};
pub use context::RenderContext;
pub use error::RenderError;
pub use material::{Material, ModelUniform};
pub use mesh::{GpuMesh, Mesh, MeshData, MeshSource, PrimitiveType};
pub use pipeline::{TexturedPipeline, UnlitPipeline};
pub use plugin::RenderPlugin;
pub use vertex::Vertex;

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
