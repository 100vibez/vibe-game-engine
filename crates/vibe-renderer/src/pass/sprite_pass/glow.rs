//! Draws the sprites into the small picture of what glows beside the picture (REQ-RND-111,
//! ADR-0193).

use wgpu::{BindGroup, BindGroupLayout, BindingResource, Device, RenderPipeline, ShaderStages};

use super::pipeline::{frame_layout, no_sky};
use super::shifts::{Shifts, SHIFT_SIZE};
use super::{draw, missing, Sources, Views};
use crate::pass::kept_uniform::KeptUniform;
use crate::pass::node::{NodeContext, NodeError, PassResources};
use crate::shader;
use crate::sprite::{picture_layout, SpriteFrame, BLOCK_PLACE_LAYOUT, PLACE_LAYOUT, ROW_LAYOUT};
use crate::work::CountedDevice;

/// The cameras of the small picture.
pub(crate) struct WideViews {
    /// With the shift of the frame.
    pub projection: [[f32; 4]; 4],
    /// Without it, now and in the frame before.
    pub now: [[f32; 4]; 4],
    pub before: [[f32; 4]; 4],
    /// The border, and how far the hand-over goes inside, in pixels of the picture.
    pub border: [f32; 2],
    /// The most light that bloom reads, or 0.
    pub limit: f32,
}

/// The pass that the sprites are drawn in there.
pub(crate) struct GlowSettings<'a> {
    pub targets: &'a [Option<wgpu::ColorTargetState>],
    pub depth_stencil: wgpu::DepthStencilState,
    pub samples: u32,
    /// Whether the frame knows where the sprites were in the one before.
    pub moves: bool,
}

/// What the sprites are drawn with there.
pub(crate) struct SpriteGlow {
    frame_layout: BindGroupLayout,
    hiding_layout: BindGroupLayout,
    pipeline: RenderPipeline,
    /// For blocks of rows that stand still, when the sprites are drawn with their motion.
    block_pipeline: Option<RenderPipeline>,
    no_sky: (wgpu::TextureView, wgpu::Sampler),
    views: KeptUniform,
    shifts: Shifts,
}

/// What the sprites of a frame are bound with.
pub(crate) struct SpriteGroups {
    frame: BindGroup,
    hiding: BindGroup,
    shifts: Vec<u32>,
}

impl SpriteGlow {
    pub(crate) fn new(device: &Device, settings: &GlowSettings<'_>) -> Self {
        let (frame_layout, hiding_layout) = (frame_layout(device, false), hiding_layout(device));
        let source = [
            shader_file!("fog.wgsl"),
            shader_file!("sprite.wgsl"),
            shader_file!("clip_of_place.wgsl"),
            shader_file!("lit_air_none.wgsl"),
            shader_file!("glow_beside_seen.wgsl"),
            shader_file!("glow_beside_wide.wgsl"),
            shader_file!("sprite_glow.wgsl"),
        ]
        .concat();
        let module = shader::create_shader_module(device, &source, "Sprites Beside");
        let pictures = picture_layout(device);
        let groups = [&frame_layout, &pictures, &hiding_layout].map(Some);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sprites Beside"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let make = |before| pipeline(device, (&layout, &module), settings, before);
        Self {
            no_sky: no_sky(device),
            views: KeptUniform::new(device, "Sprite Views Beside", std::mem::size_of::<Views>()),
            shifts: Shifts::new(device),
            frame_layout,
            hiding_layout,
            pipeline: make(PLACE_LAYOUT),
            block_pipeline: settings.moves.then(|| make(BLOCK_PLACE_LAYOUT)),
        }
    }

    /// Writes what the shader reads of this frame. `wide` are the cameras of a picture of `size`
    /// pixels, and `hiding` the depth of the solid bodies in it.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn write(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        sprites: &SpriteFrame,
        (wide, size): (WideViews, (u32, u32)),
        (hiding, exposure): (&wgpu::TextureView, &wgpu::Buffer),
    ) -> Result<SpriteGroups, NodeError> {
        let views = Views {
            projection: wide.projection,
            now: wide.now,
            before: wide.before,
            lens: [wide.border[0], wide.border[1], wide.limit, 0.0],
            target_size: [size.0 as f32, size.1 as f32, 0.0, 0.0],
            ..Views::of(resources)
        };
        self.views.write(ctx.queue, bytemuck::bytes_of(&views));
        let written = self.shifts.write((ctx.device, ctx.queue), &sprites.runs);
        let (buffer, shifts) = written.ok_or_else(|| missing("the shifts of the sprites"))?;
        let shift = wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(SHIFT_SIZE),
        };
        let read = [
            self.views.buffer().as_entire_binding(),
            resources.scene()?.fog.as_entire_binding(),
            BindingResource::Buffer(shift),
            BindingResource::TextureView(&self.no_sky.0),
            BindingResource::Sampler(&self.no_sky.1),
        ];
        let frame = group(ctx, &self.frame_layout, &read);
        let read = [
            resources.view()?.camera.as_entire_binding(),
            BindingResource::TextureView(hiding),
            exposure.as_entire_binding(),
        ];
        let hiding = group(ctx, &self.hiding_layout, &read);
        Ok(SpriteGroups {
            frame,
            hiding,
            shifts,
        })
    }

    /// Draws all sprites of the frame from the back to the front.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        sprites: &SpriteFrame,
        groups: &SpriteGroups,
    ) -> Result<(), NodeError> {
        pass.set_bind_group(2, &groups.hiding, &[]);
        let sources = Sources {
            frame: sprites,
            pipeline: &self.pipeline,
            block_pipeline: self.block_pipeline.as_ref(),
            moves: self.block_pipeline.is_some(),
            group: &groups.frame,
            shifts: &groups.shifts,
        };
        draw(pass, &sources)
    }
}

/// The pipeline, which reads the places of the frame before from `before` if the sprites move.
fn pipeline(
    device: &Device,
    (layout, module): (&wgpu::PipelineLayout, &wgpu::ShaderModule),
    settings: &GlowSettings<'_>,
    before: wgpu::VertexBufferLayout<'static>,
) -> RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Sprites Beside"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if settings.moves {
                "vs_glow_moving"
            } else {
                "vs_glow"
            }),
            buffers: &[Some(ROW_LAYOUT), Some(before)][..=usize::from(settings.moves)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_glow"),
            targets: settings.targets,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        // Seen from both sides.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(settings.depth_stencil.clone()),
        multisample: wgpu::MultisampleState {
            count: settings.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn group(
    ctx: &mut NodeContext<'_>,
    layout: &BindGroupLayout,
    read: &[BindingResource],
) -> BindGroup {
    let entries = (0..)
        .zip(read)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        });
    ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
        label: Some("Sprites Beside"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

fn hiding_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let depth = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: true,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sprites Beside"),
        entries: &[entry(0, uniform), entry(1, depth), entry(2, uniform)],
    })
}
