//! Node trait and related types for the render pass system.
//!
//! The [`Node`] trait defines the interface that all render passes must implement.
//! It is inspired by the industry-standard render graph patterns used in engines
//! like Bevy, Unreal, Unity, and Frostbite.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{BindGroup, Buffer, CommandEncoder, Device, Queue, Sampler, TextureFormat, TextureView};

use crate::settings::RenderSettings;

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
    /// Current frame index (for double/triple buffering).
    pub frame_index: u64,
    /// Time since last frame in seconds.
    pub delta_time: f32,
    /// Surface texture format.
    pub surface_format: TextureFormat,
}

/// Shared resources available to all passes during a frame.
///
/// This struct contains resources that are shared between passes,
/// such as render targets, uniform buffers, and scene data.
///
/// # Interior Mutability
///
/// The `textures` and `buffers` fields use `RefCell` to allow passes to add output
/// resources during their `run()` method, even though `PassResources` is passed by
/// immutable reference. This is necessary because passes like `BloomPass` and
/// `ShadowPass` produce outputs that subsequent passes need to consume.
pub struct PassResources {
    /// Named texture views available to passes.
    /// Uses RefCell for interior mutability so passes can add outputs during run().
    pub textures: RefCell<HashMap<String, Arc<TextureView>>>,
    /// Named buffers available to passes.
    /// Uses RefCell for interior mutability so passes can add outputs during run().
    pub buffers: RefCell<HashMap<String, Arc<Buffer>>>,
    /// The swapchain/surface texture view for final output.
    pub surface_view: Option<Arc<TextureView>>,
    /// Main depth buffer view.
    pub depth_view: Option<Arc<TextureView>>,
    /// HDR render target view.
    pub hdr_view: Option<Arc<TextureView>>,
    /// Render target dimensions.
    pub target_size: (u32, u32),
    /// Current frame index.
    pub frame_index: u64,
    /// Delta time in seconds.
    pub delta_time: f32,
    /// Surface format.
    pub surface_format: TextureFormat,
    /// Draw calls for geometry rendering (populated by vibe-engine).
    /// Contains both opaque and transparent draw calls.
    pub draw_calls: Vec<DrawCall>,
    /// Light view-projection matrix for shadow mapping.
    /// Used by the shadow pass to render from the light's perspective.
    pub light_view_proj: glam::Mat4,
    /// Camera view matrix for effects that need camera-space transforms.
    pub camera_view: glam::Mat4,
    /// Camera projection matrix for depth conversions.
    pub camera_projection: glam::Mat4,
    /// Unjittered camera projection matrix (for motion vectors, etc.).
    pub camera_projection_unjittered: glam::Mat4,
    /// Camera near plane distance.
    pub camera_near: f32,
    /// Camera far plane distance.
    pub camera_far: f32,
    /// Direction of the first shadow-casting directional light (if any).
    pub shadow_light_direction: Option<glam::Vec3>,
    /// View-projection matrix of every point and spot light shadow map layer.
    pub local_shadow_matrices: Vec<glam::Mat4>,
    /// Camera position in world space for depth sorting.
    pub camera_position: glam::Vec3,
    /// IBL (Image-Based Lighting) bind group for PBR rendering.
    /// Contains BRDF LUT, irradiance map, and prefilter map.
    pub ibl_bind_group: Option<Arc<BindGroup>>,
    /// Prefilter cubemap view for SSR resolve.
    pub ibl_prefilter_view: Option<Arc<TextureView>>,
    /// Prefilter sampler for SSR resolve.
    pub ibl_prefilter_sampler: Option<Arc<Sampler>>,
    /// Current render settings snapshot for pass decisions.
    pub settings: RenderSettings,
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
            textures: RefCell::new(HashMap::new()),
            buffers: RefCell::new(HashMap::new()),
            surface_view: None,
            depth_view: None,
            hdr_view: None,
            target_size: (1, 1),
            frame_index: 0,
            delta_time: 0.0,
            surface_format: TextureFormat::Bgra8UnormSrgb,
            draw_calls: Vec::new(),
            light_view_proj: glam::Mat4::IDENTITY,
            camera_view: glam::Mat4::IDENTITY,
            camera_projection: glam::Mat4::IDENTITY,
            camera_projection_unjittered: glam::Mat4::IDENTITY,
            camera_near: 0.1,
            camera_far: 1000.0,
            shadow_light_direction: None,
            local_shadow_matrices: Vec::new(),
            camera_position: glam::Vec3::ZERO,
            ibl_bind_group: None,
            ibl_prefilter_view: None,
            ibl_prefilter_sampler: None,
            settings: RenderSettings::default(),
            prev_view_proj: glam::Mat4::IDENTITY,
            prev_view: glam::Mat4::IDENTITY,
            jitter_offset: [0.0, 0.0],
            taa_frame_index: 0,
        }
    }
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

    /// Sets the surface view.
    pub fn set_surface_view(&mut self, view: Arc<TextureView>) {
        self.surface_view = Some(view);
    }

    /// Sets the depth view.
    pub fn set_depth_view(&mut self, view: Arc<TextureView>) {
        self.depth_view = Some(view);
    }

    /// Sets the HDR view.
    pub fn set_hdr_view(&mut self, view: Arc<TextureView>) {
        self.hdr_view = Some(view);
    }

    /// Adds a named texture (mutable version).
    pub fn add_texture(&mut self, name: impl Into<String>, view: Arc<TextureView>) {
        self.textures.borrow_mut().insert(name.into(), view);
    }

    /// Adds a named texture during pass execution (uses interior mutability).
    ///
    /// This method allows passes to add output textures during their `run()` method,
    /// which takes `&PassResources`. This is needed for passes like `BloomPass` that
    /// produce textures for subsequent passes.
    pub fn add_texture_output(&self, name: impl Into<String>, view: Arc<TextureView>) {
        self.textures.borrow_mut().insert(name.into(), view);
    }

    /// Gets a named texture.
    #[must_use]
    pub fn get_texture(&self, name: &str) -> Option<Arc<TextureView>> {
        self.textures.borrow().get(name).cloned()
    }

    /// Adds a named buffer.
    pub fn add_buffer(&mut self, name: impl Into<String>, buffer: Arc<Buffer>) {
        self.buffers.borrow_mut().insert(name.into(), buffer);
    }

    /// Gets a named buffer.
    #[must_use]
    pub fn get_buffer(&self, name: &str) -> Option<Arc<Buffer>> {
        self.buffers.borrow().get(name).cloned()
    }

    /// Adds a named buffer during pass execution (uses interior mutability).
    pub fn add_buffer_output(&self, name: impl Into<String>, buffer: Arc<Buffer>) {
        self.buffers.borrow_mut().insert(name.into(), buffer);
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

    /// Sets the draw calls for opaque geometry rendering.
    pub fn set_draw_calls(&mut self, calls: Vec<DrawCall>) {
        self.draw_calls = calls;
    }

    /// Returns the draw calls for rendering.
    pub fn draw_calls(&self) -> &[DrawCall] {
        &self.draw_calls
    }

    /// Sets the light view-projection matrix for shadow rendering.
    pub fn set_light_view_proj(&mut self, light_view_proj: glam::Mat4) {
        self.light_view_proj = light_view_proj;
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

    /// Returns the light view-projection matrix.
    pub fn light_view_proj(&self) -> glam::Mat4 {
        self.light_view_proj
    }

    /// Sets the camera position in world space.
    ///
    /// Used by the transparent pass for back-to-front depth sorting.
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

    /// Returns the TAA jitter offset in NDC.
    #[must_use]
    pub fn jitter_offset(&self) -> [f32; 2] {
        self.jitter_offset
    }
}

/// A single draw call for rendering geometry.
///
/// This struct contains all the data needed to render one piece of geometry,
/// including mesh buffers, per-entity uniform data, and optional material textures.
#[derive(Clone)]
pub struct DrawCall {
    /// Vertex buffer for the mesh.
    pub vertex_buffer: Arc<Buffer>,
    /// Index buffer for the mesh.
    pub index_buffer: Arc<Buffer>,
    /// Number of indices to draw.
    pub index_count: u32,
    /// Per-entity model uniform buffer (contains transform and material data).
    pub model_buffer: Arc<Buffer>,
    /// Optional material bind group (group 4) for custom textures.
    /// If None, the pass should use a default material bind group.
    pub material_bind_group: Option<Arc<BindGroup>>,
    /// World-space position of the object center.
    /// Used for depth sorting in the transparent pass.
    pub world_position: glam::Vec3,
    /// Whether this draw call is transparent (requires sorting).
    pub is_transparent: bool,
    /// Whether the material has holes cut by an alpha cutoff.
    pub is_masked: bool,
}

impl DrawCall {
    /// Whether the depth-only prepass draws this object. Transparent objects do
    /// not hide what is behind them, and that pass cannot cut holes.
    #[must_use]
    pub fn writes_prepass_depth(&self) -> bool {
        !self.is_transparent && !self.is_masked
    }

    /// Creates a new opaque draw call without a custom material bind group.
    pub fn new(
        vertex_buffer: Arc<Buffer>,
        index_buffer: Arc<Buffer>,
        index_count: u32,
        model_buffer: Arc<Buffer>,
    ) -> Self {
        Self {
            vertex_buffer,
            index_buffer,
            index_count,
            model_buffer,
            material_bind_group: None,
            world_position: glam::Vec3::ZERO,
            is_transparent: false,
            is_masked: false,
        }
    }

    /// Creates a new opaque draw call with a custom material bind group.
    pub fn with_material(
        vertex_buffer: Arc<Buffer>,
        index_buffer: Arc<Buffer>,
        index_count: u32,
        model_buffer: Arc<Buffer>,
        material_bind_group: Arc<BindGroup>,
    ) -> Self {
        Self {
            vertex_buffer,
            index_buffer,
            index_count,
            model_buffer,
            material_bind_group: Some(material_bind_group),
            world_position: glam::Vec3::ZERO,
            is_transparent: false,
            is_masked: false,
        }
    }

    /// Creates a new draw call with world position for depth sorting.
    ///
    /// # Arguments
    ///
    /// * `vertex_buffer` - Vertex buffer for the mesh
    /// * `index_buffer` - Index buffer for the mesh
    /// * `index_count` - Number of indices to draw
    /// * `model_buffer` - Per-entity model uniform buffer
    /// * `world_position` - World-space position of the object center
    /// * `is_transparent` - Whether this draw call requires alpha blending
    #[must_use]
    pub fn with_position(
        vertex_buffer: Arc<Buffer>,
        index_buffer: Arc<Buffer>,
        index_count: u32,
        model_buffer: Arc<Buffer>,
        world_position: glam::Vec3,
        is_transparent: bool,
    ) -> Self {
        Self {
            vertex_buffer,
            index_buffer,
            index_count,
            model_buffer,
            material_bind_group: None,
            world_position,
            is_transparent,
            is_masked: false,
        }
    }

    /// Creates a new draw call with material bind group and world position.
    ///
    /// # Arguments
    ///
    /// * `vertex_buffer` - Vertex buffer for the mesh
    /// * `index_buffer` - Index buffer for the mesh
    /// * `index_count` - Number of indices to draw
    /// * `model_buffer` - Per-entity model uniform buffer
    /// * `material_bind_group` - Custom material textures bind group
    /// * `world_position` - World-space position of the object center
    /// * `is_transparent` - Whether this draw call requires alpha blending
    #[must_use]
    pub fn with_material_and_position(
        vertex_buffer: Arc<Buffer>,
        index_buffer: Arc<Buffer>,
        index_count: u32,
        model_buffer: Arc<Buffer>,
        material_bind_group: Arc<BindGroup>,
        world_position: glam::Vec3,
        is_transparent: bool,
    ) -> Self {
        Self {
            vertex_buffer,
            index_buffer,
            index_count,
            model_buffer,
            material_bind_group: Some(material_bind_group),
            world_position,
            is_transparent,
            is_masked: false,
        }
    }
}

/// Well-known resource names used across passes.
///
/// Using these constants ensures consistency when sharing resources.
pub mod resources {
    // ===== Scene Data Buffers =====

    /// Camera uniform buffer (view, projection, view_proj, position).
    pub const CAMERA: &str = "camera";
    /// Lighting uniform buffer (ambient, directional, point, spot lights).
    pub const LIGHTING: &str = "lighting";
    /// Entity instance buffer (transforms and material data).
    pub const ENTITIES: &str = "entities";
    /// Shadow data uniform buffer (light view-proj, bias, resolution).
    pub const SHADOW_DATA: &str = "shadow_data";
    /// Contact shadow uniform buffer.
    pub const CONTACT_SHADOW: &str = "contact_shadow";
    /// Skybox uniform buffer (inv_view_proj, camera position, params).
    pub const SKYBOX: &str = "skybox";
    /// Fog settings uniform buffer.
    pub const FOG: &str = "fog";

    // ===== Shadow Resources =====

    /// Shadow atlas texture.
    pub const SHADOW_ATLAS: &str = "shadow_atlas";
    /// Shadow uniform buffer.
    pub const SHADOW_UNIFORM: &str = "shadow_uniform";
    /// CSM uniform buffer.
    pub const CSM_UNIFORM: &str = "csm_uniform";
    /// Depth texture array with the shadow maps of point and spot lights.
    pub const LOCAL_SHADOW_MAPS: &str = "local_shadow_maps";
    /// Uniform buffer for sampling [`LOCAL_SHADOW_MAPS`].
    pub const LOCAL_SHADOWS: &str = "local_shadows";

    // ===== Depth Resources =====

    /// Main depth buffer.
    pub const DEPTH: &str = "depth";
    /// Hierarchical-Z pyramid.
    pub const HIZ_PYRAMID: &str = "hiz_pyramid";

    // ===== GBuffer Resources =====

    /// View-space normals texture (Rgba16Float).
    pub const NORMALS: &str = "normals";
    /// Material roughness texture (R8Unorm).
    pub const ROUGHNESS: &str = "roughness";

    // ===== Color Targets =====

    /// HDR color target.
    pub const HDR_COLOR: &str = "hdr_color";
    /// LDR output (post-tonemap).
    pub const LDR_OUTPUT: &str = "ldr_output";

    // ===== Post-Processing =====

    /// Bloom texture.
    pub const BLOOM_TEXTURE: &str = "bloom_texture";
    /// Ambient occlusion texture.
    pub const AO_TEXTURE: &str = "ao_texture";
    /// Screen-space reflections texture.
    pub const SSR_TEXTURE: &str = "ssr_texture";

    // ===== Anti-Aliasing =====

    /// TAA history buffer.
    pub const TAA_HISTORY: &str = "taa_history";
    /// Motion vectors.
    pub const MOTION_VECTORS: &str = "motion_vectors";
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
///         let hdr_view = resources.hdr_view.as_ref()
///             .ok_or(NodeError::MissingResource("hdr_view".into()))?;
///
///         // Create render pass
///         let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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

    /// Called when render settings change.
    ///
    /// Nodes should update their internal state (e.g., quality settings,
    /// enabled features) in response to settings changes.
    ///
    /// # Arguments
    ///
    /// * `settings` - The new render settings
    #[allow(unused_variables)]
    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        // Default: no-op
    }

    /// Called when the render target size changes.
    ///
    /// Nodes should recreate any size-dependent resources (render targets,
    /// etc.) in response to resize events.
    ///
    /// # Arguments
    ///
    /// * `width` - New width in pixels
    /// * `height` - New height in pixels
    /// * `device` - The wgpu device for creating resources
    #[allow(unused_variables)]
    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        // Default: no-op
    }

    /// Returns the input resources this node reads from.
    ///
    /// This is used for dependency resolution and execution ordering.
    /// Override this to declare your node's inputs.
    fn inputs(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// Returns the output resources this node writes to.
    ///
    /// This is used for dependency resolution and execution ordering.
    /// Override this to declare your node's outputs.
    fn outputs(&self) -> Vec<&'static str> {
        Vec::new()
    }

    /// Returns whether this node is currently enabled.
    ///
    /// Disabled nodes are skipped during execution. This allows
    /// passes to be conditionally enabled based on settings.
    fn is_enabled(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestNode {
        name: &'static str,
        enabled: bool,
    }

    impl Node for TestNode {
        fn name(&self) -> &str {
            self.name
        }

        fn run(
            &self,
            _ctx: &mut NodeContext<'_>,
            _resources: &PassResources,
        ) -> Result<(), NodeError> {
            Ok(())
        }

        fn is_enabled(&self) -> bool {
            self.enabled
        }

        fn inputs(&self) -> Vec<&'static str> {
            vec![resources::DEPTH]
        }

        fn outputs(&self) -> Vec<&'static str> {
            vec![resources::HDR_COLOR]
        }
    }

    #[test]
    fn test_node_id() {
        let id = NodeId(42);
        assert_eq!(id.value(), 42);

        let id_from: NodeId = 10.into();
        assert_eq!(id_from.value(), 10);
    }

    #[test]
    fn test_node_error_display() {
        let err = NodeError::MissingResource("depth".into());
        assert!(err.to_string().contains("depth"));

        let err = NodeError::GpuError("out of memory".into());
        assert!(err.to_string().contains("GPU"));
    }

    #[test]
    fn test_pass_resources() {
        let mut resources = PassResources::new(1920, 1080);
        assert_eq!(resources.width(), 1920);
        assert_eq!(resources.height(), 1080);

        resources.target_size = (1280, 720);
        assert_eq!(resources.width(), 1280);
        assert_eq!(resources.height(), 720);
    }

    #[test]
    fn test_node_trait() {
        let node = TestNode {
            name: "test",
            enabled: true,
        };

        assert_eq!(node.name(), "test");
        assert!(node.is_enabled());
        assert_eq!(node.inputs(), vec![resources::DEPTH]);
        assert_eq!(node.outputs(), vec![resources::HDR_COLOR]);
    }

    #[test]
    fn test_node_disabled() {
        let node = TestNode {
            name: "disabled",
            enabled: false,
        };

        assert!(!node.is_enabled());
    }
}
