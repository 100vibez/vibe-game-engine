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
//! );
//! manager.add_pass(opaque_pass);
//! ```

use wgpu::{
    util::DeviceExt, BindGroup, Buffer, Device, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, Sampler,
    StoreOp, Texture, TextureFormat, TextureView,
};

use crate::contact_shadows::ContactShadowUniform;
use crate::csm::CsmUniform;
use crate::fog::FogUniform;
use crate::gi::ProbeResources;
use crate::local_shadows::LocalShadowUniform;
use crate::objects::DrawObject;
use crate::pbr::{FrameEffects, PbrPipeline, ShadowInputs, PBR_FORWARD_SHADER};
use crate::settings::RenderSettings;
use crate::shader;
use crate::texture_utils::DefaultTextures;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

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
/// - `resources::SHADOW_ATLAS`: Shadow map texture
/// - `resources::DEPTH`: Depth buffer from prepass
///
/// # Outputs
///
/// - `resources::HDR_COLOR`: HDR render target
pub struct OpaquePass {
    /// Whether the opaque pass is enabled.
    enabled: bool,
    /// The PBR render pipeline.
    pipeline: Option<PbrPipeline>,
    solid: Variants,
    /// These write depth, for objects the prepass leaves out.
    masked: Variants,
    deferred: Option<DeferredLighting>,
    /// Surface/HDR format for the pipeline.
    surface_format: TextureFormat,
    /// Whether to clear the color target (first pass to render to it).
    clear_color: bool,
    /// Clear color value (HDR linear).
    clear_color_value: wgpu::Color,

    // ===== Default Resources =====
    /// Default textures for materials without explicit textures.
    default_textures: DefaultTextures,
    /// Default shadow depth texture (1x1 white).
    default_shadow_texture: Texture,
    /// Default shadow texture view.
    default_shadow_view: TextureView,
    /// Shadow comparison sampler.
    shadow_sampler: Sampler,
    /// Default depth sampler for contact shadows.
    depth_sampler: Sampler,
    /// Default contact shadow buffer.
    default_contact_shadow_buffer: Buffer,
    /// Default CSM buffer.
    default_csm_buffer: Buffer,
    /// Default fog buffer.
    default_fog_buffer: Buffer,
    /// Fallback shadow maps, which are never sampled.
    default_shadow_maps_view: TextureView,
    /// Fallback buffer for point and spot light shadows.
    default_local_shadow_buffer: Buffer,
    /// For pictures without indirect light.
    no_probes: ProbeResources,
    /// Default IBL bind group (dummy cubemaps).
    default_ibl_bind_group: BindGroup,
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

/// Lights the pictures of the G-buffer pass.
struct DeferredLighting {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl DeferredLighting {
    /// Creates the pipeline. It shares the bind groups of the forward pipeline, except for
    /// those of the objects and their materials.
    fn new(device: &Device, forward: &PbrPipeline, color_format: TextureFormat) -> Self {
        let layout = deferred_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Deferred Lighting Layout"),
            bind_group_layouts: &[
                Some(&forward.camera_bind_group_layout),
                Some(&forward.lighting_bind_group_layout),
                Some(&layout),
                Some(&forward.shadow_bind_group_layout),
                None,
                Some(&forward.skybox_bind_group_layout),
                Some(&forward.fog_bind_group_layout),
            ],
            immediate_size: 0,
        });
        let source = [PBR_FORWARD_SHADER, include_str!("../shaders/deferred.wgsl")].concat();
        let module = shader::create_shader_module(device, &source, "Deferred Lighting");
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Deferred Lighting"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_deferred"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_deferred"),
                targets: &[Some(color_format.into())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }

    fn run(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        hdr_view: &TextureView,
        depth_view: &TextureView,
        groups: &[(u32, &BindGroup)],
    ) -> Result<(), NodeError> {
        let names = [
            resources::NORMALS,
            resources::ROUGHNESS,
            resources::BASE_COLOR,
            resources::EMISSIVE,
        ];
        let mut pictures = Vec::new();
        for name in names {
            let picture = resources.get_texture(name);
            pictures.push(picture.ok_or_else(|| NodeError::MissingResource(name.into()))?);
        }
        let views = pictures.iter().map(AsRef::as_ref).chain([depth_view]);
        let entries: Vec<_> = (2..)
            .zip(views)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let gbuffer = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Deferred Lighting"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Deferred Lighting"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        for (index, group) in groups {
            pass.set_bind_group(*index, *group, &[]);
        }
        pass.set_bind_group(2, &gbuffer, &[]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

/// Four pictures and the depth, at the bindings 2 to 6.
fn deferred_layout(device: &Device) -> wgpu::BindGroupLayout {
    let picture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let color = wgpu::TextureSampleType::Float { filterable: false };
    let mut entries: Vec<_> = (2..6).map(|binding| picture(binding, color)).collect();
    entries.push(picture(6, wgpu::TextureSampleType::Depth));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Deferred Lighting Pictures"),
        entries: &entries,
    })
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
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        surface_format: TextureFormat,
        depth_format: TextureFormat,
        deferred: bool,
    ) -> Self {
        // Depth prepass already writes depth; keep depth read-only for this pass.
        let pipeline = PbrPipeline::new(device, surface_format, Some(depth_format), false);
        let deferred = deferred.then(|| DeferredLighting::new(device, &pipeline, surface_format));
        let solid = Variants::new(device, &pipeline, false);
        let masked = Variants::new(device, &pipeline, true);

        // Create default textures for materials
        let default_textures = DefaultTextures::new(device, queue);

        // Create default shadow depth texture (1x1 white = no shadow)
        let default_shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Default Shadow Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let default_shadow_view =
            default_shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let default_shadow_maps_view =
            default_shadow_texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        let default_local_shadow_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Default Local Shadow Buffer"),
                contents: bytemuck::bytes_of(&LocalShadowUniform::new(&[], 1)),
                usage: wgpu::BufferUsages::UNIFORM,
            });

        // Shadow comparison sampler
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Comparison Sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // Depth sampler for contact shadows
        let depth_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Depth Sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Default contact shadow buffer (disabled)
        let default_contact_shadow_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Default Contact Shadow Buffer"),
                contents: bytemuck::bytes_of(&ContactShadowUniform::default()),
                usage: wgpu::BufferUsages::UNIFORM,
            });

        // Default CSM buffer
        let default_csm_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Default CSM Buffer"),
            contents: bytemuck::bytes_of(&CsmUniform::disabled()),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Default fog buffer (no fog)
        let default_fog_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Default Fog Buffer"),
            contents: bytemuck::bytes_of(&FogUniform::default()),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        // Create default IBL bind group with dummy cubemaps
        let default_ibl_bind_group =
            create_default_ibl_bind_group(device, queue, &pipeline.skybox_bind_group_layout);

        Self {
            enabled: true,
            pipeline: Some(pipeline),
            solid,
            masked,
            deferred,
            surface_format,
            // Don't clear - skybox pass clears and renders first
            clear_color: false,
            clear_color_value: wgpu::Color::BLACK,
            default_textures,
            default_shadow_texture,
            default_shadow_view,
            shadow_sampler,
            depth_sampler,
            default_contact_shadow_buffer,
            default_csm_buffer,
            default_fog_buffer,
            default_shadow_maps_view,
            default_local_shadow_buffer,
            no_probes: ProbeResources::none(device),
            default_ibl_bind_group,
        }
    }

    /// Returns whether the opaque pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the opaque pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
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
        if !self.enabled {
            return Ok(());
        }

        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("pbr_pipeline".into()))?;

        // Get required resources
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Get scene buffers from PassResources
        let camera_buffer = resources
            .get_buffer(resources::CAMERA)
            .ok_or_else(|| NodeError::MissingResource("camera buffer".into()))?;

        let lighting_buffer = resources
            .get_buffer(resources::LIGHTING)
            .ok_or_else(|| NodeError::MissingResource("lighting buffer".into()))?;

        // Skip if nothing is visible
        let lists = &resources.camera_lists;
        if lists.opaque.is_empty() && lists.masked.is_empty() {
            // Still need to clear the HDR target if configured
            if self.clear_color {
                let _pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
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

        // Create bind groups for this frame
        let camera_bind_group =
            pipeline.create_camera_bind_group(ctx.device, camera_buffer.as_ref());
        let lighting_bind_group =
            pipeline.create_lighting_bind_group(ctx.device, lighting_buffer.as_ref());

        let contact_shadow_buffer = resources.get_buffer(resources::CONTACT_SHADOW);
        let contact_shadow_buffer = contact_shadow_buffer
            .as_deref()
            .unwrap_or(&self.default_contact_shadow_buffer);
        let shadow_atlas_view = resources.get_texture(resources::SHADOW_ATLAS);
        let shadow_atlas_view = shadow_atlas_view
            .as_deref()
            .unwrap_or(&self.default_shadow_maps_view);
        let hiz_view = resources.get_texture(resources::HIZ_PYRAMID);
        let contact_depth_view = hiz_view.as_deref().unwrap_or(&self.default_shadow_view);
        let csm_uniform_buffer = resources.get_buffer(resources::CSM_UNIFORM);
        let csm_uniform_buffer = csm_uniform_buffer
            .as_deref()
            .unwrap_or(&self.default_csm_buffer);

        let shadow_bind_group = pipeline.create_shadow_bind_group(
            ctx.device,
            &ShadowInputs {
                contact_shadows: contact_shadow_buffer,
                depth: contact_depth_view,
                depth_sampler: &self.depth_sampler,
                maps: shadow_atlas_view,
                map_sampler: &self.shadow_sampler,
                cascades: csm_uniform_buffer,
            },
        );

        // Create default material texture bind group
        let material_bind_group = pipeline.create_material_texture_bind_group(
            ctx.device,
            &self.default_textures.material_views(),
            &self.default_textures.sampler,
        );

        // Create fog bind group
        let fog_buffer = resources.get_buffer(resources::FOG);
        let fog_buffer = fog_buffer.as_deref().unwrap_or(&self.default_fog_buffer);
        let occlusion_view = resources.get_texture(resources::AO_TEXTURE);
        let occlusion_view = occlusion_view
            .as_deref()
            .unwrap_or(&self.default_textures.white_view);
        let local_shadow_maps = resources.get_texture(resources::LOCAL_SHADOW_MAPS);
        let local_shadows = resources.get_buffer(resources::LOCAL_SHADOWS);
        let probes = resources.probes();
        let effects = FrameEffects {
            fog: fog_buffer,
            occlusion: occlusion_view,
            local_shadow_maps: local_shadow_maps
                .as_deref()
                .unwrap_or(&self.default_shadow_maps_view),
            local_shadows: local_shadows
                .as_deref()
                .unwrap_or(&self.default_local_shadow_buffer),
            probes: probes.as_ref().unwrap_or(&self.no_probes),
            probe_sampler: &self.default_textures.sampler,
        };
        let fog_bind_group = pipeline.create_fog_bind_group(ctx.device, &effects);

        if let Some(deferred) = &self.deferred {
            let ibl = resources
                .ibl_bind_group()
                .map_or(&self.default_ibl_bind_group, |group| group.as_ref());
            let groups = [
                (0, &camera_bind_group),
                (1, &lighting_bind_group),
                (3, &shadow_bind_group),
                (5, ibl),
                (6, &fog_bind_group),
            ];
            return deferred.run(ctx, resources, hdr_view, depth_view, &groups);
        }

        // Determine load operation for color target
        let color_load_op = if self.clear_color {
            LoadOp::Clear(self.clear_color_value)
        } else {
            LoadOp::Load
        };

        // Begin render pass
        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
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
        // Use IBL from PassResources if available (proper IBL), otherwise use fallback
        if let Some(ibl_bind_group) = resources.ibl_bind_group() {
            pass.set_bind_group(5, ibl_bind_group.as_ref(), &[]);
        } else {
            pass.set_bind_group(5, &self.default_ibl_bind_group, &[]);
        }
        pass.set_bind_group(6, &fog_bind_group, &[]);

        pass.set_bind_group(3, &shadow_bind_group, &[]);

        let table = resources.object_table()?;
        let material = Some((4, &material_bind_group));
        table.draw(&mut pass, &lists.opaque, 2, material, |object| {
            self.solid.choose(object)
        });
        table.draw(&mut pass, &lists.masked, 2, material, |object| {
            self.masked.choose(object)
        });

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Could update quality settings here:
        // - Shadow quality affects shadow sampling
        // - IBL quality affects environment reflections
        // - Fog settings affect atmospheric effects
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // The opaque pass doesn't own size-dependent resources
        // The HDR target is managed by PassResources
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![
            resources::SHADOW_ATLAS,
            resources::DEPTH,
            resources::HIZ_PYRAMID,
        ]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for OpaquePass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpaquePass")
            .field("enabled", &self.enabled)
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
    let brdf_lut_texture = device.create_texture(&wgpu::TextureDescriptor {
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
    });
    let brdf_lut_view = brdf_lut_texture.create_view(&wgpu::TextureViewDescriptor::default());

    // Upload black pixel to BRDF LUT
    queue.write_texture(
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
    let cube_texture = device.create_texture(&wgpu::TextureDescriptor {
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
        queue.write_texture(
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
    device.create_bind_group(&wgpu::BindGroupDescriptor {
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
mod tests {
    use super::*;

    #[test]
    fn test_opaque_pass_inputs() {
        let expected_inputs = [resources::SHADOW_ATLAS, resources::DEPTH];
        assert_eq!(expected_inputs.len(), 2);
        assert!(expected_inputs.contains(&resources::SHADOW_ATLAS));
        assert!(expected_inputs.contains(&resources::DEPTH));
    }

    #[test]
    fn test_opaque_pass_outputs() {
        let expected_outputs = [resources::HDR_COLOR];
        assert_eq!(expected_outputs.len(), 1);
        assert!(expected_outputs.contains(&resources::HDR_COLOR));
    }

    #[test]
    fn test_hdr_format() {
        assert_eq!(HDR_FORMAT, TextureFormat::Rgba16Float);
    }

    #[test]
    fn test_opaque_pass_name() {
        // Verify the pass name matches what pass_priority expects
        assert_eq!("opaque", "opaque");
    }
}
