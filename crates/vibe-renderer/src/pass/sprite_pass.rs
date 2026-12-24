//! Draws the sprites, and how they moved since the frame before.
//!
//! After transparent objects and before the texts in the world, from back to front. Sprites
//! that follow each other with up to eight pictures together are one draw call.

mod shifts;

use std::sync::{Arc, Mutex, OnceLock};

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, Device, RenderPipeline, ShaderModule, ShaderStages};

use super::kept_uniform::KeptUniform;
use super::lit_air_pass::{lit_air_entries, LitAirOutput};
use super::node::{Node, NodeContext, NodeError, PassResources};
use super::opaque_pass::HDR_FORMAT;
use super::MOTION_VECTORS_FORMAT;
use crate::pipeline_builder::Unmade;
use crate::shader;
use crate::sprite::{
    picture_layout, FacingAxes, SpriteFrame, SpriteRun, BLOCK_PLACE_LAYOUT, PLACE_LAYOUT,
    ROW_LAYOUT,
};
use crate::work::{CountedDevice, CountedPass};
use shifts::{Shifts, SHIFT_SIZE};

/// What the pass is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteSettings {
    /// Whether sprites are seen through the light in the air (ADR-0174).
    pub lit_air: bool,
    /// Whether the frame has motion vectors, which temporal anti-aliasing reads.
    pub draws_motion: bool,
    /// The format of the depth of solid objects.
    pub depth_format: wgpu::TextureFormat,
}

/// The views of a frame as the shader reads them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Views {
    drawn: [[f32; 4]; 4],
    now: [[f32; 4]; 4],
    before: [[f32; 4]; 4],
    camera_position: [f32; 4],
    target_size: [f32; 4],
    toward_viewer: [f32; 4],
    /// The axes of the sprites that face the camera, now and in the frame before.
    facing: [[[f32; 4]; 3]; 2],
}

/// The right and the up of the sprites that face the camera, and the level right of those that
/// stand upright (their up is +Y), as the shader reads them.
fn facing_of(view: &glam::Mat4) -> [[f32; 4]; 3] {
    let axes = FacingAxes::of(view);
    let [right, up] = axes.camera;
    [right, up, axes.upright[0]].map(|axis| axis.extend(0.0).to_array())
}

impl Views {
    fn of(resources: &PassResources) -> Self {
        let view = resources.camera_view;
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
        let (width, height) = resources.target_size;
        Self {
            drawn: (resources.camera_projection * view).to_cols_array_2d(),
            now: (resources.camera_projection_unjittered * view).to_cols_array_2d(),
            before: resources.prev_view_proj.to_cols_array_2d(),
            camera_position: resources.camera_position.extend(1.0).to_array(),
            target_size: [width as f32, height as f32, plain, 0.0],
            toward_viewer: view
                .row(2)
                .with_w(resources.camera_projection.w_axis.w)
                .to_array(),
            facing: [facing_of(&view), facing_of(&resources.prev_view)],
        }
    }
}

/// Blends the sprites into the light of the scene, where no solid object hides them.
///
/// A sprite is also drawn into the motion vectors, if the frame has them: it is not in the
/// depth that they are computed from, so temporal anti-aliasing would mix it with what was at
/// the same place of the screen before.
pub struct SpritePass {
    settings: SpriteSettings,
    frame_layout: BindGroupLayout,
    /// The shader, made with the pass, so that the pipeline of blocks, made later, has the
    /// same text.
    module: ShaderModule,
    pipeline: RenderPipeline,
    /// For blocks of rows that stand still, in a frame with motion vectors. Made with the
    /// first of them.
    block_pipeline: Arc<OnceLock<RenderPipeline>>,
    views: Mutex<KeptUniform>,
    shifts: Mutex<Shifts>,
    /// A black cube map and a sampler, for the light of the sky on the fog in frames without
    /// a sky. Made in the first of them.
    no_sky: OnceLock<(wgpu::TextureView, wgpu::Sampler)>,
}

impl SpritePass {
    /// Creates the pass.
    #[must_use]
    pub fn new(device: &Device, settings: SpriteSettings) -> Self {
        let frame_layout = frame_layout(device, settings.lit_air);
        let views = KeptUniform::new(device, "Sprite Views", std::mem::size_of::<Views>());
        let mut parts = vec![shader_file!("fog.wgsl"), shader_file!("sprite.wgsl")];
        if settings.lit_air {
            parts.extend([
                shader_file!("lit_air_sprite.wgsl"),
                shader_file!("lit_air_lookup.wgsl"),
                shader_file!("lit_air_places.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("lit_air_none.wgsl"));
        }
        let source = parts.concat();
        let module = shader::create_shader_module(device, &source, "Sprites");
        let shader = (&frame_layout, &module);
        Self {
            settings,
            pipeline: pipeline(device, settings, shader, PLACE_LAYOUT),
            module,
            block_pipeline: Arc::default(),
            frame_layout,
            views: Mutex::new(views),
            shifts: Mutex::new(Shifts::new(device)),
            no_sky: OnceLock::new(),
        }
    }

    /// Whether blocks of rows that stand still are drawn with a pipeline of their own.
    fn draws_blocks(&self, sprites: &SpriteFrame) -> bool {
        self.settings.draws_motion && sprites.has_blocks
    }

    /// The light of the sky on matt surfaces, which lights the fog, and its sampler: black
    /// in a frame without a sky.
    fn sky_light<'a>(
        &'a self,
        device: &Device,
        resources: &'a PassResources,
    ) -> (&'a wgpu::TextureView, &'a wgpu::Sampler) {
        let matt = resources.sky_matt.as_deref();
        if let (Some(matt), Some(sampler)) = (matt, resources.ibl_prefilter_sampler.as_deref()) {
            return (matt, sampler);
        }
        let (matt, sampler) = self.no_sky.get_or_init(|| no_sky(device));
        (matt, sampler)
    }

    /// Writes the views and the shifts of the frame, and binds them with the fog and the light
    /// of the sky that lights it (group 0).
    /// Returns the offset of the shift of each run. It is asked for also when there is nothing
    /// to draw, so that a sprite that comes and goes makes none.
    fn frame_group(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        runs: &[SpriteRun],
    ) -> Result<(wgpu::BindGroup, Vec<u32>), NodeError> {
        let fog = &resources.scene()?.fog;
        let mut views = self.views.lock().expect("views lock poisoned");
        views.write(ctx.queue, bytemuck::bytes_of(&Views::of(resources)));
        let mut shifts = self.shifts.lock().expect("shifts lock poisoned");
        let written = shifts.write((ctx.device, ctx.queue), runs);
        let (shifts, offsets) = written.ok_or_else(|| missing("the shifts of the sprites"))?;
        let (matt, sampler) = self.sky_light(ctx.device, resources);
        let lit_air = resources.outputs.borrow().lit_air.clone();
        let lit_air = lit_air.filter(|_| self.settings.lit_air);
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: views.buffer().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: fog.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: shifts,
                    offset: 0,
                    size: wgpu::BufferSize::new(SHIFT_SIZE),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(matt),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ];
        let lit_air = lit_air.iter().flat_map(LitAirOutput::bindings);
        entries.extend(
            (5..)
                .zip(lit_air)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }),
        );
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Sprites"),
            layout: &self.frame_layout,
            entries: &entries,
        });
        Ok((group, offsets))
    }
}

/// The layout of group 0: the views, the fog, and the shift of a run, which each draw call
/// chooses by its offset.
fn frame_layout(device: &Device, lit_air: bool) -> BindGroupLayout {
    let uniform =
        |binding, visibility, size: Option<wgpu::BufferSize>| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: size.is_some(),
                min_binding_size: size,
            },
            count: None,
        };
    let mut entries = vec![
        uniform(0, ShaderStages::VERTEX_FRAGMENT, None),
        uniform(1, ShaderStages::FRAGMENT, None),
        uniform(2, ShaderStages::VERTEX, wgpu::BufferSize::new(SHIFT_SIZE)),
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    if lit_air {
        entries.extend(lit_air_entries(5));
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sprites"),
        entries: &entries,
    })
}

/// A cube map of one black texel per side, and a sampler for it: no light of a sky.
fn no_sky(device: &Device) -> (wgpu::TextureView, wgpu::Sampler) {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("No Sky For Sprites"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("No Sky For Sprites"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (view, sampler)
}

/// The pipeline, which reads the places of the frame before from `before` if the frame has
/// motion vectors.
fn pipeline(
    device: &Device,
    settings: SpriteSettings,
    (frame_layout, module): (&BindGroupLayout, &ShaderModule),
    before: wgpu::VertexBufferLayout<'static>,
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Sprites"),
        bind_group_layouts: &[Some(frame_layout), Some(&picture_layout(device))],
        immediate_size: 0,
    });
    let light = wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    let targets = [Some(light), Some(MOTION_VECTORS_FORMAT.into())];
    let (vertex, fragment, written) = if settings.draws_motion {
        ("vs_moving", "fs_moving", 2)
    } else {
        ("vs_sprite", "fs_sprite", 1)
    };
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Sprites"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            buffers: &[Some(ROW_LAYOUT), Some(before)][..written],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &targets[..written],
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

/// Where the rows of the runs are, and the pipelines for them.
struct Sources<'a> {
    frame: &'a SpriteFrame,
    pipeline: &'a RenderPipeline,
    /// For blocks, if the frame has motion vectors and blocks.
    block_pipeline: Option<&'a RenderPipeline>,
    /// Whether the frame has motion vectors.
    moves: bool,
    group: &'a wgpu::BindGroup,
    /// The offset of the shift of each run in the group.
    shifts: &'a [u32],
}

/// Draws each run with one call. The rows of the frame and those of each block, and the
/// pictures, are bound when a run needs them.
fn draw(pass: &mut wgpu::RenderPass<'_>, sources: &Sources<'_>) -> Result<(), NodeError> {
    let mut bound: Option<&wgpu::Buffer> = None;
    let mut pipeline: Option<&RenderPipeline> = None;
    let mut pictures: Option<&wgpu::BindGroup> = None;
    let mut shift: Option<u32> = None;
    for (run, offset) in sources.frame.runs.iter().zip(sources.shifts) {
        let (rows, before, wanted) = match &run.block {
            Some(block) => {
                let wanted = sources.block_pipeline.unwrap_or(sources.pipeline);
                (&block.buffer, &block.buffer, wanted)
            }
            None => {
                let rows = sources.frame.rows.as_ref();
                let rows = rows.ok_or_else(|| missing("the rows of the sprites"))?;
                let before = sources.frame.before.as_ref().unwrap_or(rows);
                (rows, before, sources.pipeline)
            }
        };
        if pipeline.is_none_or(|known| !std::ptr::eq(known, wanted)) {
            pass.set_pipeline(wanted);
            pipeline = Some(wanted);
            bound = None;
            pictures = None;
            shift = None;
        }
        if shift != Some(*offset) {
            pass.set_bind_group(0, sources.group, &[*offset]);
            shift = Some(*offset);
        }
        if bound.is_none_or(|known| known != rows) {
            pass.set_vertex_buffer(0, rows.slice(..));
            if sources.moves {
                pass.set_vertex_buffer(1, before.slice(..));
            }
            bound = Some(rows);
        }
        let group = &run.pictures.group;
        if pictures.is_none_or(|known| known != group) {
            pass.set_bind_group(1, group, &[]);
            pictures = Some(group);
        }
        // The number of the six vertices tells the shader which pictures it reads pixel by
        // pixel.
        let first = 6 * run.pictures.nearest;
        pass.draw_counted(first..first + 6, run.rows.clone());
    }
    Ok(())
}

impl Node for SpritePass {
    fn name(&self) -> &str {
        "sprites"
    }

    fn unmade(&self, resources: &PassResources) -> Option<Unmade> {
        let sprites = resources.sprites.as_ref()?;
        if self.block_pipeline.get().is_some() || !self.draws_blocks(sprites) {
            return None;
        }
        let (kept, settings) = (Arc::clone(&self.block_pipeline), self.settings);
        let (layout, module) = (self.frame_layout.clone(), self.module.clone());
        Some(Unmade::new("tile maps", move |gpu| {
            let shader = (&layout, &module);
            kept.get_or_init(|| pipeline(gpu.device, settings, shader, BLOCK_PLACE_LAYOUT));
        }))
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let Some(sprites) = &resources.sprites else {
            return Ok(());
        };
        let targets = &resources.targets;
        let hdr = targets.hdr.as_ref().ok_or_else(|| missing("hdr"))?;
        let depth = targets.depth.as_ref().ok_or_else(|| missing("depth"))?;
        let (group, shifts) = self.frame_group(ctx, resources, &sprites.runs)?;
        if sprites.runs.is_empty() {
            return Ok(());
        }
        let moves = self.settings.draws_motion;
        if moves && sprites.before.is_none() && sprites.rows.is_some() {
            return Err(missing("the places of the sprites before"));
        }
        let block_pipeline = self.draws_blocks(sprites).then(|| {
            let shader = (&self.frame_layout, &self.module);
            let made = || pipeline(ctx.device, self.settings, shader, BLOCK_PLACE_LAYOUT);
            self.block_pipeline.get_or_init(made)
        });
        let mut attachments = vec![over(hdr)];
        if moves {
            let motion = targets.motion_vectors.as_ref();
            attachments.push(over(motion.ok_or_else(|| missing("motion_vectors"))?));
        }
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Sprites"),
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
        let sources = Sources {
            frame: sprites,
            pipeline: &self.pipeline,
            block_pipeline,
            moves,
            group: &group,
            shifts: &shifts,
        };
        draw(&mut pass, &sources)?;
        Ok(())
    }
}
