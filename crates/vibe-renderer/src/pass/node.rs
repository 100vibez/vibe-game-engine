//! Node trait and related types for the render pass system.
//!
//! The [`Node`] trait defines the interface that all render passes must implement.
//! It is inspired by the render graph patterns of shipped engines.

use std::any::Any;
use std::cell::RefCell;
use std::sync::{Arc, RwLock, RwLockReadGuard};

use wgpu::{BindGroup, Buffer, CommandEncoder, Device, Queue, Sampler, TextureFormat, TextureView};

use super::frame_buffers::{SceneBuffers, ViewBuffers};
use super::frame_settings::FrameSettings;
use super::kept_bind_groups::KeptBindGroups;
use super::outputs::PassOutputs;
use super::targets::TargetViews;
use crate::gi::VolumePlace;
use crate::objects::{CameraLists, ObjectTable};
use crate::pipeline_builder::Unmade;
use crate::reflection_probes::ProbeScene;
use crate::sky::AirSource;
use crate::sprite::SpriteFrame;
use crate::text::WorldTextFrame;

/// Unique identifier for a node in the pass system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

impl NodeId {
    /// Returns the underlying ID value.
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.0
    }
}

impl From<u32> for NodeId {
    fn from(id: u32) -> Self {
        Self(id)
    }
}

/// Errors that can occur during node execution.
#[derive(Debug, Clone)]
pub enum NodeError {
    /// A required resource was missing.
    MissingResource(String),
    /// A GPU operation failed.
    GpuError(String),
    /// The node's configuration is invalid.
    InvalidConfiguration(String),
    /// A generic execution error.
    ExecutionFailed(String),
}

impl std::fmt::Display for NodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NodeError::MissingResource(name) => write!(f, "missing resource: {name}"),
            NodeError::GpuError(msg) => write!(f, "GPU error: {msg}"),
            NodeError::InvalidConfiguration(msg) => write!(f, "invalid configuration: {msg}"),
            NodeError::ExecutionFailed(msg) => write!(f, "execution failed: {msg}"),
        }
    }
}

impl std::error::Error for NodeError {}

/// Context provided to nodes during execution.
///
/// This context gives nodes access to GPU resources and frame information.
pub struct NodeContext<'a> {
    /// The WebGPU device.
    pub device: &'a Device,
    /// The WebGPU queue.
    pub queue: &'a Queue,
    /// Command encoder for recording GPU commands.
    pub encoder: &'a mut CommandEncoder,
    /// The bind groups that the pass keeps from frame to frame.
    pub(crate) bind_groups: &'a mut KeptBindGroups,
    /// Current frame index (for double/triple buffering).
    pub frame_index: u64,
    /// Time since last frame in seconds.
    pub delta_time: f32,
    /// Surface texture format.
    pub surface_format: TextureFormat,
}

/// Render targets, uniform buffers and scene data shared by the passes of a frame.
///
/// `outputs` is a `RefCell`, so that a pass can give what it makes to the passes after it
/// from its `run()` method, which takes `&PassResources`.
pub struct PassResources {
    /// What the passes of this frame have made for the passes after them.
    pub outputs: RefCell<PassOutputs>,
    /// The textures of the frame that the graph makes.
    pub targets: TargetViews,
    /// The buffers made from the camera of the view. The engine fills them before the frame.
    pub view: Option<ViewBuffers>,
    /// The buffers that are the same for every view. The engine fills them before the frame.
    pub scene: Option<SceneBuffers>,
    /// Render target dimensions.
    pub target_size: (u32, u32),
    /// Current frame index.
    pub frame_index: u64,
    /// Delta time in seconds.
    pub delta_time: f32,
    /// Reuse the exposure buffer without metering this view (ADR-0151).
    pub hold_exposure: bool,
    /// Surface format.
    pub surface_format: TextureFormat,
    /// The horizontal mirror selected by the scene.
    pub water: Option<crate::WaterBody>,
    /// Everything that can be drawn.
    pub objects: Option<Arc<RwLock<ObjectTable>>>,
    /// Ray geometry captured from the same material rows and transforms, when enabled.
    pub ray_snapshot: Option<crate::rays::RasterRaySnapshot>,
    /// One eligible lamp, in the same index order as the lighting buffers.
    pub ray_lamp: Option<crate::rays::RayLamp>,
    /// The sprites, from the first one on.
    pub sprites: Option<SpriteFrame>,
    /// The texts in the world, from the first one on.
    pub world_text: Option<WorldTextFrame>,
    /// What the camera sees of it.
    pub camera_lists: Arc<CameraLists>,
    /// The suns and the lamps, which the probes follow one by one (ADR-0213).
    pub lights: Arc<crate::light_uniform::Lighting>,
    /// Another number whenever the sky changes.
    pub sky_version: u64,
    /// Another number whenever a light or the sky changes. The shadow maps of lamps do not count.
    pub light_version: u64,
    /// Another number whenever other lamps have a shadow map than before.
    pub lamp_maps_version: u64,
    /// The reflection probes of the scene (ADR-0095).
    pub reflection_probes: ProbeScene,
    /// The volumes of light probes of the scene (ADR-0119).
    pub probe_volumes: Arc<[VolumePlace]>,
    /// Camera view matrix for effects that need camera-space transforms.
    pub camera_view: glam::Mat4,
    /// Camera projection matrix for depth conversions.
    pub camera_projection: glam::Mat4,
    /// Unjittered camera projection matrix (for motion vectors, etc.).
    pub camera_projection_unjittered: glam::Mat4,
    /// The blur of the lens of the camera, if it has one.
    pub lens: Option<crate::LensBlur>,
    /// The film grain and the vignette of this frame, if the scene has them.
    pub film: Option<crate::FilmFrame>,
    /// Camera near plane distance.
    pub camera_near: f32,
    /// Camera far plane distance.
    pub camera_far: f32,
    /// Direction of the first shadow-casting directional light (if any).
    pub shadow_light_direction: Option<glam::Vec3>,
    /// View-projection matrix of every point and spot light shadow map layer.
    pub local_shadow_matrices: Vec<glam::Mat4>,
    /// World identity for retained local maps. Zero disables reuse.
    pub shadow_world: u64,
    /// Lamp and face owning each physical layer.
    pub shadow_owners: Vec<Option<(vibe_core::ecs::Entity, bool, usize)>>,
    /// Set by the executor only when this recording was submitted.
    pub shadow_submission: Option<Arc<crate::graph::GraphSubmission>>,
    /// The token of this recording, for a pass that keeps what it recorded (REQ-RND-107).
    /// It has to be the token that the graph settles (`GraphImports::submitted`): one that
    /// the graph is not given stays pending, and what waits for it is recorded again in
    /// every frame. Without a token (`None`) a pass takes what it records as done at once.
    pub submission: Option<Arc<crate::graph::GraphSubmission>>,
    /// Per-layer caster exclusions; empty when all objects cast as usual.
    pub local_shadow_exclusions:
        Vec<Option<Arc<std::collections::HashSet<vibe_core::ecs::Entity>>>>,
    /// The casters that lamps shine through, for the rays of the probes: `LampUniform::cone`
    /// has the number of the lamp's set plus one, or 0 for none.
    pub lamp_exclusions: Vec<Arc<std::collections::HashSet<vibe_core::ecs::Entity>>>,
    /// Camera position in world space.
    pub camera_position: glam::Vec3,
    /// IBL (Image-Based Lighting) bind group for PBR rendering.
    /// Contains BRDF LUT, irradiance map, and prefilter map.
    pub ibl_bind_group: Option<Arc<BindGroup>>,
    /// Cube map of the sky. This and the two fields below are `None` in a frame in which
    /// nothing shows the sky or is lit by it.
    pub sky_view: Option<Arc<TextureView>>,
    /// The table of the sky seen from the ground, which the background shows for the sky
    /// without a picture (ADR-0074). `None` when `sky_view` is.
    pub sky_table: Option<Arc<TextureView>>,
    /// The light of the sky on matt surfaces, which lights the fog (ADR-0129). Or `None`.
    pub sky_matt: Option<Arc<TextureView>>,
    /// Prefilter cubemap view for SSR resolve.
    pub ibl_prefilter_view: Option<Arc<TextureView>>,
    /// Prefilter sampler for SSR resolve.
    pub ibl_prefilter_sampler: Option<Arc<Sampler>>,
    /// The tables of the air and its sun, for the pass of the air between the camera and the
    /// surfaces. `None` in a frame in which nothing shows the sky or is lit by it.
    pub air: Option<AirSource>,
    /// The configuration, and what follows from it for this frame.
    pub settings: FrameSettings,
    /// Previous frame's view-projection matrix (unjittered) for motion vectors.
    pub prev_view_proj: glam::Mat4,
    /// Previous frame's view matrix for temporal effects.
    pub prev_view: glam::Mat4,
    /// TAA jitter offset in normalized device coordinates [-1, 1].
    pub jitter_offset: [f32; 2],
    /// Frame counter for TAA jitter pattern (Halton sequence index).
    pub taa_frame_index: u32,
}

impl Default for PassResources {
    fn default() -> Self {
        Self {
            outputs: RefCell::default(),
            targets: TargetViews::default(),
            view: None,
            scene: None,
            target_size: (1, 1),
            frame_index: 0,
            delta_time: 0.0,
            hold_exposure: false,
            surface_format: TextureFormat::Bgra8UnormSrgb,
            objects: None,
            water: None,
            ray_snapshot: None,
            ray_lamp: None,
            sprites: None,
            world_text: None,
            camera_lists: Arc::default(),
            lights: Arc::default(),
            sky_version: 0,
            light_version: 0,
            lamp_maps_version: 0,
            reflection_probes: ProbeScene::default(),
            probe_volumes: Arc::new([]),
            camera_view: glam::Mat4::IDENTITY,
            camera_projection: glam::Mat4::IDENTITY,
            camera_projection_unjittered: glam::Mat4::IDENTITY,
            lens: None,
            film: None,
            camera_near: 0.1,
            camera_far: 1000.0,
            shadow_light_direction: None,
            local_shadow_matrices: Vec::new(),
            local_shadow_exclusions: Vec::new(),
            lamp_exclusions: Vec::new(),
            shadow_owners: Vec::new(),
            shadow_world: 0,
            shadow_submission: None,
            submission: None,
            camera_position: glam::Vec3::ZERO,
            ibl_bind_group: None,
            sky_view: None,
            sky_matt: None,
            sky_table: None,
            ibl_prefilter_view: None,
            ibl_prefilter_sampler: None,
            air: None,
            settings: FrameSettings::default(),
            prev_view_proj: glam::Mat4::IDENTITY,
            prev_view: glam::Mat4::IDENTITY,
            jitter_offset: [0.0, 0.0],
            taa_frame_index: 0,
        }
    }
}

/// The light of a scene on the GPU.
pub struct LightBuffers {
    /// `LightingUniform`
    pub lighting: Arc<Buffer>,
    /// Array of `LampUniform`
    pub lamps: Arc<Buffer>,
    /// See `LightClusters::lists`
    pub lists: Arc<Buffer>,
}

impl PassResources {
    /// Creates new pass resources with the given dimensions.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            target_size: (width, height),
            ..Default::default()
        }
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

    /// Sets camera matrices and clip planes for this frame.
    pub fn set_camera_matrices(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        near: f32,
        far: f32,
    ) {
        self.camera_view = view;
        self.camera_projection = projection;
        self.camera_near = near;
        self.camera_far = far;
    }

    /// Sets the unjittered camera projection matrix for this frame.
    pub fn set_camera_projection_unjittered(&mut self, projection: glam::Mat4) {
        self.camera_projection_unjittered = projection;
    }

    /// Sets the primary shadow-casting light direction for this frame.
    pub fn set_shadow_light_direction(&mut self, direction: Option<glam::Vec3>) {
        self.shadow_light_direction = direction;
    }

    /// Sets the camera position in world space.
    pub fn set_camera_position(&mut self, position: glam::Vec3) {
        self.camera_position = position;
    }

    /// Returns the camera position in world space.
    pub fn camera_position(&self) -> glam::Vec3 {
        self.camera_position
    }

    /// Sets the IBL bind group for PBR rendering.
    ///
    /// The IBL bind group contains the BRDF LUT, irradiance map, and
    /// prefilter map needed for image-based lighting.
    pub fn set_ibl_bind_group(&mut self, bind_group: Arc<BindGroup>) {
        self.ibl_bind_group = Some(bind_group);
    }

    /// Returns the IBL bind group for PBR rendering.
    #[must_use]
    pub fn ibl_bind_group(&self) -> Option<&Arc<BindGroup>> {
        self.ibl_bind_group.as_ref()
    }

    /// Sets the previous frame's camera matrices for temporal effects.
    ///
    /// # Arguments
    ///
    /// * `prev_view` - Previous frame's view matrix
    /// * `prev_view_proj` - Previous frame's view-projection matrix (unjittered)
    pub fn set_prev_camera_matrices(&mut self, prev_view: glam::Mat4, prev_view_proj: glam::Mat4) {
        self.prev_view = prev_view;
        self.prev_view_proj = prev_view_proj;
    }

    /// Sets the TAA jitter parameters for this frame.
    ///
    /// # Arguments
    ///
    /// * `jitter_offset` - Jitter offset in NDC [-1, 1]
    /// * `frame_index` - Frame counter for Halton sequence
    pub fn set_taa_jitter(&mut self, jitter_offset: [f32; 2], frame_index: u32) {
        self.jitter_offset = jitter_offset;
        self.taa_frame_index = frame_index;
    }

    /// Returns the previous frame's view-projection matrix.
    #[must_use]
    pub fn prev_view_proj(&self) -> glam::Mat4 {
        self.prev_view_proj
    }

    /// Returns the buffers made from the camera of the view.
    pub fn view(&self) -> Result<&ViewBuffers, NodeError> {
        self.view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("view".into()))
    }

    /// Returns the buffers that are the same for every view.
    pub fn scene(&self) -> Result<&SceneBuffers, NodeError> {
        self.scene
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("scene".into()))
    }

    /// Returns the buffers with the light of the scene, as this view sees it.
    pub fn light_buffers(&self) -> Result<LightBuffers, NodeError> {
        let (view, scene) = (self.view()?, self.scene()?);
        Ok(LightBuffers {
            lighting: Arc::clone(&view.lighting),
            lamps: Arc::clone(&scene.lamps),
            lists: Arc::clone(&view.lamp_lists),
        })
    }

    /// Returns the table of objects for drawing from it.
    pub fn object_table(&self) -> Result<RwLockReadGuard<'_, ObjectTable>, NodeError> {
        let table = self
            .objects
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("objects".into()))?;
        Ok(table.read().expect("object table lock poisoned"))
    }

    /// Returns the TAA jitter offset in NDC.
    #[must_use]
    pub fn jitter_offset(&self) -> [f32; 2] {
        self.jitter_offset
    }
}

/// A node in the render graph representing a unit of GPU work.
///
/// Nodes are self-contained rendering operations that can be composed
/// to build a rendering pipeline. Each node declares its resource
/// dependencies and performs its GPU work when executed.
///
/// # Implementing a Node
///
/// ```ignore
/// struct MyPass {
///     pipeline: wgpu::RenderPipeline,
/// }
///
/// impl Node for MyPass {
///     fn name(&self) -> &str {
///         "my_pass"
///     }
///
///     fn run(
///         &self,
///         ctx: &mut NodeContext<'_>,
///         resources: &PassResources,
///     ) -> Result<(), NodeError> {
///         // Get resources
///         let hdr_view = resources.targets.hdr.as_deref()
///             .ok_or(NodeError::MissingResource("hdr_view".into()))?;
///
///         // Create render pass
///         let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
///             label: Some("My Pass"),
///             color_attachments: &[Some(wgpu::RenderPassColorAttachment {
///                 view: hdr_view,
///                 resolve_target: None,
///                 ops: wgpu::Operations {
///                     load: wgpu::LoadOp::Load,
///                     store: wgpu::StoreOp::Store,
///                 },
///             })],
///             depth_stencil_attachment: None,
///             ..Default::default()
///         });
///
///         // Draw
///         pass.set_pipeline(&self.pipeline);
///         pass.draw(0..3, 0..1);
///
///         Ok(())
///     }
/// }
/// ```
///
/// # Design Notes
///
/// The Node trait is intentionally minimal to allow maximum flexibility.
/// Passes are responsible for managing their own resources (pipelines,
/// bind groups, etc.) and only share data through the PassResources.
pub trait Node: Send + Sync + Any {
    /// Returns the name of this node.
    ///
    /// This name is used for debugging, profiling, and looking up nodes
    /// in the render pipeline. It should be unique within a pipeline.
    fn name(&self) -> &str;

    /// Executes the node's GPU work.
    ///
    /// This method is called once per frame in the order determined by
    /// the render pipeline. It should record GPU commands to the encoder.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Node context with access to device, queue, and encoder
    /// * `resources` - Shared resources available to all passes
    ///
    /// # Returns
    ///
    /// `Ok(())` on success, or a `NodeError` if execution fails.
    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError>;

    /// The pipelines that [`Self::run`] would make for a frame of `resources`, because the
    /// scene has something that this pass did not draw before. [`Self::run`] makes them
    /// itself when nobody did, by the same choice.
    fn unmade(&self, _resources: &PassResources) -> Option<Unmade> {
        None
    }
}

#[cfg(test)]
mod tests;
