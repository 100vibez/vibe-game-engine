//! Whether anything of the water can be seen behind what stands before it (issue #1728).
//!
//! The pass draws a box over the water against the depth of the frame and asks the graphics card
//! whether a pixel of it survived. Every ray to the water goes through the box, so where the box
//! is hidden, the water is. The answer is read [`report::FRAMES`] frames later, and until then the
//! water counts as seen. The box is larger than the water: a camera that moves meets it first.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{
    BindGroupDescriptor, Buffer, BufferDescriptor, BufferUsages, CompareFunction,
    DepthStencilState, Device, PrimitiveState, QuerySet, QuerySetDescriptor, QueryType,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, TextureFormat, VertexState,
};

use super::pass::{entry, missing};
use crate::objects::Bounds;
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::report::{self, Report};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};

/// How much larger than the water the box is, in metres to each side and upwards. A car at
/// 40 m/s goes 2.7 m until the answer is there.
const LARGER: f32 = 3.0;

/// The cosine of the turn of the camera after which an answer is of another picture: 15°.
const TURNED: f32 = 0.966;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Asked {
    view_projection: [[f32; 4]; 4],
    low: [f32; 4],
    high: [f32; 4],
}

impl Asked {
    fn about(r: &PassResources, (low, high): (Vec3, Vec3)) -> Self {
        Self {
            view_projection: (r.camera_projection * r.camera_view).to_cols_array_2d(),
            low: low.extend(0.).to_array(),
            high: high.extend(0.).to_array(),
        }
    }
}

/// Where the camera is, and where it looks.
#[derive(Clone, Copy)]
struct Eye {
    place: Vec3,
    ahead: Vec3,
}

impl Eye {
    fn of(r: &PassResources) -> Self {
        Self {
            place: r.camera_position,
            ahead: -r.camera_view.row(2).truncate(),
        }
    }

    fn is_within(self, (low, high): (Vec3, Vec3)) -> bool {
        self.place.cmpge(low).all() && self.place.cmple(high).all()
    }

    /// Whether what this eye did not see is news for one at `now`.
    fn is_near(self, now: Self) -> bool {
        self.place.distance(now.place) <= LARGER && self.ahead.dot(now.ahead) >= TURNED
    }
}

/// The box over flat pieces of water, as two corners.
fn box_over(pieces: &[Bounds]) -> (Vec3, Vec3) {
    let low = |b: &Bounds| b.center - b.half_size;
    let high = |b: &Bounds| b.center + b.half_size;
    let lowest = pieces.iter().map(low).fold(Vec3::INFINITY, Vec3::min);
    let highest = pieces.iter().map(high).fold(Vec3::NEG_INFINITY, Vec3::max);
    let aside = Vec3::new(LARGER, 0., LARGER);
    (lowest - aside, highest + aside + Vec3::Y * LARGER)
}

/// A question that is on its way, and the eye that asked it.
struct Question {
    report: Report,
    eye: Option<Eye>,
}

/// The questions of the last frames.
pub(super) struct Seen {
    set: QuerySet,
    corners: Buffer,
    pipe: RenderPipeline,
    questions: Vec<Question>,
    next: usize,
}

impl Seen {
    pub fn new(device: &Device, depth: TextureFormat) -> Self {
        let question = |_| Question {
            report: Report::new(device, flag(device)),
            eye: None,
        };
        Self {
            set: device.create_query_set(&QuerySetDescriptor {
                label: Some("Level water seen"),
                ty: QueryType::Occlusion,
                count: 1,
            }),
            corners: device.make_buffer(&BufferDescriptor {
                label: Some("Level water box"),
                size: size_of::<Asked>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pipe: pipeline(device, depth),
            questions: (0..report::FRAMES).map(question).collect(),
            next: 0,
        }
    }

    /// Goes on by a frame without water in the view: no question is of use any more.
    pub fn forget(&mut self) {
        for question in &mut self.questions {
            question.report.forget();
            question.eye = None;
        }
    }

    /// Goes on by a frame. Returns whether the water is known to be hidden.
    pub fn is_hidden(&mut self, device: &Device, r: &PassResources) -> bool {
        let now = Eye::of(r);
        let mut is_hidden = false;
        for Question { report, eye } in &mut self.questions {
            // No pixel of the box was seen, and not from elsewhere.
            let nothing = report.next_frame(device);
            is_hidden |= nothing && eye.is_some_and(|eye| eye.is_near(now));
        }
        is_hidden
    }

    /// Asks about the depth of this frame.
    pub fn ask(
        &mut self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        pieces: &[Bounds],
    ) -> Result<(), NodeError> {
        let (eye, corners) = (Eye::of(r), box_over(pieces));
        if eye.is_within(corners) {
            // From within the box nothing hides it.
            return Ok(());
        }
        let depth = r.targets.depth.as_deref().ok_or_else(|| missing("depth"))?;
        let asked = Asked::about(r, corners);
        ctx.queue
            .upload_buffer(&self.corners, 0, bytemuck::bytes_of(&asked));
        let group = ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water box"),
            layout: &self.pipe.get_bind_group_layout(0),
            entries: &[entry(0, self.corners.as_entire_binding())],
        });
        let question = &mut self.questions[self.next];
        self.next = (self.next + 1) % report::FRAMES as usize;
        let flag = question.report.flag.clone();
        let is_asked = question.report.ask(ctx.encoder, |encoder| {
            let mut pass = encoder.start_render_pass(&RenderPassDescriptor {
                label: Some("Level water seen"),
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                occlusion_query_set: Some(&self.set),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.begin_occlusion_query(0);
            pass.draw_counted(0..36, 0..1);
            pass.end_occlusion_query();
            drop(pass);
            encoder.resolve_query_set(&self.set, 0..1, &flag, 0);
        });
        if is_asked {
            question.eye = Some(eye);
        }
        Ok(())
    }
}

/// The number of pixels that were seen, for the processor to read.
fn flag(device: &Device) -> Buffer {
    device.make_buffer(&BufferDescriptor {
        label: Some("Level water seen"),
        size: 8,
        usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Draws both sides of the box into nothing, where nothing stands before it.
fn pipeline(device: &Device, depth: TextureFormat) -> RenderPipeline {
    let source = shader_file!("level_water_seen.wgsl");
    let module = crate::shader::create_shader_module(device, &source, "Level water seen");
    device.make_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Level water seen"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("box_corner"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: None,
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState {
            format: depth,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
