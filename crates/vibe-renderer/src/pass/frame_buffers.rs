//! What belongs to the view and to the scene, as the passes read it (ADR-0010, section 2).

use std::sync::Arc;

use wgpu::Buffer;

/// The buffers made from the camera of the view that is drawn.
#[derive(Debug, Clone)]
pub struct ViewBuffers {
    /// `CameraUniform`: view, projection and position of the camera.
    pub camera: Arc<Buffer>,
    /// `SkyboxUniform`: the sky as the camera sees it.
    pub sky: Arc<Buffer>,
    /// `LightingUniform`: the sun and the ambient light, with the clusters of this view.
    pub lighting: Arc<Buffer>,
    /// The lamps in each cluster of this view. See `LightClusters::lists`.
    pub lamp_lists: Arc<Buffer>,
}

/// The buffers that are the same for every view of the scene.
#[derive(Debug, Clone)]
pub struct SceneBuffers {
    /// Array of `LampUniform`.
    pub lamps: Arc<Buffer>,
    /// `FogUniform`.
    pub fog: Arc<Buffer>,
    /// Whether the fog is on, so that the passes that draw it differently can choose.
    pub fog_enabled: bool,
    /// Whether the fog scatters the light of lamps and of the sun: it is on, lit, and
    /// exponential.
    pub fog_scatters: bool,
    /// The contents of `lamps`.
    pub lamp_values: Arc<[crate::LampUniform]>,
    /// `ContactShadowUniform`.
    pub contact_shadow: Arc<Buffer>,
    /// The table of the looks of surfaces, sixteen `LookUniform`, in a scene with looks
    /// (ADR-0218).
    pub looks: Option<Arc<Buffer>>,
    /// Another number whenever the fog that is drawn changes, or what it reads of the table
    /// of the looks, for what keeps a picture of the scene. The light of the fog does not
    /// count: the lights of the scene say that.
    pub air_version: u64,
}
