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
//! // Add to the render graph as a pass
//! manager.add_pass(shadow_pass);
//! ```

use std::sync::{Arc, RwLock};
use wgpu::{
    util::DeviceExt, Buffer, CommandEncoder, Device, LoadOp, Operations, Queue,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, Sampler, StoreOp, Texture, TextureView,
};

use crate::csm::{CascadeSplits, CsmConfig, CsmUniform};
use crate::settings::{RenderSettings, ShadowSettings};
use crate::shadow::{ShadowLightUniform, ShadowMap, ShadowPipeline, SHADOW_DEPTH_FORMAT};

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
    /// CSM uniform buffer.
    csm_uniform_buffer: Option<Buffer>,
    /// CSM uniform data (for CPU-side updates).
    csm_uniform: RwLock<CsmUniform>,
    /// Current cascade splits.
    cascade_splits: RwLock<Option<CascadeSplits>>,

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
            csm_uniform_buffer: None,
            csm_uniform: RwLock::new(CsmUniform::default()),
            cascade_splits: RwLock::new(None),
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
        let cascade_res = self.csm_config.cascade_resolution;
        let atlas_size = cascade_res.saturating_mul(2);

        // Create atlas as a single 2D texture (2x2 layout).
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CSM Shadow Atlas"),
            size: wgpu::Extent3d {
                width: atlas_size,
                height: atlas_size,
                depth_or_array_layers: 1,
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
            ..Default::default()
        });

        // Create uniform buffer
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("CSM Uniform Buffer"),
            size: std::mem::size_of::<CsmUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        *self
            .csm_uniform
            .write()
            .expect("shadow pass csm uniform lock poisoned") = CsmUniform::default();
        *self
            .cascade_splits
            .write()
            .expect("shadow pass cascade splits lock poisoned") = None;

        self.csm_atlas = Some(texture);
        self.csm_atlas_view = Some(atlas_view);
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

    /// Updates the single shadow map's light view-projection matrix.
    ///
    /// Call this with the light's view-projection matrix before running the pass.
    /// This is used in Single shadow mode.
    pub fn update_single_shadow(&mut self, light_view_proj: glam::Mat4) {
        if let Some(shadow_map) = &mut self.shadow_map {
            shadow_map.light_view_proj = light_view_proj;
        }
    }

    /// Updates CSM cascade splits for the current frame.
    ///
    /// Call this with camera and light information before running the pass.
    pub fn update_cascades(
        &self,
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
        splits.calculate_light_matrices(
            camera_view,
            camera_proj,
            camera_near,
            camera_far,
            light_direction,
        );

        // Update uniform data
        let mut uniform = self
            .csm_uniform
            .write()
            .expect("shadow pass csm uniform lock poisoned");
        *uniform = CsmUniform::from_splits(&splits);

        // Upload to GPU
        if let Some(buffer) = &self.csm_uniform_buffer {
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&*uniform));
        }

        *self
            .cascade_splits
            .write()
            .expect("shadow pass cascade splits lock poisoned") = Some(splits);
    }

    /// Renders shadows for a single light (Single mode).
    fn render_single_shadow(
        &self,
        encoder: &mut CommandEncoder,
        resources: &PassResources,
        device: &Device,
    ) -> Result<(), NodeError> {
        let shadow_map = self
            .shadow_map
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("shadow_map".into()))?;

        let shadow_pipeline = self
            .shadow_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("shadow_pipeline".into()))?;

        // Skip if no draw calls
        if resources.draw_calls.is_empty() {
            // Just clear the shadow map
            let _pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Single Shadow Pass (Clear Only)"),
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
            return Ok(());
        }

        // Create light uniform buffer with the light view-proj matrix from resources
        // Use the shadow map's light_view_proj if set, otherwise fall back to resources
        let light_vp = if shadow_map.light_view_proj != glam::Mat4::IDENTITY {
            shadow_map.light_view_proj
        } else {
            resources.light_view_proj
        };
        let light_uniform = ShadowLightUniform::new(light_vp);
        let light_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shadow Light Uniform Buffer"),
            contents: bytemuck::bytes_of(&light_uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Create light bind group
        let light_bind_group = shadow_pipeline.create_light_bind_group(device, &light_buffer);

        // Begin render pass
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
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

        // Set pipeline and light bind group (shared across all draw calls)
        pass.set_pipeline(&shadow_pipeline.pipeline);
        pass.set_bind_group(0, &light_bind_group, &[]);

        // Render each shadow-casting draw call
        for draw_call in resources
            .draw_calls
            .iter()
            .filter(|call| !call.is_transparent)
        {
            // Extract model matrix from the draw call's model buffer
            // The model buffer contains ModelUniformPbr which starts with the model matrix
            // We need to create a ShadowModelUniform bind group
            // Since ModelUniformPbr starts with model matrix (64 bytes), we can use the buffer directly
            // as the shader only reads the first mat4x4

            // Create model bind group (reuses the existing model buffer)
            let model_bind_group =
                shadow_pipeline.create_model_bind_group(device, &draw_call.model_buffer);

            pass.set_bind_group(1, &model_bind_group, &[]);

            // Set vertex and index buffers
            pass.set_vertex_buffer(0, draw_call.vertex_buffer.slice(..));
            pass.set_index_buffer(draw_call.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

            // Draw
            pass.draw_indexed(0..draw_call.index_count, 0, 0..1);
        }

        Ok(())
    }

    /// Renders shadows for CSM cascades.
    fn render_csm_shadows(
        &self,
        encoder: &mut CommandEncoder,
        resources: &PassResources,
        device: &Device,
    ) -> Result<(), NodeError> {
        let splits_ref = self
            .cascade_splits
            .read()
            .expect("shadow pass cascade splits lock poisoned");
        let splits = splits_ref
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("cascade_splits".into()))?;

        let shadow_pipeline = self
            .shadow_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("shadow_pipeline".into()))?;

        let atlas_view = self
            .csm_atlas_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("csm_atlas_view".into()))?;

        let cascade_res = self.csm_config.cascade_resolution;

        // Clear the atlas once before rendering cascades.
        {
            let _clear_pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("CSM Atlas Clear"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: atlas_view,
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
        }

        // Render each cascade.
        for (i, cascade) in splits.cascades.iter().enumerate() {
            if i >= splits.config.cascade_count as usize {
                break;
            }

            let tile_x = (i % 2) as u32 * cascade_res;
            let tile_y = (i / 2) as u32 * cascade_res;

            if resources.draw_calls.is_empty() {
                continue;
            }

            // Create light uniform buffer with this cascade's view-proj matrix
            let light_uniform = ShadowLightUniform::new(cascade.view_proj);
            let light_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("CSM Cascade {i} Light Uniform Buffer")),
                contents: bytemuck::bytes_of(&light_uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });

            // Create light bind group for this cascade
            let light_bind_group = shadow_pipeline.create_light_bind_group(device, &light_buffer);

            // Begin render pass for this cascade
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some(&format!("CSM Cascade {i} Pass")),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: atlas_view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Set pipeline and light bind group (shared across all draw calls for this cascade)
            pass.set_pipeline(&shadow_pipeline.pipeline);
            pass.set_bind_group(0, &light_bind_group, &[]);
            pass.set_viewport(
                tile_x as f32,
                tile_y as f32,
                cascade_res as f32,
                cascade_res as f32,
                0.0,
                1.0,
            );
            pass.set_scissor_rect(tile_x, tile_y, cascade_res, cascade_res);

            // Render each shadow-casting draw call
            for draw_call in resources
                .draw_calls
                .iter()
                .filter(|call| !call.is_transparent)
            {
                // Create model bind group (reuses the existing model buffer)
                // The ModelUniformPbr buffer starts with the model matrix
                let model_bind_group =
                    shadow_pipeline.create_model_bind_group(device, &draw_call.model_buffer);

                pass.set_bind_group(1, &model_bind_group, &[]);

                // Set vertex and index buffers
                pass.set_vertex_buffer(0, draw_call.vertex_buffer.slice(..));
                pass.set_index_buffer(draw_call.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

                // Draw
                pass.draw_indexed(0..draw_call.index_count, 0, 0..1);
            }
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

        if let Some(view) = self.shadow_atlas_view() {
            resources.add_texture_output(resources::SHADOW_ATLAS, Arc::new(view.clone()));
        }
        if let Some(buffer) = self.csm_uniform_buffer() {
            resources.add_buffer_output(resources::CSM_UNIFORM, Arc::new(buffer.clone()));
        }
        if let Some(buffer) = resources.get_buffer(resources::SHADOW_DATA) {
            resources.add_buffer_output(resources::SHADOW_DATA, Arc::clone(&buffer));
        } else {
            log::warn!("Shadow pass missing SHADOW_DATA buffer");
        }

        match self.mode {
            ShadowMode::Single => self.render_single_shadow(ctx.encoder, resources, ctx.device),
            ShadowMode::Csm => {
                if let Some(light_dir) = resources.shadow_light_direction {
                    self.update_cascades(
                        ctx.queue,
                        resources.camera_near,
                        resources.camera_far,
                        resources.camera_view,
                        // Without the TAA jitter, which would move the maps
                        resources.camera_projection_unjittered,
                        light_dir,
                    );
                } else if let Some(buffer) = self.csm_uniform_buffer.as_ref() {
                    let uniform = CsmUniform::disabled();
                    ctx.queue
                        .write_buffer(buffer, 0, bytemuck::bytes_of(&uniform));
                    return Ok(());
                }
                // Skip CSM rendering if cascade_splits aren't configured
                // This allows scenes without explicit CSM setup to render without errors
                if self
                    .cascade_splits
                    .read()
                    .expect("shadow pass cascade splits lock poisoned")
                    .is_none()
                {
                    log::debug!("Skipping CSM shadow pass: cascade_splits not configured");
                    return Ok(());
                }
                self.render_csm_shadows(ctx.encoder, resources, ctx.device)
            }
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
        vec![
            resources::SHADOW_ATLAS,
            resources::CSM_UNIFORM,
            resources::SHADOW_DATA,
        ]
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
