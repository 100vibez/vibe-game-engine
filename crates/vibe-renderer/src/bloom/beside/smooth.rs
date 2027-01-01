//! The light beside the picture over time (REQ-RND-106, ADR-0187).
//!
//! The camera of the small picture gets a small shift in each frame, and each frame is mixed into
//! what the last ones had, moved with the bodies: as the temporal smoothing does with the picture.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::{BindingResource, Buffer, Device, RenderPipeline, TextureFormat, TextureView};

use super::{small_size, texture, Canvas};
use crate::bloom::settings::light_limit;
use crate::pass::{NodeContext, PassResources, WideViews};
use crate::taa::get_jitter_offset;
use crate::work::prelude::*;

/// The part of a frame in the light over time.
const FRESH: f32 = 0.125;
/// The number of the shifts.
const SHIFTS: u32 = 16;
/// The format of the light and of its history.
const LIGHT: TextureFormat = TextureFormat::Rgba16Float;

/// The cameras of the wide picture, as the shaders read them.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct Wide {
    projection: [[f32; 4]; 4],
    before: [[f32; 4]; 4],
    far_before: [[f32; 4]; 4],
    canvas: [f32; 4],
    fresh: [f32; 4],
    most: [f32; 4],
}

impl Wide {
    /// `is_smoothed` is whether the picture is smoothed over time, and `last` what the frame before
    /// had beside it. `sides` are those of [`super::Band::sides`] with a lamp.
    #[allow(clippy::cast_precision_loss)]
    pub fn of(
        resources: &PassResources,
        canvas: Canvas,
        (is_smoothed, last): (bool, Last),
        sides: u32,
    ) -> Self {
        let border = canvas.border as f32;
        let mut projection = canvas.widened(resources.camera_projection_unjittered, border);
        let now = projection * resources.camera_view;
        let before = canvas.widened(resources.prev_view_proj, border);
        let mut shift = [0.0; 2];
        if is_smoothed {
            let (width, height) = small_size(canvas);
            let [x, y] = get_jitter_offset(resources.taa_frame_index, SHIFTS);
            let (x, y) = (x / width as f32, y / height as f32);
            projection = Mat4::from_translation(Vec3::new(2.0 * x, 2.0 * y, 0.0)) * projection;
            // Down the picture is up in the clip space.
            shift = [x, -y];
        }
        let far_before = before.as_dmat4() * now.as_dmat4().inverse();
        let mixes = is_smoothed && last != Last::Unknown;
        let fresh = if mixes { FRESH } else { 1.0 };
        let had_light = f32::from(u8::from(last == Last::Light));
        Self {
            projection: projection.to_cols_array_2d(),
            before: before.to_cols_array_2d(),
            far_before: far_before.as_mat4().to_cols_array_2d(),
            canvas: [
                canvas.width as f32,
                canvas.height as f32,
                border,
                canvas.inside() as f32,
            ],
            fresh: [fresh, shift[0], shift[1], had_light],
            most: [light_limit(is_smoothed), sides as f32, 0.0, 0.0],
        }
    }

    /// The cameras for the sprites, where the camera of the picture looks along `view`.
    pub fn sprite_views(&self, view: Mat4) -> WideViews {
        let [_, x, y, _] = self.fresh;
        let back = Mat4::from_translation(Vec3::new(-2.0 * x, 2.0 * y, 0.0));
        let now = back * Mat4::from_cols_array_2d(&self.projection) * view;
        WideViews {
            projection: self.projection,
            now: now.to_cols_array_2d(),
            before: self.before,
            border: [self.canvas[2], self.canvas[3]],
            limit: self.most[0],
        }
    }
}

/// What the frame before had beside the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Last {
    /// There was none, or it had another size. The light of this frame counts at once, as in the
    /// first frame of a picture.
    Unknown,
    /// Nothing glowed there.
    Dark,
    Light,
}

/// The textures of the smoothing, all of the size of the small picture.
#[derive(Clone)]
pub(super) struct Kept {
    /// What was, and what is, in turns.
    history: [TextureView; 2],
    /// What bloom reads.
    pub glow: TextureView,
}

impl Kept {
    pub fn new(device: &Device, size: (u32, u32)) -> Self {
        let make = || texture(device, size, LIGHT, 1);
        Self {
            history: [make(), make()],
            glow: make(),
        }
    }
}

/// What smooths the small picture.
pub(super) struct Smooth {
    layout: wgpu::BindGroupLayout,
    pipeline: RenderPipeline,
    sampler: wgpu::Sampler,
    /// Which of the two pictures of [`Kept`] is written next.
    turn: usize,
    /// The last frame, and what it had.
    last_frame: Option<(u64, Last)>,
}

impl Smooth {
    pub fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        Self {
            pipeline: create_pipeline(device, &layout),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Glow Beside Smooth"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            turn: 0,
            last_frame: None,
        }
    }

    /// What the frame before `frame` had.
    pub fn before(&self, frame: u64) -> Last {
        let last = self.last_frame;
        let last = last.filter(|(last, _)| last.wrapping_add(1) == frame);
        last.map_or(Last::Unknown, |(_, had)| had)
    }

    /// Notes a frame in which nothing glows beside the picture.
    pub fn dark(&mut self, frame: u64) {
        self.last_frame = Some((frame, Last::Dark));
    }

    /// Forgets what was.
    pub fn forget(&mut self) {
        self.last_frame = None;
    }

    /// Mixes the `light` of a frame into what was before.
    pub fn run(
        &mut self,
        ctx: &mut NodeContext<'_>,
        frame: u64,
        (wide, light, places): (&Buffer, &TextureView, &TextureView),
        kept: &Kept,
    ) {
        // The groups of both turns, so that the second frame makes none.
        let groups = [0, 1].map(|turn| {
            let read = [
                wide.as_entire_binding(),
                BindingResource::TextureView(light),
                BindingResource::TextureView(places),
                BindingResource::TextureView(&kept.history[1 - turn]),
                BindingResource::Sampler(&self.sampler),
            ];
            let entries = (0..)
                .zip(read)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
            ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
                label: Some("Glow Beside Smooth"),
                layout: &self.layout,
                entries: &entries.collect::<Vec<_>>(),
            })
        });
        let target = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })
        };
        let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Glow Beside Smooth"),
            color_attachments: &[target(&kept.history[self.turn]), target(&kept.glow)],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &groups[self.turn], &[]);
        pass.draw_counted(0..6, 0..4);
        self.turn = 1 - self.turn;
        self.last_frame = Some((frame, Last::Light));
    }
}

fn create_layout(device: &Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    let picture = |filterable| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Glow Beside Smooth"),
        entries: &[
            entry(0, uniform),
            entry(1, picture(true)),
            entry(2, picture(true)),
            entry(3, picture(true)),
            entry(4, sampler),
        ],
    })
}

fn create_pipeline(device: &Device, layout: &wgpu::BindGroupLayout) -> RenderPipeline {
    let source = [
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("glow_beside_smooth.wgsl"),
    ]
    .join("\n");
    let module = crate::shader::create_shader_module(device, &source, "Glow Beside Smooth");
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Glow Beside Smooth"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Glow Beside Smooth"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_smooth"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_smooth"),
            targets: &[Some(LIGHT.into()), Some(LIGHT.into())],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
