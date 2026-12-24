//! Draws the texts in the 3D world, and how they moved since the frame before.
//!
//! After transparent objects, sorted from back to front. A frame without a text draws nothing.

use std::sync::Mutex;

mod depth;

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, Device, Queue, RenderPipeline, Sampler, ShaderStages};

use super::kept_bind_groups::KeptBindGroups;
use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;
use super::surface_inputs::{surface_groups, SurfaceLayouts, SurfaceSamplers};
use super::MOTION_VECTORS_FORMAT;
use crate::pbr::{
    camera_bind_group, create_camera_bind_group_layout, create_fog_bind_group_layout,
    create_ibl_bind_group_layout, create_lighting_bind_group_layout,
    create_shadow_bind_group_layout, lighting_bind_group, SurfaceEntry, SurfaceShader,
};
use crate::shader;
use crate::text::{WorldTextFrame, WORLD_GLYPH_LAYOUT};
use crate::work::{CountedDevice, CountedPass};

/// What the pass is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldTextSettings {
    /// The versions of the slots that its shader contains.
    pub shader: SurfaceShader,
    /// Whether the frame has motion vectors, which temporal anti-aliasing reads.
    pub draws_motion: bool,
    /// Whether the texts write how far they are after they are drawn, for the lens.
    pub draws_depth: bool,
    /// The format of the depth of solid objects.
    pub depth_format: wgpu::TextureFormat,
}

/// The views of a frame as the shader reads them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Views {
    now: [[f32; 4]; 4],
    before: [[f32; 4]; 4],
    picture: [f32; 4],
    focus: [f32; 4],
}

/// The layouts of the bind groups of the pass. Group 4, the textures of materials, is empty.
struct Layouts {
    camera: BindGroupLayout,
    lighting: BindGroupLayout,
    text: BindGroupLayout,
    shadows: BindGroupLayout,
    sky: BindGroupLayout,
    effects: BindGroupLayout,
}

/// Blends the texts of the world into the light of the scene, where no solid object hides them.
///
/// A text is also drawn into the motion vectors, if the frame has them: it is not in the depth
/// that they are computed from, so temporal anti-aliasing would mix it with what was at the
/// same place of the screen before.
pub struct WorldTextPass {
    settings: WorldTextSettings,
    layouts: Layouts,
    lit: RenderPipeline,
    shining: RenderPipeline,
    depth: Option<[RenderPipeline; 2]>,
    views: Mutex<KeptUniform>,
    shadow_sampler: Sampler,
    linear_sampler: Sampler,
}

impl WorldTextPass {
    /// Creates the pass.
    #[must_use]
    pub fn new(device: &Device, settings: WorldTextSettings) -> Self {
        let shader = settings.shader;
        let layouts = Layouts {
            camera: create_camera_bind_group_layout(device, "World Text Camera"),
            lighting: create_lighting_bind_group_layout(device, "World Text Lighting"),
            text: text_layout(device),
            shadows: create_shadow_bind_group_layout(device, "World Text Shadows", shader),
            sky: create_ibl_bind_group_layout(device),
            effects: create_fog_bind_group_layout(device, "World Text Effects", shader),
        };
        let [lit, shining] = pipelines(device, settings, &layouts);
        let depth = settings
            .draws_depth
            .then(|| depth::pipelines(device, settings, &layouts));
        let sampler = |label, compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                compare,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let views = KeptUniform::new(device, "World Text Views", std::mem::size_of::<Views>());
        Self {
            settings,
            layouts,
            lit,
            shining,
            depth,
            views: Mutex::new(views),
            shadow_sampler: sampler("World Text Shadows", Some(wgpu::CompareFunction::LessEqual)),
            linear_sampler: sampler("World Text", None),
        }
    }

    /// The bind groups of a frame, each with its number. They are asked for also when there is
    /// nothing to draw, so that a text that comes and goes makes none.
    fn groups(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        texts: &WorldTextFrame,
    ) -> Result<[(u32, wgpu::BindGroup); 6], NodeError> {
        let (kept, layouts) = (&mut *ctx.bind_groups, &self.layouts);
        let camera = &resources.view()?.camera;
        let light = resources.light_buffers()?;
        let surface_layouts = SurfaceLayouts {
            shadows: &layouts.shadows,
            effects: &layouts.effects,
        };
        let samplers = SurfaceSamplers {
            shadow: &self.shadow_sampler,
            probes: &self.linear_sampler,
        };
        let shader = self.settings.shader;
        let [shadows, effects] =
            surface_groups(kept, shader, &surface_layouts, &samplers, resources)?;
        let sky = resources.ibl_bind_group().ok_or_else(|| missing("sky"))?;
        let label = "World Text";
        Ok([
            (0, camera_bind_group(kept, &layouts.camera, camera, label)),
            (
                1,
                lighting_bind_group(kept, &layouts.lighting, &light, label),
            ),
            (2, self.text_group((kept, ctx.queue), resources, texts)),
            (3, shadows),
            (5, wgpu::BindGroup::clone(sky)),
            (6, effects),
        ])
    }

    /// Writes the views of the frame, and binds them with the texts (group 2).
    fn text_group(
        &self,
        (kept, queue): (&mut KeptBindGroups, &Queue),
        resources: &PassResources,
        texts: &WorldTextFrame,
    ) -> wgpu::BindGroup {
        let now = resources.camera_projection_unjittered * resources.camera_view;
        let motion = if self.settings.draws_motion { 1.0 } else { 0.0 };
        let (width, height) = resources.target_size;
        let plain = if resources
            .settings
            .config
            .debug
            .mode
            .is_some_and(|mode| mode.material())
        {
            1.0
        } else {
            0.0
        };
        let values = Views {
            now: now.to_cols_array_2d(),
            before: resources.prev_view_proj.to_cols_array_2d(),
            picture: [width as f32, height as f32, motion, plain],
            focus: [depth::of_focus(resources), 0.0, 0.0, 0.0],
        };
        let mut views = self.views.lock().expect("views lock poisoned");
        views.write(queue, bytemuck::bytes_of(&values));
        let bindings = [
            views.buffer().as_entire_binding(),
            texts.places.as_entire_binding(),
            wgpu::BindingResource::TextureView(&texts.fields),
            wgpu::BindingResource::Sampler(&self.linear_sampler),
        ];
        let entries: Vec<_> = (0..)
            .zip(bindings)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        kept.get(&wgpu::BindGroupDescriptor {
            label: Some("World Text"),
            layout: &self.layouts.text,
            entries: &entries,
        })
    }
}

fn text_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let types = [
        (
            ShaderStages::VERTEX_FRAGMENT,
            buffer(wgpu::BufferBindingType::Uniform),
        ),
        (
            ShaderStages::VERTEX_FRAGMENT,
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        ),
        (
            ShaderStages::FRAGMENT,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        (
            ShaderStages::FRAGMENT,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, (visibility, ty))| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("World Text"),
        entries: &entries,
    })
}

/// The pipeline for texts that the scene lights, and the one for those that shine.
fn pipelines(
    device: &Device,
    settings: WorldTextSettings,
    layouts: &Layouts,
) -> [RenderPipeline; 2] {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("World Text"),
        bind_group_layouts: &[
            Some(&layouts.camera),
            Some(&layouts.lighting),
            Some(&layouts.text),
            Some(&layouts.shadows),
            None,
            Some(&layouts.sky),
            Some(&layouts.effects),
        ],
        immediate_size: 0,
    });
    let source = settings.shader.source(SurfaceEntry::Text);
    let module = shader::create_shader_module(device, &source, "World Text");
    ["fs_lit", "fs_shining"].map(|entry| pipeline(device, settings, (&module, entry), &layout))
}

fn pipeline(
    device: &Device,
    settings: WorldTextSettings,
    (module, fragment): (&wgpu::ShaderModule, &str),
    layout: &wgpu::PipelineLayout,
) -> RenderPipeline {
    let light = wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    let targets = [Some(light), Some(MOTION_VECTORS_FORMAT.into())];
    let drawn = if settings.draws_motion { 2 } else { 1 };
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("World Text"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_text"),
            buffers: &[Some(WORLD_GLYPH_LAYOUT)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &targets[..drawn],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        // Seen from both sides.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: settings.depth_format,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// A target that keeps what it shows, and gets more drawn over it.
fn over(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        },
        depth_slice: None,
    })
}

fn missing(name: &str) -> NodeError {
    NodeError::MissingResource(name.into())
}

impl Node for WorldTextPass {
    fn name(&self) -> &str {
        "world_text"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let Some(texts) = &resources.world_text else {
            return Ok(());
        };
        let targets = &resources.targets;
        let hdr = targets.hdr.as_ref().ok_or_else(|| missing("hdr"))?;
        let depth = targets.depth.as_ref().ok_or_else(|| missing("depth"))?;
        let mut attachments = vec![over(hdr)];
        if self.settings.draws_motion {
            let motion = targets.motion_vectors.as_ref();
            attachments.push(over(motion.ok_or_else(|| missing("motion_vectors"))?));
        }
        let groups = self.groups(ctx, resources, texts)?;

        if texts.runs.is_empty() {
            return Ok(());
        }
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("World Text"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (index, group) in &groups {
            pass.set_bind_group(*index, group, &[]);
        }
        pass.set_vertex_buffer(0, texts.glyphs.slice(..));
        for run in texts.runs.iter() {
            pass.set_pipeline(if run.lit { &self.lit } else { &self.shining });
            pass.draw_counted(0..6, run.glyphs.clone());
        }
        drop(pass);
        if let Some(pipelines) = &self.depth {
            depth::draw(ctx.encoder, pipelines, (depth, texts), &groups);
        }
        Ok(())
    }
}
