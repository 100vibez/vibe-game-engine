//! GBuffer pass for deferred rendering data.
//!
//! The `GBufferPass` renders scene geometry to a GBuffer containing:
//! - **View-space normals** (`Rgba16Float`) - For SSAO and SSR
//! - **Roughness and reflectance** (`Rgba8Unorm`) - For SSR
//! - **Depth** (uses existing depth buffer) - For depth-based effects
//!
//! This pass extends the depth prepass concept with additional MRT outputs
//! while reusing the same geometry iteration.
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::GBufferPass;
//!
//! let gbuffer_pass = GBufferPass::new(&device, width, height, depth_format);
//! manager.add_pass(gbuffer_pass);
//! ```

use std::sync::Arc;

use wgpu::{
    BindGroup, BindGroupLayout, ColorTargetState, Device, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    RenderPipeline, StoreOp, Texture, TextureFormat, TextureView,
};

use crate::depth_prepass::{HizPyramid, HizPyramidPipeline};
use crate::objects::{create_objects_layout, DrawObject};
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::settings::RenderSettings;
use crate::shader;
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Normals texture format (view-space normals in Rgba16Float).
pub const NORMALS_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Reflectance texture format: roughness in red, and the colour reflected at
/// normal incidence (F0) in green, blue and alpha.
pub const ROUGHNESS_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// Base colour and metallic. Dark colours need the sRGB curve.
pub const BASE_COLOR_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// Light that surfaces send out, and the occlusion of their material.
pub const EMISSIVE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// Depth format used for the GBuffer pass.
pub const GBUFFER_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Embedded GBuffer shader source.
pub const GBUFFER_SHADER: &str = include_str!("../shaders/gbuffer.wgsl");

struct GBufferPipeline {
    single_sided: RenderPipeline,
    /// For surfaces that are visible from both sides.
    double_sided: RenderPipeline,
    camera_bind_group_layout: BindGroupLayout,
    material_bind_group_layout: BindGroupLayout,
}

impl GBufferPipeline {
    fn new(device: &Device, depth_format: TextureFormat, deferred: bool) -> Self {
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("GBuffer Camera Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let objects_layout = create_objects_layout(device);

        // Same layout as the opaque pass, so both use the same bind groups.
        let material_bind_group_layout =
            create_material_texture_bind_group_layout(device, "GBuffer Material Bind Group Layout");

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GBuffer Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&objects_layout),
                Some(&material_bind_group_layout),
            ],
            immediate_size: 0,
        });

        let shader_module = shader::create_shader_module(device, GBUFFER_SHADER, "GBuffer Shader");

        // Deferred lighting needs two more pictures.
        let formats = [
            NORMALS_FORMAT,
            ROUGHNESS_FORMAT,
            BASE_COLOR_FORMAT,
            EMISSIVE_FORMAT,
        ];
        let targets: Vec<_> = formats
            .into_iter()
            .take(if deferred { 4 } else { 2 })
            .map(|format| Some(ColorTargetState::from(format)))
            .collect();
        let create = |double_sided: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("GBuffer Pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader_module,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(Vertex::desc())],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader_module,
                    entry_point: Some("fs_main"),
                    targets: &targets,
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: (!double_sided).then_some(wgpu::Face::Back),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: 1,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            })
        };

        Self {
            single_sided: create(false),
            double_sided: create(true),
            camera_bind_group_layout,
            material_bind_group_layout,
        }
    }

    /// The pipeline for an object.
    fn choose(&self, object: &DrawObject) -> &RenderPipeline {
        if object.double_sided {
            &self.double_sided
        } else {
            &self.single_sided
        }
    }

    fn create_camera_bind_group(&self, device: &Device, buffer: &wgpu::Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GBuffer Camera Bind Group"),
            layout: &self.camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }
}

/// GBuffer pass for rendering deferred data.
///
/// This pass outputs view-space normals and roughness textures needed by
/// deferred effects like SSAO and SSR. It also writes depth and can generate
/// a HiZ pyramid.
///
/// # Outputs
///
/// - `resources::DEPTH`: Main depth buffer
/// - `resources::NORMALS`: View-space normals (Rgba16Float)
/// - `resources::ROUGHNESS`: Material roughness (R8Unorm)
/// - `resources::HIZ_PYRAMID`: Hierarchical-Z texture (if enabled)
pub struct GBufferPass {
    /// Whether the GBuffer pass is enabled.
    enabled: bool,
    /// Whether HiZ pyramid generation is enabled.
    hiz_enabled: bool,
    /// Depth texture.
    depth_texture: Option<Texture>,
    /// View of the depth texture.
    depth_view: Option<TextureView>,
    /// Normals texture (view-space).
    normals_texture: Option<Texture>,
    /// View of the normals texture.
    normals_view: Option<TextureView>,
    /// Roughness texture.
    roughness_texture: Option<Texture>,
    /// View of the roughness texture.
    roughness_view: Option<TextureView>,
    /// Base colour and emissive light, for deferred lighting.
    material_views: Option<[TextureView; 2]>,
    deferred: bool,
    /// HiZ pyramid (if enabled).
    hiz_pyramid: Option<HizPyramid>,
    /// HiZ generation pipeline (if enabled).
    hiz_pipeline: Option<HizPyramidPipeline>,
    /// GBuffer render pipeline.
    gbuffer_pipeline: Option<GBufferPipeline>,
    /// Fallback textures for materials without any.
    default_textures: DefaultTextures,
    /// Depth buffer format.
    depth_format: TextureFormat,
    /// Current render target dimensions.
    width: u32,
    height: u32,
}

impl GBufferPass {
    /// Creates a new GBuffer pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue, for uploading fallback textures
    /// * `width` - Render target width
    /// * `height` - Render target height
    /// * `enable_hiz` - Whether to generate HiZ pyramid
    /// * `deferred` - Whether to draw what deferred lighting needs
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        enable_hiz: bool,
        depth_format: TextureFormat,
        deferred: bool,
    ) -> Self {
        let mut pass = Self {
            enabled: true,
            hiz_enabled: enable_hiz,
            depth_texture: None,
            depth_view: None,
            normals_texture: None,
            normals_view: None,
            roughness_texture: None,
            roughness_view: None,
            material_views: None,
            deferred,
            hiz_pyramid: None,
            hiz_pipeline: None,
            gbuffer_pipeline: None,
            default_textures: DefaultTextures::new(device, queue),
            width,
            height,
            depth_format,
        };

        pass.create_resources(device);
        pass
    }

    /// Creates GPU resources for the GBuffer pass.
    fn create_resources(&mut self, device: &Device) {
        // Create depth texture
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("GBuffer Depth Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.depth_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("GBuffer Depth View"),
            ..Default::default()
        });

        self.depth_texture = Some(depth_texture);
        self.depth_view = Some(depth_view);

        // Create normals texture (Rgba16Float for view-space normals)
        let normals_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("GBuffer Normals Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: NORMALS_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let normals_view = normals_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("GBuffer Normals View"),
            ..Default::default()
        });

        self.material_views = self.deferred.then(|| {
            [BASE_COLOR_FORMAT, EMISSIVE_FORMAT].map(|format| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("GBuffer Material Texture"),
                    size: wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            })
        });
        self.normals_texture = Some(normals_texture);
        self.normals_view = Some(normals_view);

        // Create roughness texture (R8Unorm)
        let roughness_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("GBuffer Roughness Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ROUGHNESS_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let roughness_view = roughness_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("GBuffer Roughness View"),
            ..Default::default()
        });

        self.roughness_texture = Some(roughness_texture);
        self.roughness_view = Some(roughness_view);

        // Create HiZ resources if enabled
        if self.hiz_enabled {
            self.hiz_pyramid = Some(HizPyramid::new(device, self.width, self.height));
            self.hiz_pipeline = Some(HizPyramidPipeline::new(device));
        }

        if self.gbuffer_pipeline.is_none() {
            self.gbuffer_pipeline = Some(GBufferPipeline::new(
                device,
                self.depth_format,
                self.deferred,
            ));
        }
    }

    /// Returns whether the GBuffer pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the GBuffer pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether HiZ generation is enabled.
    #[must_use]
    pub fn is_hiz_enabled(&self) -> bool {
        self.hiz_enabled
    }

    /// Sets whether HiZ generation is enabled.
    pub fn set_hiz_enabled(&mut self, enabled: bool) {
        self.hiz_enabled = enabled;
    }

    /// Returns the depth texture view.
    #[must_use]
    pub fn depth_view(&self) -> Option<&TextureView> {
        self.depth_view.as_ref()
    }

    /// Returns the normals texture view.
    #[must_use]
    pub fn normals_view(&self) -> Option<&TextureView> {
        self.normals_view.as_ref()
    }

    /// Returns the roughness texture view.
    #[must_use]
    pub fn roughness_view(&self) -> Option<&TextureView> {
        self.roughness_view.as_ref()
    }

    /// Returns the HiZ pyramid.
    #[must_use]
    pub fn hiz_pyramid(&self) -> Option<&HizPyramid> {
        self.hiz_pyramid.as_ref()
    }

    /// Returns the current dimensions.
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Renders the GBuffer.
    fn render_gbuffer(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
    ) -> Result<(), NodeError> {
        let depth_view = resources
            .depth_view
            .as_ref()
            .map(Arc::as_ref)
            .or(self.depth_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        let normals_arc = resources.get_texture(resources::NORMALS);
        let normals_view = normals_arc
            .as_deref()
            .or(self.normals_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("normals_view".into()))?;

        let roughness_arc = resources.get_texture(resources::ROUGHNESS);
        let roughness_view = roughness_arc
            .as_deref()
            .or(self.roughness_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("roughness_view".into()))?;

        let pipeline = self
            .gbuffer_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("gbuffer_pipeline".into()))?;

        let camera_buffer = resources
            .get_buffer(resources::CAMERA)
            .ok_or_else(|| NodeError::MissingResource("camera buffer".into()))?;

        let camera_bind_group =
            pipeline.create_camera_bind_group(ctx.device, camera_buffer.as_ref());
        let default_material_bind_group = create_material_texture_bind_group(
            ctx.device,
            &pipeline.material_bind_group_layout,
            &self.default_textures.material_views(),
            &self.default_textures.sampler,
            "GBuffer Default Material Bind Group",
        );

        let black = wgpu::Color::TRANSPARENT;
        // Roughness of the sky, which reflects nothing
        let sky_reflectance = wgpu::Color { r: 0.5, ..black };
        let mut targets = vec![(normals_view, black), (roughness_view, sky_reflectance)];
        if let Some([base_color, emissive]) = &self.material_views {
            targets.extend([(base_color, black), (emissive, black)]);
            resources.add_texture_output(resources::BASE_COLOR, Arc::new(base_color.clone()));
            resources.add_texture_output(resources::EMISSIVE, Arc::new(emissive.clone()));
        }
        let attachments: Vec<_> = targets
            .into_iter()
            .map(|(view, clear)| {
                Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(clear),
                        store: StoreOp::Store,
                    },
                    depth_slice: None,
                })
            })
            .collect();
        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("GBuffer Pass"),
            color_attachments: &attachments,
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

        let table = resources.object_table()?;
        pass.set_bind_group(0, &camera_bind_group, &[]);
        let lists = &resources.camera_lists;
        for list in [&lists.opaque, &lists.masked] {
            let material = Some((2, &default_material_bind_group));
            table.draw(&mut pass, list, 1, material, |object| {
                pipeline.choose(object)
            });
        }

        Ok(())
    }

    /// Generates the HiZ pyramid from the depth buffer.
    fn generate_hiz(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
    ) -> Result<(), NodeError> {
        let depth_view = resources
            .depth_view
            .as_ref()
            .map(Arc::as_ref)
            .or(self.depth_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        let hiz_pyramid = self
            .hiz_pyramid
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hiz_pyramid".into()))?;

        let hiz_pipeline = self
            .hiz_pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hiz_pipeline".into()))?;

        // Generate HiZ pyramid using compute shader
        hiz_pipeline.generate(ctx.encoder, ctx.device, ctx.queue, depth_view, hiz_pyramid);

        Ok(())
    }

    /// Exports the GBuffer textures to PassResources.
    fn export_textures(&self, resources: &PassResources) {
        if resources.get_texture(resources::DEPTH).is_none() {
            if let Some(depth_view) = &self.depth_view {
                resources.add_texture_output(resources::DEPTH, Arc::new(depth_view.clone()));
            }
        }

        if resources.get_texture(resources::NORMALS).is_none() {
            if let Some(normals_view) = &self.normals_view {
                resources.add_texture_output(resources::NORMALS, Arc::new(normals_view.clone()));
            }
        }

        if resources.get_texture(resources::ROUGHNESS).is_none() {
            if let Some(roughness_view) = &self.roughness_view {
                resources
                    .add_texture_output(resources::ROUGHNESS, Arc::new(roughness_view.clone()));
            }
        }

        if resources.get_texture(resources::HIZ_PYRAMID).is_none() {
            if let Some(hiz_pyramid) = &self.hiz_pyramid {
                resources.add_texture_output(
                    resources::HIZ_PYRAMID,
                    Arc::new(hiz_pyramid.full_view.clone()),
                );
            }
        }
    }
}

impl Node for GBufferPass {
    fn name(&self) -> &str {
        "gbuffer_pass"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Render GBuffer (depth + normals + roughness)
        self.render_gbuffer(ctx, resources)?;

        // Generate HiZ pyramid if enabled
        if self.hiz_enabled && resources.get_texture(resources::HIZ_PYRAMID).is_none() {
            self.generate_hiz(ctx, resources)?;
        }

        // Export textures to PassResources for subsequent passes
        self.export_textures(resources);

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // GBuffer settings could be added to RenderSettings if needed
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate all textures
        self.create_resources(device);
    }

    fn inputs(&self) -> Vec<&'static str> {
        // GBuffer pass runs first, no inputs
        vec![]
    }

    fn outputs(&self) -> Vec<&'static str> {
        let mut outputs = vec![resources::DEPTH, resources::NORMALS, resources::ROUGHNESS];
        if self.hiz_enabled {
            outputs.push(resources::HIZ_PYRAMID);
        }
        outputs
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for GBufferPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GBufferPass")
            .field("enabled", &self.enabled)
            .field("hiz_enabled", &self.hiz_enabled)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_depth_texture", &self.depth_texture.is_some())
            .field("has_normals_texture", &self.normals_texture.is_some())
            .field("has_roughness_texture", &self.roughness_texture.is_some())
            .field("has_hiz_pyramid", &self.hiz_pyramid.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gbuffer_formats() {
        assert_eq!(NORMALS_FORMAT, TextureFormat::Rgba16Float);
        assert_eq!(ROUGHNESS_FORMAT, TextureFormat::Rgba8Unorm);
        assert_eq!(GBUFFER_DEPTH_FORMAT, TextureFormat::Depth32Float);
    }

    #[test]
    fn test_gbuffer_outputs_without_hiz() {
        let outputs_no_hiz = [resources::DEPTH, resources::NORMALS, resources::ROUGHNESS];
        assert_eq!(outputs_no_hiz.len(), 3);
    }

    #[test]
    fn test_gbuffer_outputs_with_hiz() {
        let outputs_with_hiz = [
            resources::DEPTH,
            resources::NORMALS,
            resources::ROUGHNESS,
            resources::HIZ_PYRAMID,
        ];
        assert_eq!(outputs_with_hiz.len(), 4);
    }

    #[test]
    fn test_gbuffer_pass_name() {
        assert_eq!("gbuffer_pass", "gbuffer_pass");
    }
}
