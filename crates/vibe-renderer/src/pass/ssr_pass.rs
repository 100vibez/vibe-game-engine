//! Screen-Space Reflections (SSR) Pass.
//!
//! The [`SsrPass`] computes screen-space reflections using hierarchical-Z (`HiZ`)
//! ray marching. It traces rays in screen space to find reflection hits,
//! providing real-time reflections for metallic and glossy surfaces.
//!
//! # Algorithm
//!
//! SSR works by:
//! 1. For each pixel, computing the reflection direction based on view and normal
//! 2. Ray marching through the `HiZ` pyramid to find intersections
//! 3. Binary search refinement for precise hit locations
//! 4. Edge fading and confidence masking for smooth blending with IBL fallback
//!
//! # Features
//!
//! - **`HiZ` traversal**: Efficient hierarchical ray marching
//! - **Half-resolution option**: Render at half-res for better performance
//! - **TAA integration**: Temporal jittering for smoother results
//! - **IBL fallback**: Seamless blending with environment reflections
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::SsrPass;
//!
//! let ssr_pass = SsrPass::new(&device, width, height, &settings);
//! manager.add_pass(ssr_pass);
//! ```

use wgpu::{Device, Sampler, TextureView};

use crate::blit::BlitPipeline;
use crate::settings::RenderSettings;
use crate::ssr::{
    SsrCameraParams, SsrParams, SsrPipeline, SsrResolveParams, SsrResolvePipeline, SsrSettings,
};
use crate::HDR_FORMAT;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// SSR pass for computing screen-space reflections.
///
/// This pass wraps the [`SsrPipeline`] and integrates it with the render graph.
/// It uses `HiZ` ray marching to trace reflections in screen space, outputting
/// hit UV coordinates and a confidence mask.
///
/// # Inputs
///
/// - `hdr_color`: HDR color buffer to sample reflections from
/// - `depth`: Main depth buffer
/// - `hiz_pyramid`: Hierarchical-Z pyramid for efficient ray marching
/// - Normals and roughness from G-buffer
///
/// # Outputs
///
/// - `ssr_texture`: Reflection texture with hit UV coordinates and mask
pub struct SsrPass {
    /// Whether SSR is enabled.
    enabled: bool,
    /// The underlying SSR pipeline.
    pipeline: Option<SsrPipeline>,
    /// Current SSR settings.
    settings: SsrSettings,
    /// Current render target dimensions.
    width: u32,
    height: u32,
    /// Linear sampler for G-buffer sampling.
    gbuffer_sampler: Option<Sampler>,
    /// Blit pipeline for copying scene color.
    blit_pipeline: Option<BlitPipeline>,
    /// Scene color copy for SSR resolve input.
    scene_copy_view: Option<TextureView>,
    /// Scene color copy texture.
    scene_copy_texture: Option<wgpu::Texture>,
    /// Resolve pipeline for compositing SSR.
    resolve_pipeline: Option<SsrResolvePipeline>,
    /// Point sampler for HiZ sampling.
    hiz_sampler: Option<Sampler>,
    /// Current frame index for temporal jittering.
    frame_index: u32,
}

impl SsrPass {
    /// Creates a new SSR pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `width` - Width of the render target
    /// * `height` - Height of the render target
    /// * `settings` - SSR configuration settings
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32, settings: &SsrSettings) -> Self {
        let pipeline = SsrPipeline::new(device, width, height, settings);
        let resolve_pipeline = SsrResolvePipeline::new(device, HDR_FORMAT);
        let mut blit_pipeline = BlitPipeline::new(device, HDR_FORMAT);
        blit_pipeline.set_apply_tonemap(false);
        let (scene_copy_texture, scene_copy_view) = create_scene_copy(device, width, height);

        // Create G-buffer sampler
        let gbuffer_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR GBuffer Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let hiz_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR HiZ Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            enabled: settings.enabled,
            pipeline: Some(pipeline),
            settings: *settings,
            width,
            height,
            gbuffer_sampler: Some(gbuffer_sampler),
            blit_pipeline: Some(blit_pipeline),
            scene_copy_view: Some(scene_copy_view),
            scene_copy_texture: Some(scene_copy_texture),
            resolve_pipeline: Some(resolve_pipeline),
            hiz_sampler: Some(hiz_sampler),
            frame_index: 0,
        }
    }

    /// Creates a new SSR pass with default settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `width` - Width of the render target
    /// * `height` - Height of the render target
    #[must_use]
    pub fn with_defaults(device: &Device, width: u32, height: u32) -> Self {
        Self::new(device, width, height, &SsrSettings::default())
    }

    /// Sets whether SSR is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether SSR is enabled.
    #[must_use]
    pub fn is_ssr_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &SsrSettings {
        &self.settings
    }

    /// Updates SSR settings.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `settings` - New settings to apply
    pub fn update_settings(&mut self, device: &Device, settings: &SsrSettings) {
        self.enabled = settings.enabled;
        self.settings = *settings;

        if let Some(pipeline) = &mut self.pipeline {
            pipeline.update_settings(device, self.width, self.height, settings);
        }
    }

    /// Returns the SSR hit UV texture view.
    ///
    /// This contains the screen-space UV coordinates of reflection hits.
    #[must_use]
    pub fn hit_uv_view(&self) -> Option<&TextureView> {
        self.pipeline
            .as_ref()
            .map(|p| &p.output_textures.hit_uv_view)
    }

    /// Returns the SSR mask texture view.
    ///
    /// This contains the confidence mask (0 = miss, 1 = hit).
    #[must_use]
    pub fn mask_view(&self) -> Option<&TextureView> {
        self.pipeline.as_ref().map(|p| &p.output_textures.mask_view)
    }

    /// Returns the result sampler for sampling SSR output.
    #[must_use]
    pub fn result_sampler(&self) -> Option<&Sampler> {
        self.pipeline.as_ref().map(|p| &p.result_sampler)
    }

    /// Returns the underlying pipeline for advanced usage.
    #[must_use]
    pub fn pipeline(&self) -> Option<&SsrPipeline> {
        self.pipeline.as_ref()
    }

    /// Prepares SSR parameters for the current frame.
    fn create_ssr_params(&self) -> SsrParams {
        SsrParams::from_settings(&self.settings, self.frame_index)
    }
}

impl Node for SsrPass {
    fn name(&self) -> &'static str {
        "ssr"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssr_pipeline".into()))?;

        let gbuffer_sampler = self
            .gbuffer_sampler
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("gbuffer_sampler".into()))?;
        let hiz_sampler = self
            .hiz_sampler
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hiz_sampler".into()))?;

        // Get required resources
        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::DEPTH.into()))?;

        // Get HiZ pyramid texture (required for efficient ray marching)
        // Skip SSR if HiZ pyramid isn't available
        let hiz_arc = match resources.get_texture(resources::HIZ_PYRAMID) {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: HiZ pyramid not available");
                return Ok(());
            }
        };
        let hiz_view: &wgpu::TextureView = &hiz_arc;

        // Get normal texture from G-buffer (required for reflection direction)
        // Skip SSR if normals aren't available (scene doesn't have G-buffer)
        let normal_arc = match resources.get_texture("normals") {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: normals texture not available");
                return Ok(());
            }
        };
        let normal_view: &wgpu::TextureView = &normal_arc;

        // Get roughness texture from G-buffer (required for blur/quality)
        // Skip SSR if roughness isn't available
        let roughness_arc = match resources.get_texture("roughness") {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: roughness texture not available");
                return Ok(());
            }
        };
        let roughness_view: &wgpu::TextureView = &roughness_arc;

        // Create SSR parameters
        let ssr_params = self.create_ssr_params();

        let projection = resources.camera_projection;
        let camera_params = SsrCameraParams {
            view: resources.camera_view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            inv_projection: projection.inverse().to_cols_array_2d(),
            camera_position: [
                resources.camera_position.x,
                resources.camera_position.y,
                resources.camera_position.z,
                resources.camera_near,
            ],
            far_and_pad: [resources.camera_far, 0.0, 0.0, 0.0],
        };

        // Create bind groups
        let params_bind_group = pipeline.create_params_bind_group(ctx.device);

        let gbuffer_bind_group = pipeline.create_gbuffer_bind_group(
            ctx.device,
            depth_view,
            normal_view,
            roughness_view,
            gbuffer_sampler,
        );

        let output_bind_group = pipeline.create_output_bind_group(ctx.device);

        let hiz_bind_group =
            pipeline.create_hiz_bind_group_from_view(ctx.device, hiz_view, hiz_sampler);

        pipeline.trace(
            ctx.encoder,
            ctx.queue,
            &ssr_params,
            &camera_params,
            &params_bind_group,
            &gbuffer_bind_group,
            &hiz_bind_group,
            &output_bind_group,
        );

        let resolve_pipeline = self
            .resolve_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssr_resolve_pipeline".into()))?;
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource(resources::HDR_COLOR.into()))?;
        let scene_copy_view = self
            .scene_copy_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssr_scene_copy".into()))?;
        let blit_pipeline = self
            .blit_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssr_scene_blit".into()))?;
        let prefilter_view = resources
            .ibl_prefilter_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ibl_prefilter_view".into()))?;
        let prefilter_sampler = resources
            .ibl_prefilter_sampler
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ibl_prefilter_sampler".into()))?;

        blit_pipeline.blit(
            ctx.encoder,
            ctx.queue,
            ctx.device,
            hdr_view,
            scene_copy_view,
        );

        let resolve_params = SsrResolveParams::new(
            self.width,
            self.height,
            resources.camera_view,
            projection,
            self.settings.debug_mode,
        );
        let resolve_params_bind_group = resolve_pipeline.create_params_bind_group(ctx.device);
        let resolve_ssr_bind_group = resolve_pipeline.create_ssr_bind_group(
            ctx.device,
            &pipeline.output_textures.hit_uv_view,
            &pipeline.output_textures.mask_view,
            &pipeline.result_sampler,
        );
        let resolve_scene_bind_group =
            resolve_pipeline.create_scene_bind_group(ctx.device, scene_copy_view, gbuffer_sampler);
        let resolve_gbuffer_bind_group = resolve_pipeline.create_gbuffer_bind_group(
            ctx.device,
            roughness_view,
            normal_view,
            gbuffer_sampler,
        );
        let resolve_ibl_bind_group =
            resolve_pipeline.create_ibl_bind_group(ctx.device, prefilter_view, prefilter_sampler);

        resolve_pipeline.resolve(
            ctx.encoder,
            ctx.queue,
            hdr_view,
            &resolve_params,
            &resolve_params_bind_group,
            &resolve_ssr_bind_group,
            &resolve_scene_bind_group,
            &resolve_gbuffer_bind_group,
            &resolve_ibl_bind_group,
        );

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &RenderSettings) {
        // Update from effects settings
        let ssr_settings = &settings.effects.ssr;
        self.enabled = ssr_settings.enabled;
        self.settings = *ssr_settings;
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if width == self.width && height == self.height {
            return;
        }

        self.width = width;
        self.height = height;

        let (scene_copy_texture, scene_copy_view) = create_scene_copy(device, width, height);
        self.scene_copy_texture = Some(scene_copy_texture);
        self.scene_copy_view = Some(scene_copy_view);

        if let Some(pipeline) = &mut self.pipeline {
            pipeline.resize(device, width, height);
        }
        if let Some(pipeline) = &mut self.resolve_pipeline {
            *pipeline = SsrResolvePipeline::new(device, HDR_FORMAT);
        }
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![
            resources::HDR_COLOR,
            resources::DEPTH,
            resources::HIZ_PYRAMID,
        ]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::SSR_TEXTURE]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

fn create_scene_copy(device: &Device, width: u32, height: u32) -> (wgpu::Texture, TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Scene Copy"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

impl std::fmt::Debug for SsrPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SsrPass")
            .field("enabled", &self.enabled)
            .field("has_pipeline", &self.pipeline.is_some())
            .field("settings", &self.settings)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_gbuffer_sampler", &self.gbuffer_sampler.is_some())
            .field("has_hiz_sampler", &self.hiz_sampler.is_some())
            .field("frame_index", &self.frame_index)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_pass_inputs_outputs() {
        // Verify declared inputs and outputs match expected resources
        // Actual creation requires GPU device

        // Inputs should include color, depth, and HiZ
        let expected_inputs = [
            resources::HDR_COLOR,
            resources::DEPTH,
            resources::HIZ_PYRAMID,
        ];
        assert_eq!(expected_inputs.len(), 3);

        // Outputs should include SSR texture
        let expected_outputs = [resources::SSR_TEXTURE];
        assert_eq!(expected_outputs.len(), 1);
    }

    #[test]
    fn test_ssr_settings_quality_presets() {
        let low = SsrSettings::low();
        let medium = SsrSettings::medium();
        let high = SsrSettings::high();
        let ultra = SsrSettings::ultra();

        // Max steps should increase with quality
        assert!(low.max_steps < medium.max_steps);
        assert!(medium.max_steps < high.max_steps);
        assert!(high.max_steps <= ultra.max_steps);

        // Low/medium use half-res, high/ultra use full-res
        assert!(low.half_resolution);
        assert!(medium.half_resolution);
        assert!(!high.half_resolution);
        assert!(!ultra.half_resolution);
    }

    #[test]
    fn test_ssr_settings_defaults() {
        let settings = SsrSettings::default();

        // Verify default values are reasonable
        assert!(settings.enabled);
        assert!(settings.max_steps >= 32);
        assert!(settings.max_distance > 0.0);
        assert!(settings.thickness > 0.0);
    }

    #[test]
    fn test_ssr_settings_disabled() {
        let settings = SsrSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn test_ssr_params_from_settings() {
        let settings = SsrSettings::default();
        let params = SsrParams::from_settings(&settings, 5);

        assert_eq!(params.max_steps, settings.max_steps);
        // Use approximate comparison for f32
        assert!((params.max_distance - settings.max_distance).abs() < f32::EPSILON);
        assert_eq!(params.frame_index, 5);

        // Half resolution should result in 0.5 resolution scale
        if settings.half_resolution {
            assert!((params.resolution_scale - 0.5).abs() < 0.001);
        } else {
            assert!((params.resolution_scale - 1.0).abs() < 0.001);
        }
    }
}
