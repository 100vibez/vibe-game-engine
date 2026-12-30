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

use crate::pipeline_config::AntiAliasingMode;
use crate::ssr::{Brought, Gathered, Mirror, SceneMips, Surroundings};
use crate::ssr::{
    SsrCameraParams, SsrParams, SsrPipeline, SsrResolveParams, SsrResolvePipeline, SsrSettings,
};
use crate::HDR_FORMAT;

use super::node::{Node, NodeContext, NodeError, PassResources};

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
    /// The underlying SSR pipeline.
    pipeline: Option<SsrPipeline>,
    /// Which layer of a surface the reflections serve.
    mirror: Mirror,
    /// Current SSR settings.
    settings: SsrSettings,
    /// Current render target dimensions.
    width: u32,
    height: u32,
    /// Linear sampler for G-buffer sampling.
    gbuffer_sampler: Option<Sampler>,
    /// The copy of the scene that the resolve reads, with its smaller sizes.
    scene_copy: Option<SceneMips>,
    /// What the rays brought back, with its smaller sizes (REQ-RND-153). One pixel where
    /// the settings do without it.
    gathered: Gathered,
    /// Resolve pipeline for compositing SSR.
    resolve_pipeline: Option<SsrResolvePipeline>,
    /// Point sampler for HiZ sampling.
    hiz_sampler: Option<Sampler>,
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
    /// * `mirror` - Which layer of a surface the reflections serve
    #[must_use]
    pub fn new(
        device: &Device,
        width: u32,
        height: u32,
        settings: &SsrSettings,
        mirror: Mirror,
    ) -> Self {
        let pipeline = SsrPipeline::new(device, width, height, settings, mirror);
        let resolve_pipeline = SsrResolvePipeline::new(device, HDR_FORMAT, mirror);
        let scene_copy = SceneMips::new(device, width, height);
        let gathered = gathered_for(device, (width, height), settings, mirror);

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
            pipeline: Some(pipeline),
            mirror,
            settings: *settings,
            width,
            height,
            gbuffer_sampler: Some(gbuffer_sampler),
            scene_copy: Some(scene_copy),
            gathered,
            resolve_pipeline: Some(resolve_pipeline),
            hiz_sampler: Some(hiz_sampler),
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
        let settings = SsrSettings::default();
        Self::new(device, width, height, &settings, Mirror::Surface)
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
        let had = (self.settings.cone_borders, self.settings.half_resolution);
        if had != (settings.cone_borders, settings.half_resolution) {
            let size = (self.width, self.height);
            self.gathered = gathered_for(device, size, settings, self.mirror);
        }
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
}

/// The picture of what the rays bring back, for a picture of `width` by `height`: one pixel
/// for each ray, or one pixel in all where the settings do without it.
fn gathered_for(
    device: &Device,
    (width, height): (u32, u32),
    settings: &SsrSettings,
    mirror: Mirror,
) -> Gathered {
    if !settings.cone_borders {
        return Gathered::new(device, (1, 1), mirror);
    }
    let block = if settings.half_resolution { 2 } else { 1 };
    Gathered::new(device, (width / block, height / block), mirror)
}

impl Node for SsrPass {
    fn name(&self) -> &'static str {
        "ssr"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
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
            .targets
            .depth
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth".into()))?;

        // Get HiZ pyramid texture (required for efficient ray marching)
        // Skip SSR if HiZ pyramid isn't available
        let hiz_arc = match resources.targets.hiz_pyramid.clone() {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: HiZ pyramid not available");
                return Ok(());
            }
        };
        let hiz_view: &wgpu::TextureView = &hiz_arc;

        // Get normal texture from G-buffer (required for reflection direction)
        // Skip SSR if normals aren't available (scene doesn't have G-buffer)
        let normal_arc = match resources.targets.normals.clone() {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: normals texture not available");
                return Ok(());
            }
        };
        let normal_view: &wgpu::TextureView = &normal_arc;

        // Get roughness texture from G-buffer (required for blur/quality)
        // Skip SSR if roughness isn't available
        let roughness_arc = match resources.targets.roughness.clone() {
            Some(arc) => arc,
            None => {
                log::debug!("Skipping SSR pass: roughness texture not available");
                return Ok(());
            }
        };
        let roughness_view: &wgpu::TextureView = &roughness_arc;

        // Create SSR parameters
        let mixes_frames = resources.settings.anti_aliasing == AntiAliasingMode::TAA;
        let mut ssr_params =
            SsrParams::from_settings(&self.settings, ctx.frame_index, mixes_frames);
        let marks = resources.outputs.borrow().water_marks.clone();
        ssr_params.has_marks = u32::from(marks.is_some());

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

        let params_bind_group = pipeline.params_bind_group(ctx.bind_groups);

        // Without marks nothing reads what is bound in their place.
        let water_marks = marks.as_deref().unwrap_or(roughness_view);
        let gbuffer_bind_group = pipeline.gbuffer_bind_group(
            ctx.bind_groups,
            depth_view,
            normal_view,
            roughness_view,
            water_marks,
            gbuffer_sampler,
        );

        let output_bind_group = pipeline.output_bind_group(ctx.bind_groups);

        let hiz_bind_group = pipeline.hiz_bind_group(ctx.bind_groups, hiz_view, hiz_sampler);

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
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr".into()))?;
        let scene_copy = self
            .scene_copy
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ssr_scene_copy".into()))?;
        let prefilter_view = resources
            .ibl_prefilter_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ibl_prefilter_view".into()))?;
        let prefilter_sampler = resources
            .ibl_prefilter_sampler
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("ibl_prefilter_sampler".into()))?;

        // With its alpha, which is the brightness of the sky in the reflections.
        ctx.encoder.copy_texture_to_texture(
            hdr_view.texture().as_image_copy(),
            scene_copy.texture().as_image_copy(),
            hdr_view.texture().size(),
        );
        scene_copy.make_smaller_sizes(ctx.bind_groups, ctx.encoder);
        if self.settings.cone_borders {
            let brought = Brought {
                hit_uv: &pipeline.output_textures.hit_uv_view,
                mask: &pipeline.output_textures.mask_view,
                roughness: roughness_view,
                depth: depth_view,
                inverse_projection: projection.inverse(),
                scene: (scene_copy.view(), scene_copy.sampler()),
                screen_size: (self.width, self.height),
                traced_pixel: ssr_params.traced_pixel,
            };
            let (groups, queue) = (&mut *ctx.bind_groups, ctx.queue);
            self.gathered.gather(groups, ctx.encoder, queue, &brought);
        }

        let mut resolve_params = SsrResolveParams::new(
            self.width,
            self.height,
            resources.camera_view,
            projection,
            self.settings.debug_mode,
        );
        resolve_params.traced_pixel = ssr_params.traced_pixel;
        resolve_params.has_marks = ssr_params.has_marks;
        resolve_params.cone_borders = u32::from(self.settings.cone_borders);
        resolve_params.roughness_limit = self.settings.roughness_threshold;
        let resolve_params_bind_group = resolve_pipeline.params_bind_group(ctx.bind_groups);
        let resolve_ssr_bind_group = resolve_pipeline.ssr_bind_group(
            ctx.bind_groups,
            &pipeline.output_textures.hit_uv_view,
            &pipeline.output_textures.mask_view,
            &pipeline.result_sampler,
        );
        let resolve_scene_bind_group = resolve_pipeline.scene_bind_group(
            ctx.bind_groups,
            scene_copy.view(),
            scene_copy.sampler(),
        );
        let (reflections, base_color) = {
            let outputs = resources.outputs.borrow();
            (outputs.reflections.clone(), outputs.base_color.clone())
        };
        let resolve_gbuffer_bind_group = resolve_pipeline.gbuffer_bind_group(
            ctx.bind_groups,
            roughness_view,
            normal_view,
            gbuffer_sampler,
            water_marks,
            base_color.as_deref().filter(|_| self.mirror.reads_coat()),
        );
        let surroundings = Surroundings {
            sky: (prefilter_view, prefilter_sampler),
            probes: reflections.as_ref(),
            depth: depth_view,
        };
        let resolve_ibl_bind_group =
            resolve_pipeline.ibl_bind_group(ctx.bind_groups, &surroundings);
        let gathered_bind_group =
            resolve_pipeline.gathered_bind_group(ctx.bind_groups, &self.gathered);

        resolve_pipeline.resolve(
            ctx.encoder,
            ctx.queue,
            hdr_view,
            &resolve_params,
            &resolve_params_bind_group,
            &resolve_ssr_bind_group,
            &resolve_scene_bind_group,
            &resolve_gbuffer_bind_group,
            (&resolve_ibl_bind_group, &gathered_bind_group),
        );

        Ok(())
    }
}

impl std::fmt::Debug for SsrPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SsrPass")
            .field("has_pipeline", &self.pipeline.is_some())
            .field("settings", &self.settings)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_gbuffer_sampler", &self.gbuffer_sampler.is_some())
            .field("has_hiz_sampler", &self.hiz_sampler.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(settings.max_steps >= 32);
        assert!(settings.max_distance > 0.0);
        assert!(settings.thickness > 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn test_ssr_params_from_settings() {
        let settings = SsrSettings::default();
        let params = SsrParams::from_settings(&settings, 5, false);

        assert_eq!(params.max_steps, settings.max_steps);
        // Use approximate comparison for f32
        assert!((params.max_distance - settings.max_distance).abs() < f32::EPSILON);
    }
}
