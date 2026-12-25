//! Opaque Pass for PBR forward rendering of opaque geometry.
//!
//! The `OpaquePass` renders all opaque (non-transparent) geometry using
//! Physically Based Rendering (PBR). It integrates with the shadow system
//! and outputs to the HDR color buffer.
//!
//! # Features
//!
//! - **PBR Shading**: Cook-Torrance BRDF with metallic-roughness workflow
//! - **Shadow Mapping**: CSM and single shadow map support with PCF filtering
//! - **Image-Based Lighting**: Environment reflections via IBL
//! - **Fog Effects**: Atmospheric distance fog
//!
//! # Rendering Order
//!
//! The opaque pass executes after:
//! 1. Shadow pass (provides shadow maps)
//! 2. Depth prepass (provides depth buffer for early-Z)
//!
//! And before:
//! 1. Skybox pass
//! 2. Transparent pass
//! 3. Post-processing
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::OpaquePass;
//!
//! let opaque_pass = OpaquePass::new(
//!     &device,
//!     &queue,
//!     surface_format,
//!     wgpu::TextureFormat::Depth32Float,
//!     false,
//!     SurfaceShader::default(),
//! );
//! manager.add_pass(opaque_pass);
//! ```

use wgpu::{
    BindGroup, Device, LoadOp, Operations, Queue, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, Sampler, StoreOp, TextureFormat,
};

use crate::objects::DrawObject;
use crate::pbr::{PbrPipeline, SurfaceShader};
use crate::texture_utils::DefaultTextures;
use crate::{timing::TimedEncoder, work::prelude::*};

use super::node::{Node, NodeContext, NodeError, PassResources};
use super::surface_inputs::{surface_groups, SurfaceLayouts, SurfaceSamplers};

mod deferred;
use deferred::DeferredLighting;

/// HDR texture format for the opaque pass output.
pub const HDR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Opaque pass for PBR forward rendering.
///
/// This pass renders all opaque geometry using physically-based rendering.
/// It reads from the shadow atlas and depth buffer, and writes to the HDR
/// color target.
///
/// # Inputs
///
/// - The shadow maps of the sun and of lamps, ambient occlusion and the probes, from
///   `PassResources::outputs`
/// - The depth of the frame, from the prepass
///
/// # Outputs
///
/// - The light of the frame (`TargetViews::hdr`)
pub struct OpaquePass {
    /// The PBR render pipeline.
    pipeline: Option<PbrPipeline>,
    lighting: Lighting,
    /// Surface/HDR format for the pipeline.
    surface_format: TextureFormat,
    /// Whether to clear the color target (first pass to render to it).
    clear_color: bool,
    /// Clear color value (HDR linear).
    clear_color_value: wgpu::Color,

    // ===== Default Resources =====
    /// Default textures for materials without explicit textures.
    default_textures: DefaultTextures,
    /// For materials without textures.
    untextured: BindGroup,
    /// Shadow comparison sampler.
    shadow_sampler: Sampler,
    /// Default IBL bind group (dummy cubemaps).
    default_ibl_bind_group: BindGroup,
}

/// How the pass lights the surfaces. Only the pipelines of one way are made.
enum Lighting {
    /// It draws the objects. The masked ones write depth, since the prepass leaves them out.
    Forward { solid: Variants, masked: Variants },
    /// It lights the pictures that the G-buffer pass has drawn.
    Deferred(DeferredLighting),
}

/// A pipeline for surfaces with one visible side, and one for those with two.
struct Variants {
    single_sided: wgpu::RenderPipeline,
    double_sided: wgpu::RenderPipeline,
}

impl Variants {
    fn new(device: &Device, pipeline: &PbrPipeline, writes_depth: bool) -> Self {
        Self {
            single_sided: pipeline.variant(device, writes_depth, false),
            double_sided: pipeline.variant(device, writes_depth, true),
        }
    }

    fn choose(&self, object: &DrawObject) -> &wgpu::RenderPipeline {
        if object.double_sided {
            &self.double_sided
        } else {
            &self.single_sided
        }
    }
}

impl OpaquePass {
    /// Creates a new opaque pass with all default resources.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for uploading texture data
    /// * `surface_format` - The HDR texture format for rendering
    /// * `deferred` - Whether to light what the G-buffer pass has drawn, in place of drawing
    ///   the objects again
    /// * `surface` - The versions of the slots that the shader contains
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        surface_format: TextureFormat,
        depth_format: TextureFormat,
        deferred: bool,
        surface: SurfaceShader,
    ) -> Self {
        let pipeline = PbrPipeline::new(device, surface_format, Some(depth_format), surface);
        let lighting = if deferred {
            Lighting::Deferred(DeferredLighting::new(device, &pipeline, surface_format))
        } else {
            // The prepass writes the depth of solid objects.
            let solid = Variants::new(device, &pipeline, false);
            let masked = Variants::new(device, &pipeline, true);
            Lighting::Forward { solid, masked }
        };

        // Create default textures for materials
        let default_textures = DefaultTextures::new(device, queue);
        let untextured =
            pipeline.create_material_texture_bind_group(device, &default_textures.material_views());

        // Shadow comparison sampler
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Comparison Sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // Create default IBL bind group with dummy cubemaps
        let default_ibl_bind_group =
            create_default_ibl_bind_group(device, queue, &pipeline.skybox_bind_group_layout);

        Self {
            pipeline: Some(pipeline),
            lighting,
            surface_format,
            // Don't clear - skybox pass clears and renders first
            clear_color: false,
            clear_color_value: wgpu::Color::BLACK,
            default_textures,
            untextured,
            shadow_sampler,
            default_ibl_bind_group,
        }
    }

    /// Returns the PBR pipeline.
    #[must_use]
    pub fn pipeline(&self) -> Option<&PbrPipeline> {
        self.pipeline.as_ref()
    }

    /// Sets whether to clear the color target before rendering.
    ///
    /// Set to `true` if this is the first pass rendering to the HDR target.
    /// Set to `false` if a prior pass (e.g., skybox) has already rendered.
    pub fn set_clear_color(&mut self, clear: bool) {
        self.clear_color = clear;
    }

    /// Sets the clear color value (linear HDR).
    pub fn set_clear_color_value(&mut self, color: wgpu::Color) {
        self.clear_color_value = color;
    }

    /// Returns the surface format.
    #[must_use]
    pub fn surface_format(&self) -> TextureFormat {
        self.surface_format
    }
}

impl Node for OpaquePass {
    fn name(&self) -> &str {
        "opaque"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("pbr_pipeline".into()))?;

        let hdr_view = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .targets
            .depth
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        let camera_buffer = &resources.view()?.camera;

        let light = resources.light_buffers()?;

        // Also when nothing is visible, so that a camera that turns makes none.
        let camera_bind_group = pipeline.camera_bind_group(ctx.bind_groups, camera_buffer.as_ref());
        let lighting_bind_group = pipeline.lighting_bind_group(ctx.bind_groups, &light);

        let [shadow_bind_group, fog_bind_group] = surface_groups(
            ctx.bind_groups,
            pipeline.shader(),
            &SurfaceLayouts {
                shadows: &pipeline.shadow_bind_group_layout,
                effects: &pipeline.fog_bind_group_layout,
            },
            &SurfaceSamplers {
                shadow: &self.shadow_sampler,
                probes: &self.default_textures.sampler,
            },
            resources,
        )?;

        let deferred = match &self.lighting {
            Lighting::Deferred(deferred) => Some((
                deferred,
                deferred.pictures(ctx.bind_groups, resources, depth_view)?,
            )),
            Lighting::Forward { .. } => None,
        };

        // Skip if nothing is visible
        let lists = &resources.camera_lists;
        if lists.opaque.is_empty() && lists.masked.is_empty() {
            // Still need to clear the HDR target if configured
            if self.clear_color {
                let _pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
                    label: Some("Opaque Pass (Clear Only)"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: hdr_view,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Clear(self.clear_color_value),
                            store: StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: depth_view,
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
            return Ok(());
        }

        let ibl = resources
            .ibl_bind_group()
            .map_or(&self.default_ibl_bind_group, |group| group.as_ref());
        if let Some((deferred, pictures)) = &deferred {
            let groups = [
                (0, &camera_bind_group),
                (1, &lighting_bind_group),
                (2, pictures),
                (3, &shadow_bind_group),
                (5, ibl),
                (6, &fog_bind_group),
            ];
            deferred.run(ctx, hdr_view, &groups);
            return Ok(());
        }
        let Lighting::Forward { solid, masked } = &self.lighting else {
            return Ok(());
        };

        // Determine load operation for color target
        let color_load_op = if self.clear_color {
            LoadOp::Clear(self.clear_color_value)
        } else {
            LoadOp::Load
        };

        let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
            label: Some("Opaque Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: color_load_op,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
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

        // Set pipeline and shared bind groups
        pass.set_bind_group(0, &camera_bind_group, &[]);
        pass.set_bind_group(1, &lighting_bind_group, &[]);
        pass.set_bind_group(5, ibl, &[]);
        pass.set_bind_group(6, &fog_bind_group, &[]);

        pass.set_bind_group(3, &shadow_bind_group, &[]);

        let table = resources.object_table()?;
        let material = Some((4, &self.untextured));
        table.draw(&mut pass, &lists.opaque, 2, material, |o| solid.choose(o));
        table.draw(&mut pass, &lists.masked, 2, material, |o| masked.choose(o));

        Ok(())
    }
}

impl std::fmt::Debug for OpaquePass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpaquePass")
            .field("surface_format", &self.surface_format)
            .field("clear_color", &self.clear_color)
            .field("clear_color_value", &self.clear_color_value)
            .field("has_pipeline", &self.pipeline.is_some())
            .finish()
    }
}

/// Creates a default IBL bind group with placeholder textures.
///
/// This creates dummy BRDF LUT, irradiance map, and prefilter map textures
/// to allow rendering without IBL. The textures are black cubemaps which
/// result in no IBL contribution.
fn create_default_ibl_bind_group(
    device: &Device,
    queue: &Queue,
    layout: &wgpu::BindGroupLayout,
) -> BindGroup {
    // Create a 1x1 black BRDF LUT texture (2D)
    let brdf_lut_texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Default BRDF LUT"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let brdf_lut_view = brdf_lut_texture.create_view(&wgpu::TextureViewDescriptor::default());

    // Upload black pixel to BRDF LUT
    queue.upload_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &brdf_lut_texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[0u8; 4], // 2x f16 = 4 bytes
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );

    // Create 1x1x6 black cubemap for irradiance and prefilter
    let cube_texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Default IBL Cubemap"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
    });
    let irradiance_view = cube_texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Default Irradiance View"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    let prefilter_view = cube_texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Default Prefilter View"),
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });

    // Upload black pixels to each cube face
    let black_pixel = [0u8; 8]; // 4x f16 = 8 bytes
    for face in 0..6 {
        queue.upload_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &cube_texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: face,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &black_pixel,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    // Create samplers
    let brdf_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("BRDF LUT Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let ibl_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("IBL Sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    // Create bind group matching the IBL layout
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Default IBL Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&brdf_lut_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&brdf_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&irradiance_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&ibl_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&prefilter_view),
            },
        ],
    })
}

#[cfg(test)]
mod tests;
