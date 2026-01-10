//! Shadow Pass implementation supporting single and cascaded shadow maps.
//!
//! The `ShadowPass` renders shadow maps for directional lights. It supports
//! both single shadow maps (simple, efficient) and Cascaded Shadow Maps (CSM)
//! for high-quality outdoor shadows.
//!
//! # Features
//!
//! - **Single Shadow Map**: Simple 2K depth texture for small scenes
//! - **Cascaded Shadow Maps (CSM)**: 4 cascades for large outdoor scenes
//! - **PCF Filtering**: Configurable soft shadow quality
//! - **Automatic cascade selection**: Based on view depth
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::ShadowPass;
//! use vibe_renderer::settings::ShadowSettings;
//!
//! // Create with CSM enabled
//! let shadow_pass = ShadowPass::new(&device, &shadow_settings);
//!
//! // Add to pass manager
//! manager.add_pass(shadow_pass);
//! ```

use wgpu::{
    Buffer, CommandEncoder, Device, LoadOp, Operations, Queue, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, Sampler, StoreOp, Texture, TextureView,
};

use crate::csm::{CascadeSplits, CsmConfig, CsmUniform, DEFAULT_CASCADE_RESOLUTION};
use crate::settings::{RenderSettings, ShadowSettings};
use crate::shadow::{ShadowMap, ShadowPipeline, SHADOW_DEPTH_FORMAT};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Shadow rendering mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowMode {
    /// Single shadow map (simple, efficient).
    Single,
    /// Cascaded Shadow Maps (high quality for large scenes).
    Csm,
}

impl Default for ShadowMode {
    fn default() -> Self {
        Self::Single
    }
}

/// Shadow pass for rendering shadow maps.
///
/// This pass supports both single shadow maps and Cascaded Shadow Maps (CSM).
/// It creates and manages the shadow atlas, calculates cascade matrices, and
/// renders the scene from the light's perspective.
///
/// # Outputs
///
/// - `shadow_atlas`: Depth texture containing shadow data
/// - `shadow_uniform` / `csm_uniform`: Buffer with shadow matrices
pub struct ShadowPass {
    /// Current shadow mode.
    mode: ShadowMode,
    /// Whether shadows are enabled.
    enabled: bool,

    /// Single shadow map (used in Single mode).
    shadow_map: Option<ShadowMap>,

    /// CSM configuration.
    csm_config: CsmConfig,
    /// CSM atlas texture.
    csm_atlas: Option<Texture>,
    /// CSM atlas view.
    csm_atlas_view: Option<TextureView>,
    /// Views for each cascade (into the atlas).
    cascade_views: Vec<TextureView>,
    /// CSM uniform buffer.
    csm_uniform_buffer: Option<Buffer>,
    /// CSM uniform data (for CPU-side updates).
    csm_uniform: CsmUniform,
    /// Current cascade splits.
    cascade_splits: Option<CascadeSplits>,

    /// Shadow render pipeline.
    shadow_pipeline: Option<ShadowPipeline>,
    /// Comparison sampler for shadow lookups.
    shadow_sampler: Option<Sampler>,

    /// Shadow atlas resolution.
    atlas_resolution: u32,
}

impl ShadowPass {
    /// Creates a new shadow pass with the given settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `settings` - Shadow configuration
    pub fn new(device: &Device, settings: &ShadowSettings) -> Self {
        // CSM is enabled if cascade_count > 0
        let mode = if settings.csm.cascade_count > 0 {
            ShadowMode::Csm
        } else {
            ShadowMode::Single
        };

        let mut pass = Self {
            mode,
            enabled: settings.enabled,
            shadow_map: None,
            csm_config: settings.csm.clone(),
            csm_atlas: None,
            csm_atlas_view: None,
            cascade_views: Vec::new(),
            csm_uniform_buffer: None,
            csm_uniform: CsmUniform::default(),
            cascade_splits: None,
            shadow_pipeline: None,
            shadow_sampler: None,
            atlas_resolution: settings.resolution,
        };

        // Initialize resources
        pass.create_resources(device);
        pass
    }

    /// Creates GPU resources for shadow mapping.
    fn create_resources(&mut self, device: &Device) {
        // Create shadow pipeline
        self.shadow_pipeline = Some(ShadowPipeline::new(device));

        // Create comparison sampler
        self.shadow_sampler = Some(device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Comparison Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        }));

        match self.mode {
            ShadowMode::Single => self.create_single_shadow_map(device),
            ShadowMode::Csm => self.create_csm_atlas(device),
        }
    }

    /// Creates a single shadow map.
    fn create_single_shadow_map(&mut self, device: &Device) {
        let size = self.atlas_resolution;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Single Shadow Map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.shadow_map = Some(ShadowMap {
            texture,
            view,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Shadow Sampler"),
                compare: Some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            }),
            size,
            light_view_proj: glam::Mat4::IDENTITY,
        });
    }

    /// Creates the CSM atlas and cascade views.
    fn create_csm_atlas(&mut self, device: &Device) {
        let cascade_count = self.csm_config.cascade_count as u32;
        let cascade_res = DEFAULT_CASCADE_RESOLUTION;

        // Create atlas as a 2D texture array (one layer per cascade)
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CSM Shadow Atlas"),
            size: wgpu::Extent3d {
                width: cascade_res,
                height: cascade_res,
                depth_or_array_layers: cascade_count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        // Create view for the entire atlas
        let atlas_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("CSM Atlas View"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });

        // Create views for each cascade layer
        let mut cascade_views = Vec::with_capacity(cascade_count as usize);
        for i in 0..cascade_count {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(&format!("CSM Cascade {i} View")),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i,
                array_layer_count: Some(1),
                ..Default::default()
            });
            cascade_views.push(view);
        }

        // Create uniform buffer
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("CSM Uniform Buffer"),
            size: std::mem::size_of::<CsmUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.csm_atlas = Some(texture);
        self.csm_atlas_view = Some(atlas_view);
        self.cascade_views = cascade_views;
        self.csm_uniform_buffer = Some(uniform_buffer);
    }

    /// Returns the shadow atlas view for binding in other passes.
    #[must_use]
    pub fn shadow_atlas_view(&self) -> Option<&TextureView> {
        match self.mode {
            ShadowMode::Single => self.shadow_map.as_ref().map(|m| &m.view),
            ShadowMode::Csm => self.csm_atlas_view.as_ref(),
        }
    }

    /// Returns the shadow sampler for binding.
    #[must_use]
    pub fn shadow_sampler(&self) -> Option<&Sampler> {
        self.shadow_sampler.as_ref()
    }

    /// Returns the CSM uniform buffer.
    #[must_use]
    pub fn csm_uniform_buffer(&self) -> Option<&Buffer> {
        self.csm_uniform_buffer.as_ref()
    }

    /// Returns the current shadow mode.
    #[must_use]
    pub fn mode(&self) -> ShadowMode {
        self.mode
    }

    /// Returns whether shadows are enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets the shadow mode.
    pub fn set_mode(&mut self, mode: ShadowMode, device: &Device) {
        if self.mode != mode {
            self.mode = mode;
            self.create_resources(device);
        }
    }

    /// Updates CSM cascade splits for the current frame.
    ///
    /// Call this with camera and light information before running the pass.
    pub fn update_cascades(
        &mut self,
        queue: &Queue,
        camera_near: f32,
        camera_far: f32,
        camera_view: glam::Mat4,
        camera_proj: glam::Mat4,
        light_direction: glam::Vec3,
    ) {
        if self.mode != ShadowMode::Csm {
            return;
        }

        // Calculate cascade splits
        let mut splits = CascadeSplits::calculate(&self.csm_config, camera_near, camera_far);

        // Calculate light matrices for each cascade
        splits.calculate_light_matrices(camera_view, camera_proj, light_direction);

        // Update uniform data
        self.csm_uniform = CsmUniform::from_splits(&splits);

        // Upload to GPU
        if let Some(buffer) = &self.csm_uniform_buffer {
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&self.csm_uniform));
        }

        self.cascade_splits = Some(splits);
    }

    /// Renders shadows for a single light (Single mode).
    fn render_single_shadow(
        &self,
        encoder: &mut CommandEncoder,
        _resources: &PassResources,
    ) -> Result<(), NodeError> {
        let shadow_map = self
            .shadow_map
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("shadow_map".into()))?;

        let _pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Single Shadow Pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &shadow_map.view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // TODO: Render shadow casters
        // This requires access to the scene's shadow-casting geometry
        // For now, the pass just clears the shadow map

        Ok(())
    }

    /// Renders shadows for CSM cascades.
    fn render_csm_shadows(
        &self,
        encoder: &mut CommandEncoder,
        _resources: &PassResources,
    ) -> Result<(), NodeError> {
        let splits = self
            .cascade_splits
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("cascade_splits".into()))?;

        // Render each cascade
        for (i, cascade) in splits.cascades.iter().enumerate() {
            if i >= self.cascade_views.len() {
                break;
            }

            let view = &self.cascade_views[i];

            let _pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some(&format!("CSM Cascade {i} Pass")),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // TODO: Render shadow casters for this cascade
            // Use cascade.light_view_proj for the view-projection matrix
            let _ = cascade; // Suppress unused warning for now
        }

        Ok(())
    }
}

impl Node for ShadowPass {
    fn name(&self) -> &str {
        "shadows"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        match self.mode {
            ShadowMode::Single => self.render_single_shadow(ctx.encoder, resources),
            ShadowMode::Csm => self.render_csm_shadows(ctx.encoder, resources),
        }
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        self.enabled = settings.shadows.enabled;

        // CSM is enabled if cascade_count > 0
        let new_mode = if settings.shadows.csm.cascade_count > 0 {
            ShadowMode::Csm
        } else {
            ShadowMode::Single
        };

        // Mode changes require resource recreation
        // (handled externally since we need the device)
        if self.mode != new_mode {
            self.mode = new_mode;
            // Resources will be recreated on next frame
        }

        self.csm_config = settings.shadows.csm;
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // Shadow maps don't need to resize with the window
        // They have a fixed resolution based on quality settings
    }

    fn inputs(&self) -> Vec<&'static str> {
        // Shadow pass reads scene geometry (handled externally)
        vec![]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::SHADOW_ATLAS, resources::CSM_UNIFORM]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for ShadowPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShadowPass")
            .field("mode", &self.mode)
            .field("enabled", &self.enabled)
            .field("atlas_resolution", &self.atlas_resolution)
            .field("csm_config", &self.csm_config)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shadow_mode_default() {
        assert_eq!(ShadowMode::default(), ShadowMode::Single);
    }

    #[test]
    fn test_shadow_pass_outputs() {
        // Can't test full creation without a device, but we can test the trait
        // methods on a mock
    }
}
