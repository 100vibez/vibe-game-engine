//! Common ray queries for the renderer (REQ-RND-027, ADR-0170).
//!
//! A scene has immutable indexed meshes and material coverage, with an affine transform per
//! instance. Both implementations expose the same WGSL functions and hit identities. The
//! hardware implementation creates acceleration structures only on a device whose startup
//! check passed. The software implementation uses the existing tree of boxes.

#[cfg(not(target_arch = "wasm32"))]
mod built;
#[cfg(not(target_arch = "wasm32"))]
mod cache;
mod device;
mod geometry;
mod hardware;
mod materials;
mod pipeline;
#[cfg(not(target_arch = "wasm32"))]
mod raster_materials;
#[cfg(not(target_arch = "wasm32"))]
mod raster_transforms;
#[cfg(not(target_arch = "wasm32"))]
mod readback;
mod scene;
pub(crate) mod shadows;
mod snapshot;
mod software;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
mod wait;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// The token of the recording of the graph that commands belong to, if the graph records them.
pub(crate) type Recording<'a> = Option<&'a std::sync::Arc<crate::graph::GraphSubmission>>;

#[cfg(not(target_arch = "wasm32"))]
pub use cache::{
    CachedRasterCoverage, CachedRasterPiece, CachedRasterScene, RasterRayCache, RayCacheStats,
};
pub use device::RayDevice;
pub use geometry::RayInstance;
pub use materials::{Coverage, RayMaterial};
#[cfg(not(target_arch = "wasm32"))]
pub use raster_materials::{RasterCoverage, RasterRayMaterial};
pub use scene::RayScene;
pub use shadows::{RayLamp, RayShadowDenoiser};
pub use snapshot::{RasterInstanceKey, RasterRaySnapshot};

/// Additional mesh usages only on devices created with native ray queries.
pub(crate) fn raster_mesh_usage(device: &wgpu::Device) -> wgpu::BufferUsages {
    hardware::raster_mesh_usage(device)
}

/// The backend requested by the caller, before the device is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RayPreference {
    /// Use ray queries if the device passes the startup check, otherwise use compute shaders.
    #[default]
    Auto,
    /// Require the device's ray queries and fail if unavailable or the check fails.
    Hardware,
    /// Use compute shaders, without requesting experimental device features.
    Software,
}

/// The backend selected after checking the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayBackend {
    Hardware,
    Software,
}

/// The reasons a ray device, scene, or query could not be made.
#[derive(Debug, thiserror::Error)]
pub enum RayError {
    #[error("no ray device adapter: {0}")]
    NoAdapter(String),
    #[error("hardware ray queries unsupported: {0}")]
    UnsupportedHardware(String),
    #[error("ray device: {0}")]
    Device(String),
    #[error("hardware ray queries unavailable: {0}")]
    Hardware(String),
    #[error("invalid ray scene: {0}")]
    Scene(String),
    #[error("ray resource limit: {0}")]
    Limit(String),
    #[error("ray query: {0}")]
    Query(String),
}

impl RayError {
    /// No adapter was found for the ray device. The reason names the graphics APIs that
    /// the engine draws with.
    pub(crate) fn no_adapter(error: wgpu::RequestAdapterError) -> Self {
        Self::NoAdapter(crate::RenderError::from(error).to_string())
    }
}

/// Instance mask bit selected by the one traced lamp. Other ray consumers can use the
/// remaining bits independently of that lamp's caster exclusions.
pub const LAMP_SHADOW_MASK: u8 = 0x01;

/// A world-space ray with a unit direction, distance interval, and an instance mask.
/// An intersection at the origin is excluded. Positive endpoint intersections may or may
/// not be reported; callers must keep intended hits away from both interval endpoints.
/// The same layout is used by WGSL. A hit is reported only when both 8-bit masks share a bit.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Ray {
    pub origin: [f32; 3],
    pub min: f32,
    pub direction: [f32; 3],
    pub max: f32,
    pub mask: u32,
    pub _padding: [u32; 3],
}

impl Ray {
    /// The caller supplies a finite origin and unit direction, and `0 <= min <= max < 1e20`.
    #[must_use]
    pub fn new(origin: Vec3, direction: Vec3, min: f32, max: f32) -> Self {
        Self {
            origin: origin.to_array(),
            min,
            direction: direction.to_array(),
            max,
            mask: 0xff,
            _padding: [0; 3],
        }
    }
}

/// A hit in the scene used by the query. The instance is its index in the scene's instance
/// list, and the primitive is its original indexed triangle number. A miss has instance
/// `u32::MAX`. Barycentrics give the weights of vertices 1 and 2, respectively. All triangles
/// are two-sided; front_face is 1 when the ray meets the front of the transformed triangle.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Hit {
    pub distance: f32,
    pub instance: u32,
    pub primitive: u32,
    pub material: u32,
    pub barycentrics: [f32; 2],
    pub front_face: u32,
    pub _padding: u32,
}

impl Hit {
    /// Whether this ray found a surface.
    #[must_use]
    pub fn found(self) -> bool {
        self.instance != u32::MAX
    }
}

/// Whether a batch returns the nearest accepted hit, or any accepted hit for visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    Nearest,
    Any,
}
