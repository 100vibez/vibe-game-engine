//! High-level render pass implementations for the Vibe renderer.
//!
//! This module provides reusable, self-contained render pass implementations
//! that can be composed to build rendering pipelines. Each pass implements
//! the [`Node`] trait, allowing them to be added to a render graph.
//!
//! # Architecture
//!
//! The pass system is built on top of the low-level [`graph`](crate::graph) module:
//!
//! - **Node trait**: Defines the interface for render passes
//! - **Pass implementations**: Self-contained passes (Shadow, Opaque, etc.)
//! - **PassManager**: Orchestrates pass execution within a frame
//!
//! # Available Passes
//!
//! | Pass | Description |
//! |------|-------------|
//! | [`ShadowPass`] | Shadow map rendering (single + CSM) |
//! | [`SkyboxPass`] | Procedural/cubemap skybox |
//! | [`OpaquePass`] | PBR forward rendering for opaque geometry |
//! | [`TransparentPass`] | Sorted transparent geometry |
//! | [`BloomPass`] | Bloom extraction and blur |
//! | [`TonemapPass`] | HDR to SDR conversion |
//! | [`AAPass`] | Anti-aliasing (TAA/FXAA) |
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::pass::{Node, PassManager, OpaquePass, ShadowPass};
//!
//! // Create passes
//! let shadow_pass = ShadowPass::new(&device, &settings.shadows);
//! let opaque_pass = OpaquePass::new(&device, &settings);
//!
//! // Build the pipeline
//! let mut manager = PassManager::new();
//! manager.add_pass(shadow_pass);
//! manager.add_pass(opaque_pass);
//!
//! // Execute each frame
//! manager.execute(&mut encoder, &render_world);
//! ```
//!
//! # Design Goals
//!
//! - **Modularity**: Each pass is self-contained with its own resources
//! - **Configurability**: Passes can be added, removed, or reordered
//! - **Reusability**: Standard passes work out of the box
//! - **Extensibility**: Users can implement custom passes via the Node trait

mod node;

// Pass implementations
mod aa_pass;
mod bloom_pass;
mod depth_prepass;
mod opaque_pass;
mod shadow_pass;
mod skybox_pass;
mod ssao_pass;
mod ssr_pass;
mod tonemap_pass;
mod transparent_pass;

// Re-export the Node trait and related types
pub use node::{resources, DrawCall, Node, NodeContext, NodeError, NodeId, PassResources};

// Re-export pass implementations
pub use aa_pass::{AAMode, AAPass};
pub use bloom_pass::BloomPass;
pub use depth_prepass::{DepthPrepass, DEPTH_PREPASS_FORMAT};
pub use opaque_pass::{OpaquePass, HDR_FORMAT};
pub use shadow_pass::ShadowPass;
pub use skybox_pass::SkyboxPass;
pub use ssao_pass::SsaoPass;
pub use ssr_pass::SsrPass;
pub use tonemap_pass::TonemapPass;
pub use transparent_pass::TransparentPass;

use std::collections::HashMap;

use wgpu::{CommandEncoder, Device, Queue};

use crate::ibl::IblManager;
use crate::settings::RenderSettings;

/// Manages a collection of render passes and their execution order.
///
/// The `PassManager` holds all passes in the rendering pipeline and
/// orchestrates their execution each frame. It handles:
///
/// - Pass registration and removal
/// - Dependency-based execution order
/// - Resource sharing between passes
/// - Settings propagation
///
/// # Example
///
/// ```ignore
/// let mut manager = PassManager::new();
///
/// // Add passes
/// let shadow_id = manager.add_pass(ShadowPass::new(&device, &settings));
/// let opaque_id = manager.add_pass(OpaquePass::new(&device, &settings));
///
/// // Execute
/// manager.execute(&device, &queue, &mut encoder, &render_world, &surface_view);
/// ```
pub struct PassManager {
    /// All registered passes, keyed by their ID.
    passes: HashMap<NodeId, Box<dyn Node>>,
    /// Execution order (topologically sorted).
    execution_order: Vec<NodeId>,
    /// Next node ID to assign.
    next_id: u32,
    /// Whether the execution order needs recompilation.
    dirty: bool,
}

impl Default for PassManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PassManager {
    /// Creates a new empty pass manager.
    #[must_use]
    pub fn new() -> Self {
        Self {
            passes: HashMap::new(),
            execution_order: Vec::new(),
            next_id: 0,
            dirty: true,
        }
    }

    /// Adds a pass to the manager.
    ///
    /// # Arguments
    ///
    /// * `pass` - The pass to add
    ///
    /// # Returns
    ///
    /// The ID assigned to the pass.
    pub fn add_pass<P: Node + 'static>(&mut self, pass: P) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        self.passes.insert(id, Box::new(pass));
        self.dirty = true;
        id
    }

    /// Removes a pass from the manager.
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the pass to remove
    ///
    /// # Returns
    ///
    /// The removed pass, if it existed.
    pub fn remove_pass(&mut self, id: NodeId) -> Option<Box<dyn Node>> {
        let pass = self.passes.remove(&id);
        if pass.is_some() {
            self.dirty = true;
        }
        pass
    }

    /// Gets a reference to a pass by ID.
    #[must_use]
    pub fn get_pass(&self, id: NodeId) -> Option<&dyn Node> {
        self.passes.get(&id).map(|p| p.as_ref())
    }

    /// Gets a mutable reference to a pass by ID.
    #[must_use]
    pub fn get_pass_mut(&mut self, id: NodeId) -> Option<&mut dyn Node> {
        self.passes.get_mut(&id).map(|p| p.as_mut())
    }

    /// Gets a pass by name.
    #[must_use]
    pub fn find_pass(&self, name: &str) -> Option<NodeId> {
        self.passes
            .iter()
            .find(|(_, p)| p.name() == name)
            .map(|(id, _)| *id)
    }

    /// Gets a typed reference to a pass.
    ///
    /// # Type Parameters
    ///
    /// * `P` - The expected pass type
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the pass
    ///
    /// # Returns
    ///
    /// A reference to the pass if it exists and is the correct type.
    #[must_use]
    pub fn get_pass_typed<P: Node + 'static>(&self, id: NodeId) -> Option<&P> {
        self.passes
            .get(&id)
            .and_then(|p| (p.as_ref() as &dyn std::any::Any).downcast_ref::<P>())
    }

    /// Gets a mutable typed reference to a pass.
    #[must_use]
    pub fn get_pass_typed_mut<P: Node + 'static>(&mut self, id: NodeId) -> Option<&mut P> {
        self.passes
            .get_mut(&id)
            .and_then(|p| (p.as_mut() as &mut dyn std::any::Any).downcast_mut::<P>())
    }

    /// Returns the number of passes.
    #[must_use]
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Returns the execution order.
    #[must_use]
    pub fn execution_order(&self) -> &[NodeId] {
        &self.execution_order
    }

    /// Notifies all passes that settings have changed.
    pub fn on_settings_changed(&mut self, settings: &RenderSettings) {
        for pass in self.passes.values_mut() {
            pass.on_settings_changed(settings);
        }
    }

    /// Notifies all passes of a resize.
    pub fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        for pass in self.passes.values_mut() {
            pass.on_resize(width, height, device);
        }
    }

    /// Compiles the execution order based on pass dependencies.
    ///
    /// This performs a topological sort of passes based on their
    /// declared inputs and outputs.
    pub fn compile(&mut self) -> Result<(), NodeError> {
        if !self.dirty {
            return Ok(());
        }

        // For now, use insertion order as execution order
        // TODO: Implement proper dependency resolution using pass.describe()
        self.execution_order = self.passes.keys().copied().collect();

        // Sort by pass priority (shadow first, post-process last)
        self.execution_order.sort_by_key(|id| {
            let pass = self.passes.get(id).expect("pass exists");
            pass_priority(pass.name())
        });

        self.dirty = false;
        Ok(())
    }

    /// Executes all passes in order.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `encoder` - Command encoder for recording
    /// * `resources` - Shared resources for passes
    ///
    /// # Returns
    ///
    /// Ok(()) on success, or the first error encountered.
    pub fn execute(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        resources: &mut PassResources,
    ) -> Result<(), NodeError> {
        // Ensure execution order is up to date
        self.compile()?;

        // Create context
        let mut ctx = NodeContext {
            device,
            queue,
            encoder,
            frame_index: resources.frame_index,
            delta_time: resources.delta_time,
            surface_format: resources.surface_format,
        };

        // Execute each pass
        for &id in &self.execution_order {
            if let Some(pass) = self.passes.get(&id) {
                log::debug!("Executing pass: {}", pass.name());
                pass.run(&mut ctx, resources)?;
            }
        }

        Ok(())
    }
}

/// Returns a priority value for pass ordering.
///
/// Lower values execute first.
fn pass_priority(name: &str) -> u32 {
    match name {
        // Early passes
        "shadow" | "shadows" | "csm" => 0,
        "depth_prepass" | "depth" => 1,

        // Main geometry
        "skybox" => 10,
        "opaque" => 20,
        "transparent" => 30,

        // Post-processing (order matters)
        "ssao" => 40,
        "ssr" => 41,
        "bloom" => 50,
        "taa" => 60,
        "tonemap" | "tonemapping" => 70,
        "fxaa" => 80,

        // Debug/overlay (last)
        "debug" | "overlay" => 100,

        // Unknown passes go in the middle
        _ => 25,
    }
}

impl std::fmt::Debug for PassManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PassManager")
            .field("pass_count", &self.passes.len())
            .field("execution_order", &self.execution_order)
            .field("dirty", &self.dirty)
            .finish()
    }
}

/// Creates a default forward rendering pipeline.
///
/// This creates a standard HDR forward rendering pipeline with the following passes
/// (in execution order):
///
/// 1. **Shadows** - Shadow map rendering (if enabled)
/// 2. **DepthPrepass** - Early-Z culling and HiZ pyramid generation
/// 3. **Skybox** - Procedural/cubemap environment background
/// 4. **Opaque** - PBR forward rendering for opaque geometry
/// 5. **Transparent** - Sorted transparent geometry rendering
/// 6. **SSAO** - Screen-space ambient occlusion (if enabled)
/// 7. **SSR** - Screen-space reflections (if enabled)
/// 8. **Bloom** - HDR bloom extraction and blur (if enabled)
/// 9. **TAA/FXAA** - Temporal/spatial anti-aliasing
/// 10. **Tonemap** - HDR to SDR conversion
///
/// # Returns
///
/// A tuple containing:
/// - `PassManager` - The configured render pass manager
/// - `IblManager` - The IBL manager with generated environment maps
///
/// The caller should store the `IblManager` and set its bind group on `PassResources`:
///
/// ```ignore
/// let (mut manager, ibl_manager) = create_default_pipeline(...);
/// resources.set_ibl_bind_group(Arc::new(ibl_manager.bind_group().clone()));
/// ```
///
/// # Arguments
///
/// * `device` - The wgpu device
/// * `queue` - The wgpu queue (needed for SSAO initialization)
/// * `settings` - Render settings for configuration
/// * `surface_format` - The surface texture format
/// * `width` - Render target width
/// * `height` - Render target height
///
/// # Example
///
/// ```ignore
/// let (mut manager, ibl_manager) = create_default_pipeline(
///     &device,
///     &queue,
///     &settings,
///     surface_format,
///     1920,
///     1080,
/// );
///
/// // Store IBL bind group in resources
/// resources.set_ibl_bind_group(Arc::new(ibl_manager.bind_group().clone()));
///
/// // Optionally add custom passes
/// manager.add_pass(MyCustomPass::new());
///
/// // Execute each frame
/// manager.execute(&device, &queue, &mut encoder, &mut resources)?;
/// ```
pub fn create_default_pipeline(
    device: &Device,
    queue: &Queue,
    settings: &RenderSettings,
    surface_format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (PassManager, IblManager) {
    let mut manager = PassManager::new();

    // Generate IBL textures from procedural sky
    // This creates BRDF LUT, irradiance map, and prefilter map
    log::info!("Creating IBL manager with procedural sky...");
    let ibl_manager = IblManager::new(device, queue);

    // Use HDR format for intermediate rendering
    let hdr_format = opaque_pass::HDR_FORMAT;

    // === EARLY PASSES ===

    // Shadow pass (if enabled)
    if settings.shadows.enabled {
        let shadow_pass = ShadowPass::new(device, &settings.shadows);
        manager.add_pass(shadow_pass);
    }

    // Depth prepass with HiZ pyramid for screen-space effects
    let depth_prepass = DepthPrepass::new(
        device, width, height, true, // Enable HiZ for SSR/SSAO
    );
    manager.add_pass(depth_prepass);

    // === MAIN GEOMETRY PASSES ===

    // Skybox pass
    let skybox_pass = SkyboxPass::new(device, queue, hdr_format);
    manager.add_pass(skybox_pass);

    // Opaque geometry pass
    let opaque_pass = OpaquePass::new(device, queue, hdr_format);
    manager.add_pass(opaque_pass);

    // Transparent geometry pass
    let transparent_pass = TransparentPass::new(device, queue, hdr_format);
    manager.add_pass(transparent_pass);

    // === SCREEN-SPACE EFFECTS ===

    // SSAO pass (if enabled)
    if settings.post_processing.ambient_occlusion.enabled {
        let ssao_settings = crate::ssao::SsaoSettings {
            enabled: true,
            radius: settings.post_processing.ambient_occlusion.radius,
            intensity: settings.post_processing.ambient_occlusion.intensity,
            sample_count: u32::from(settings.post_processing.ambient_occlusion.samples),
            ..Default::default()
        };
        let ssao_pass = SsaoPass::new(device, queue, width, height, &ssao_settings);
        manager.add_pass(ssao_pass);
    }

    // SSR pass (if enabled)
    if settings.effects.ssr.enabled {
        let ssr_pass = SsrPass::new(device, width, height, &settings.effects.ssr);
        manager.add_pass(ssr_pass);
    }

    // === POST-PROCESSING ===

    // Bloom pass (if enabled)
    if settings.post_processing.bloom.enabled {
        let bloom_pass = BloomPass::new(device, width, height, &settings.post_processing.bloom);
        manager.add_pass(bloom_pass);
    }

    // Anti-aliasing pass
    let aa_pass = AAPass::new(
        device,
        queue,
        width,
        height,
        surface_format,
        settings.anti_aliasing,
    );
    manager.add_pass(aa_pass);

    // Tonemap pass (final HDR to SDR conversion)
    let tonemap_pass = TonemapPass::with_size(device, queue, surface_format, width, height);
    manager.add_pass(tonemap_pass);

    // Compile execution order
    manager.compile().expect("default pipeline compiles");

    (manager, ibl_manager)
}

/// Creates a minimal forward rendering pipeline.
///
/// This creates a lightweight pipeline suitable for simple scenes or
/// performance-constrained environments. Includes only:
///
/// 1. **DepthPrepass** - Basic depth (no HiZ)
/// 2. **Skybox** - Environment background
/// 3. **Opaque** - PBR forward rendering
/// 4. **Tonemap** - HDR to SDR conversion
///
/// # Returns
///
/// A tuple containing:
/// - `PassManager` - The configured render pass manager
/// - `IblManager` - The IBL manager with generated environment maps
///
/// # Arguments
///
/// * `device` - The wgpu device
/// * `queue` - The wgpu queue
/// * `surface_format` - The surface texture format
/// * `width` - Render target width
/// * `height` - Render target height
#[allow(dead_code)]
pub fn create_minimal_pipeline(
    device: &Device,
    queue: &Queue,
    surface_format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (PassManager, IblManager) {
    let mut manager = PassManager::new();

    // Generate IBL textures from procedural sky
    log::info!("Creating IBL manager with procedural sky...");
    let ibl_manager = IblManager::new(device, queue);

    // Use HDR format for intermediate rendering
    let hdr_format = opaque_pass::HDR_FORMAT;

    // Depth prepass without HiZ (lightweight)
    let depth_prepass = DepthPrepass::new(device, width, height, false);
    manager.add_pass(depth_prepass);

    // Skybox pass
    let skybox_pass = SkyboxPass::new(device, queue, hdr_format);
    manager.add_pass(skybox_pass);

    // Opaque geometry pass
    let opaque_pass = OpaquePass::new(device, queue, hdr_format);
    manager.add_pass(opaque_pass);

    // Tonemap pass (final HDR to SDR conversion)
    let tonemap_pass = TonemapPass::with_size(device, queue, surface_format, width, height);
    manager.add_pass(tonemap_pass);

    // Compile execution order
    manager.compile().expect("minimal pipeline compiles");

    (manager, ibl_manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock pass for testing
    struct MockPass {
        name: &'static str,
    }

    impl Node for MockPass {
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
    }

    #[test]
    fn test_pass_manager_new() {
        let manager = PassManager::new();
        assert_eq!(manager.pass_count(), 0);
    }

    #[test]
    fn test_add_remove_pass() {
        let mut manager = PassManager::new();

        let id = manager.add_pass(MockPass { name: "test" });
        assert_eq!(manager.pass_count(), 1);
        assert!(manager.get_pass(id).is_some());

        let removed = manager.remove_pass(id);
        assert!(removed.is_some());
        assert_eq!(manager.pass_count(), 0);
    }

    #[test]
    fn test_find_pass() {
        let mut manager = PassManager::new();

        let id = manager.add_pass(MockPass { name: "shadow" });

        assert_eq!(manager.find_pass("shadow"), Some(id));
        assert_eq!(manager.find_pass("nonexistent"), None);
    }

    #[test]
    fn test_pass_priority() {
        assert!(pass_priority("shadow") < pass_priority("opaque"));
        assert!(pass_priority("opaque") < pass_priority("transparent"));
        assert!(pass_priority("transparent") < pass_priority("bloom"));
        assert!(pass_priority("bloom") < pass_priority("tonemap"));
        assert!(pass_priority("tonemap") < pass_priority("debug"));
    }

    #[test]
    fn test_compile_order() {
        let mut manager = PassManager::new();

        // Add passes out of order
        manager.add_pass(MockPass { name: "tonemap" });
        manager.add_pass(MockPass { name: "shadow" });
        manager.add_pass(MockPass { name: "opaque" });
        manager.add_pass(MockPass { name: "bloom" });

        manager.compile().expect("compile succeeds");

        // Verify order: shadow < opaque < bloom < tonemap
        let order = manager.execution_order();
        assert_eq!(order.len(), 4);

        let names: Vec<_> = order
            .iter()
            .map(|id| manager.get_pass(*id).expect("pass exists").name())
            .collect();

        assert_eq!(names[0], "shadow");
        assert_eq!(names[1], "opaque");
        assert_eq!(names[2], "bloom");
        assert_eq!(names[3], "tonemap");
    }
}
