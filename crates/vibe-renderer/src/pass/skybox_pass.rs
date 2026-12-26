//! Draws the sky behind everything, through the fog of the scene (ADR-0129).

use std::sync::{Arc, OnceLock};

use wgpu::{
    BindGroupLayout, Device, PipelineLayout, RenderPipeline, ShaderModule, TextureFormat,
    TextureViewDimension,
};

use crate::pipeline_builder::Unmade;
use crate::shader;

use super::lit_air_pass::{lit_air_entries, LitAirOutput};
use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass};

/// Clears the HDR image and draws the sky where no object is.
pub struct SkyboxPass {
    pipeline: RenderPipeline,
    /// The same through the fog, made in the first frame with fog (`fs_fogged`). A frame
    /// without fog draws exactly as before the fog lit the sky (REQ-RND-077, criterion 6).
    fogged: Arc<OnceLock<RenderPipeline>>,
    layout: BindGroupLayout,
    pipeline_layout: PipelineLayout,
    module: ShaderModule,
    formats: (TextureFormat, TextureFormat),
    /// Whether the shader reads the light in the air.
    lit_air: bool,
}

impl SkyboxPass {
    /// Creates the pass for an image and a depth buffer. With `lit_air`, the light in the air is
    /// seen before the sky.
    #[must_use]
    pub fn new(
        device: &Device,
        format: TextureFormat,
        depth_format: TextureFormat,
        lit_air: bool,
    ) -> Self {
        let layout = create_layout(device, lit_air);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Skybox"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let mut parts = vec![
            shader_file!("sky_table.wgsl"),
            shader_file!("fog.wgsl"),
            shader_file!("sun_disc.wgsl"),
            shader_file!("skybox.wgsl"),
        ];
        if lit_air {
            parts.extend([
                shader_file!("lit_air_sky.wgsl"),
                shader_file!("lit_air_lookup.wgsl"),
                shader_file!("lit_air_places.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("lit_air_none.wgsl"));
        }
        let source = parts.concat();
        let module = shader::create_shader_module(device, &source, "Skybox");
        let formats = (format, depth_format);
        let pipeline = sky_pipeline(device, (&pipeline_layout, &module), "fs_main", formats);
        Self {
            pipeline,
            fogged: Arc::default(),
            layout,
            pipeline_layout,
            module,
            formats,
            lit_air,
        }
    }

    /// The pipeline for a frame with fog or without.
    fn pipeline(&self, device: &Device, fog: bool) -> &RenderPipeline {
        if !fog {
            return &self.pipeline;
        }
        self.fogged.get_or_init(|| {
            let shader = (&self.pipeline_layout, &self.module);
            sky_pipeline(device, shader, "fs_fogged", self.formats)
        })
    }
}

/// The pipeline that draws the sky with the fragment entry point `entry`, into an image and
/// a depth buffer of `formats`.
fn sky_pipeline(
    device: &Device,
    (layout, module): (&PipelineLayout, &ShaderModule),
    entry: &str,
    (format, depth_format): (TextureFormat, TextureFormat),
) -> RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Skybox"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            targets: &[Some(format.into())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// The layout of the bindings: the view (0), the sky (1), its sampler (2), its table (3), the
/// fog (4) and the light of the sky on matt surfaces (5); with `lit_air` the light in the air
/// (6 to 8).
fn create_layout(device: &Device, lit_air: bool) -> BindGroupLayout {
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let types = [
        uniform,
        texture(TextureViewDimension::Cube),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        texture(TextureViewDimension::D2),
        uniform,
        texture(TextureViewDimension::Cube),
    ];
    let lit_air = lit_air.then(|| lit_air_entries(6));
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .chain(lit_air.into_iter().flatten())
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Skybox"),
        entries: &entries,
    })
}

fn missing(name: &str) -> NodeError {
    NodeError::MissingResource(name.into())
}

impl SkyboxPass {
    /// The bindings of the frame: the view, the sky, its table, the fog and the light of the
    /// sky on matt surfaces.
    fn group(
        &self,
        ctx: &mut NodeContext<'_>,
        res: &PassResources,
    ) -> Result<wgpu::BindGroup, NodeError> {
        let camera = &res.view()?.sky;
        let sky = res.sky_view.as_ref().ok_or_else(|| missing("sky_view"))?;
        let table = res.sky_table.as_ref().ok_or_else(|| missing("sky_table"))?;
        let matt = res.sky_matt.as_ref().ok_or_else(|| missing("sky_matt"))?;
        let fog = &res.scene()?.fog;
        let sampler = res.ibl_prefilter_sampler.as_ref();
        let sampler = sampler.ok_or_else(|| missing("ibl_prefilter_sampler"))?;
        let view = |view| wgpu::BindingResource::TextureView(view);
        let lit_air = res.outputs.borrow().lit_air.clone();
        let lit_air = lit_air.filter(|_| self.lit_air);
        let resources = [
            camera.as_entire_binding(),
            view(sky),
            wgpu::BindingResource::Sampler(sampler),
            view(table),
            fog.as_entire_binding(),
            view(matt),
        ];
        let entries: Vec<_> = (0..)
            .zip(
                resources
                    .into_iter()
                    .chain(lit_air.iter().flat_map(LitAirOutput::bindings)),
            )
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        Ok(ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Skybox"),
            layout: &self.layout,
            entries: &entries,
        }))
    }
}

/// Whether the sky is drawn through fog.
fn has_fog(res: &PassResources) -> Result<bool, NodeError> {
    Ok(res.scene()?.fog_enabled)
}

impl Node for SkyboxPass {
    fn name(&self) -> &str {
        "skybox"
    }

    fn unmade(&self, res: &PassResources) -> Option<Unmade> {
        if self.fogged.get().is_some() || !has_fog(res).ok()? {
            return None;
        }
        let (kept, formats) = (Arc::clone(&self.fogged), self.formats);
        let (layout, module) = (self.pipeline_layout.clone(), self.module.clone());
        Some(Unmade::new("fog", move |gpu| {
            let shader = (&layout, &module);
            kept.get_or_init(|| sky_pipeline(gpu.device, shader, "fs_fogged", formats));
        }))
    }

    fn run(&self, ctx: &mut NodeContext<'_>, res: &PassResources) -> Result<(), NodeError> {
        let hdr = res
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| missing("hdr_view"))?;
        let depth = res.targets.depth.as_ref();
        let depth = depth.ok_or_else(|| missing("depth_view"))?;
        let group = self.group(ctx, res)?;
        let fog = has_fog(res)?;
        let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Skybox"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: hdr,
                resolve_target: None,
                // The first pass that writes to the image.
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(self.pipeline(ctx.device, fog));
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
        Ok(())
    }
}
