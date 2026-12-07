//! High-level rendering abstraction that hides wgpu details.
//!
//! This module provides opaque handle types and a `RenderWorld` resource
//! that manages GPU resources without exposing wgpu internals to users.
//!
//! # Example
//!
//! ```rust,ignore
//! use vibe_renderer::{RenderWorld, MeshHandle, PrimitiveType};
//!
//! fn setup(render_world: &mut RenderWorld) {
//!     // Load a primitive mesh
//!     let cube_handle = render_world.load_primitive(PrimitiveType::Cube);
//!
//!     // Use the handle for rendering
//! }
//! ```

use crate::{GpuMesh, MeshData, PrimitiveType, RenderContext, UnlitPipeline};

/// Opaque handle to a GPU mesh.
///
/// This handle hides the underlying wgpu buffer implementation
/// and provides a stable API for referencing meshes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshHandle(pub(crate) usize);

impl MeshHandle {
    /// Returns the internal ID of this handle.
    #[inline]
    #[must_use]
    pub fn id(&self) -> usize {
        self.0
    }
}

/// Opaque handle to a GPU texture.
///
/// This handle hides the underlying wgpu texture implementation
/// and provides a stable API for referencing textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureHandle(pub(crate) usize);

impl TextureHandle {
    /// Returns the internal ID of this handle.
    #[inline]
    #[must_use]
    pub fn id(&self) -> usize {
        self.0
    }
}

/// GPU texture wrapper (internal use).
pub(crate) struct GpuTexture {
    #[allow(dead_code)]
    pub texture: wgpu::Texture,
    #[allow(dead_code)]
    pub view: wgpu::TextureView,
    #[allow(dead_code)]
    pub sampler: wgpu::Sampler,
}

/// Cached handles for common primitive types.
#[derive(Default)]
struct PrimitiveCache {
    cube: Option<MeshHandle>,
    plane: Option<MeshHandle>,
    sphere_16: Option<MeshHandle>, // Default sphere with 16 subdivisions
}

/// High-level render world that manages GPU resources.
///
/// This resource wraps the underlying `RenderContext` and provides
/// a simpler API for loading meshes and textures without exposing
/// wgpu types to users.
pub struct RenderWorld {
    /// Internal render context (wgpu state).
    pub(crate) context: RenderContext,
    /// Loaded GPU meshes.
    meshes: Vec<GpuMesh>,
    /// Cached handles for basic primitives.
    primitive_cache: PrimitiveCache,
    /// Loaded GPU textures.
    textures: Vec<GpuTexture>,
    /// Render pipeline (optional, created on demand).
    pipeline: Option<UnlitPipeline>,
}
vibe_core::resource!(RenderWorld);

impl RenderWorld {
    /// Creates a new `RenderWorld` from a `RenderContext`.
    pub fn new(context: RenderContext) -> Self {
        Self {
            context,
            meshes: Vec::new(),
            primitive_cache: PrimitiveCache::default(),
            textures: Vec::new(),
            pipeline: None,
        }
    }

    /// Loads a mesh from `MeshData`, returning an opaque handle.
    pub fn load_mesh(&mut self, data: &MeshData) -> MeshHandle {
        let gpu_mesh = GpuMesh::from_mesh_data(&self.context.device, data);
        let handle = MeshHandle(self.meshes.len());
        self.meshes.push(gpu_mesh);
        handle
    }

    /// Loads a primitive mesh, caching common types for reuse.
    pub fn load_primitive(&mut self, primitive: PrimitiveType) -> MeshHandle {
        // Check cache for common primitives
        match &primitive {
            PrimitiveType::Cube => {
                if let Some(handle) = self.primitive_cache.cube {
                    return handle;
                }
            }
            PrimitiveType::Plane => {
                if let Some(handle) = self.primitive_cache.plane {
                    return handle;
                }
            }
            PrimitiveType::Sphere { subdivisions: 16 } => {
                if let Some(handle) = self.primitive_cache.sphere_16 {
                    return handle;
                }
            }
            _ => {}
        }

        // Generate mesh data
        let data = match &primitive {
            PrimitiveType::Cube => MeshData::cube(),
            PrimitiveType::Plane => MeshData::plane(),
            PrimitiveType::Sphere { subdivisions } => {
                MeshData::sphere(*subdivisions, subdivisions / 2)
            }
            PrimitiveType::Capsule { .. } => MeshData::cube(), // Fallback
            PrimitiveType::Cylinder { .. } => MeshData::cube(), // Fallback
        };

        let handle = self.load_mesh(&data);

        // Cache common primitives
        match &primitive {
            PrimitiveType::Cube => self.primitive_cache.cube = Some(handle),
            PrimitiveType::Plane => self.primitive_cache.plane = Some(handle),
            PrimitiveType::Sphere { subdivisions: 16 } => {
                self.primitive_cache.sphere_16 = Some(handle);
            }
            _ => {}
        }

        handle
    }

    /// Gets a GPU mesh by handle.
    pub fn get_mesh(&self, handle: MeshHandle) -> Option<&GpuMesh> {
        self.meshes.get(handle.0)
    }

    /// Returns the surface dimensions.
    pub fn size(&self) -> (u32, u32) {
        (
            self.context.surface_config.width,
            self.context.surface_config.height,
        )
    }

    /// Notifies the render world of a window resize.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.context.resize(width, height);
    }

    /// Gets the current surface texture for rendering.
    pub fn get_current_texture(&self) -> Result<wgpu::SurfaceTexture, crate::SurfaceError> {
        self.context.get_current_texture()
    }

    /// Ensures the render pipeline is created.
    pub fn ensure_pipeline(&mut self) -> &UnlitPipeline {
        if self.pipeline.is_none() {
            let format = self.context.surface_config.format;
            self.pipeline = Some(UnlitPipeline::new(&self.context.device, format));
        }
        self.pipeline.as_ref().unwrap()
    }

    /// Returns a reference to the internal device (for advanced use).
    ///
    /// **Note**: This exposes wgpu internals and should only be used
    /// for advanced rendering scenarios.
    pub fn device(&self) -> &wgpu::Device {
        &self.context.device
    }

    /// Returns a reference to the internal queue (for advanced use).
    ///
    /// **Note**: This exposes wgpu internals and should only be used
    /// for advanced rendering scenarios.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.context.queue
    }

    /// Returns the surface format.
    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.context.surface_config.format
    }

    /// Returns the number of loaded meshes.
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// Returns the number of loaded textures.
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }
}

impl std::fmt::Debug for RenderWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderWorld")
            .field("meshes", &self.meshes.len())
            .field("textures", &self.textures.len())
            .field("size", &self.size())
            .finish()
    }
}

/// Component marking an entity as renderable.
///
/// Entities with this component (along with `Mesh` and `Material`)
/// will be automatically rendered by the render system.
#[derive(Clone, Debug, Default)]
pub struct Renderable {
    /// Handle to the GPU mesh (set by the render system).
    pub mesh_handle: Option<MeshHandle>,
    /// Whether this entity should be rendered.
    pub visible: bool,
}
vibe_core::component!(Renderable);

impl Renderable {
    /// Creates a new visible renderable.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mesh_handle: None,
            visible: true,
        }
    }

    /// Creates a renderable with a pre-assigned mesh handle.
    #[must_use]
    pub fn with_mesh(handle: MeshHandle) -> Self {
        Self {
            mesh_handle: Some(handle),
            visible: true,
        }
    }

    /// Sets whether this entity should be rendered.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}
