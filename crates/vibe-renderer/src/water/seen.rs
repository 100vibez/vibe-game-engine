//! Whether anything of the water can be seen behind what stands before it (issue #1728).
//!
//! The pass of the water draws a box over it against the depth of the frame and asks the graphics card
//! whether a pixel of it survived. Every ray to the water goes through the box, so where the box
//! is hidden, the water is. The answer is read [`report::FRAMES`] frames later, and until then the
//! water counts as seen. The box is larger than the water, so that a camera that moves mostly sees it first.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{
    BindGroup, BindGroupDescriptor, Buffer, BufferDescriptor, BufferUsages, ColorTargetState,
    ColorWrites, CommandEncoder, CompareFunction, DepthStencilState, Device, FragmentState,
    PrimitiveState, QuerySet, QuerySetDescriptor, QueryType, RenderPass, RenderPipeline,
    RenderPipelineDescriptor, TextureFormat, VertexState,
};

use super::pass::entry;
use crate::objects::Bounds;
use crate::pass::{NodeContext, PassResources};
use crate::report::{self, Report};
use crate::work::{CountedDevice, CountedPass, CountedQueue};

/// How much larger than the water the box is, in metres to each side and upwards. A car at
/// 40 m/s goes 2.7 m until the answer is there. That is enough for what hides the water nearer to
/// it than to the camera. A corner close to the camera uncovers more at once.
const LARGER: f32 = 3.0;

/// The cosine of the turn of the camera after which an answer is of another picture: 15°.
const TURNED: f32 = 0.966;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Asked {
    projection: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    eye: [f32; 4],
    low: [f32; 4],
    high: [f32; 4],
}

impl Asked {
    fn about(r: &PassResources, (low, high): (Vec3, Vec3)) -> Self {
        Self {
            projection: r.camera_projection.to_cols_array_2d(),
            view: r.camera_view.to_cols_array_2d(),
            eye: r.camera_position.extend(1.).to_array(),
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

    /// Whether what this eye did not see is hidden from one at `now` as well.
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
    /// The frames since it was asked.
    age: u32,
}

impl Question {
    /// Whether an answer that comes now says something about the water of this frame. In a
    /// browser nobody can wait for one, and it can come later than it is due: what it did not see
    /// may be in the open for as long.
    fn is_of_use(&self, now: Eye) -> bool {
        self.age <= report::FRAMES && self.eye.is_some_and(|eye| eye.is_near(now))
    }
}

/// The questions of the last frames.
pub(super) struct Seen {
    set: QuerySet,
    corners: Buffer,
    pipe: RenderPipeline,
    questions: Vec<Question>,
    next: usize,
    /// The eye of this frame, if it asks.
    asking: Option<Eye>,
    /// The eye of the frame before.
    last: Option<Eye>,
}

impl Seen {
    /// For a pass that draws into pictures of the formats `colors`, against one of `depth`.
    pub fn new(device: &Device, depth: TextureFormat, colors: &[TextureFormat]) -> Self {
        let question = |_| Question {
            report: Report::new(device, flag(device)),
            eye: None,
            age: 0,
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
            pipe: pipeline(device, depth, colors),
            questions: (0..report::FRAMES).map(question).collect(),
            next: 0,
            asking: None,
            last: None,
        }
    }

    /// Goes on by a frame without water in the view: no question is of use any more.
    pub fn forget(&mut self) {
        for question in &mut self.questions {
            question.report.forget();
            question.eye = None;
        }
        self.asking = None;
        self.last = None;
    }

    /// Goes on by a frame. Returns whether the water is known to be hidden.
    pub fn is_hidden(&mut self, device: &Device, r: &PassResources) -> bool {
        self.is_hidden_from(device, Eye::of(r))
    }

    fn is_hidden_from(&mut self, device: &Device, now: Eye) -> bool {
        // After a cut no answer counts, also when a second cut comes back to where it was asked:
        // the frames between them were of another place, and nobody knows what happened here.
        if self.last.is_some_and(|last| !last.is_near(now)) {
            self.forget();
        }
        self.last = Some(now);
        let mut is_hidden = false;
        for question in &mut self.questions {
            question.age += 1;
            // No pixel of the box was seen, and not from elsewhere.
            let nothing = question.report.next_frame(device);
            is_hidden |= nothing && question.is_of_use(now);
        }
        is_hidden
    }

    /// Gets the question about the depth of this frame ready, for a pass that is drawn against it.
    /// `None` where nothing need be asked.
    pub fn question(
        &mut self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        pieces: &[Bounds],
    ) -> Option<BoxOfWater<'_>> {
        let (eye, corners) = (Eye::of(r), box_over(pieces));
        // From within the box nothing hides it.
        self.asking = (!eye.is_within(corners)).then_some(eye);
        self.asking?;
        let asked = Asked::about(r, corners);
        ctx.queue
            .upload_buffer(&self.corners, 0, bytemuck::bytes_of(&asked));
        let group = ctx.bind_groups.get(&BindGroupDescriptor {
            label: Some("Level water box"),
            layout: &self.pipe.get_bind_group_layout(0),
            entries: &[entry(0, self.corners.as_entire_binding())],
        });
        Some(BoxOfWater { seen: self, group })
    }

    /// Fetches the answer, after the pass with the question.
    pub fn fetch(&mut self, encoder: &mut CommandEncoder) {
        let Some(eye) = self.asking.take() else {
            return;
        };
        let question = &mut self.questions[self.next];
        self.next = (self.next + 1) % report::FRAMES as usize;
        let flag = question.report.flag.clone();
        let is_asked = question.report.ask(encoder, |encoder| {
            encoder.resolve_query_set(&self.set, 0..1, &flag, 0);
        });
        if is_asked {
            (question.eye, question.age) = (Some(eye), 0);
        }
    }
}

/// The question of a frame, for the pass that asks it.
pub(super) struct BoxOfWater<'a> {
    seen: &'a Seen,
    group: BindGroup,
}

impl BoxOfWater<'_> {
    /// What the pass has to be started with.
    pub fn answers(&self) -> &QuerySet {
        &self.seen.set
    }

    /// Asks. It leaves no trace in the pictures of the pass.
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.seen.pipe);
        pass.set_bind_group(0, &self.group, &[]);
        pass.begin_occlusion_query(0);
        pass.draw_counted(0..36, 0..1);
        pass.end_occlusion_query();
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

/// Draws both sides of the box where nothing stands before it, and leaves the pictures alone.
fn pipeline(device: &Device, depth: TextureFormat, colors: &[TextureFormat]) -> RenderPipeline {
    let source = [
        shader_file!("level_water_seen.wgsl"),
        shader_file!("clip_of_place.wgsl"),
    ]
    .concat();
    let module = crate::shader::create_shader_module(device, &source, "Level water seen");
    let untouched = |format: &TextureFormat| {
        Some(ColorTargetState {
            format: *format,
            blend: None,
            write_mask: ColorWrites::empty(),
        })
    };
    let targets: Vec<_> = colors.iter().map(untouched).collect();
    device.make_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Level water seen"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("box_corner"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("no_colour"),
            targets: &targets,
            compilation_options: Default::default(),
        }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timing::TimedEncoder;
    use crate::RenderContext;
    use crate::HDR_FORMAT;

    /// A frame that asks from `eye` and sees no pixel. Returns whether the water counts as hidden.
    fn frame(context: &RenderContext, seen: &mut Seen, eye: Eye) -> bool {
        let is_hidden = seen.is_hidden_from(&context.device, eye);
        let mut encoder = context.device.create_command_encoder(&Default::default());
        let size = wgpu::Extent3d::default();
        let picture = context.device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Nothing"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = picture.create_view(&Default::default());
        let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            occlusion_query_set: Some(&seen.set),
            ..Default::default()
        });
        pass.begin_occlusion_query(0);
        pass.end_occlusion_query();
        drop(pass);
        seen.asking = Some(eye);
        seen.fetch(&mut encoder);
        context.queue.submit([encoder.finish()]);
        is_hidden
    }

    /// The number of frames that count as hidden, of so many from each of these eyes.
    fn hidden(delay: u32, eyes: &[(Eye, u32)]) -> Option<Vec<u32>> {
        let context = crate::pass::test_context()?;
        let mut seen = Seen::new(&context.device, TextureFormat::Depth32Float, &[HDR_FORMAT]);
        for question in &mut seen.questions {
            question.report.delay = delay;
        }
        let count = |(eye, frames): &(Eye, u32)| {
            let frames = (0..*frames).filter(|_| frame(&context, &mut seen, *eye));
            u32::try_from(frames.count()).expect("few")
        };
        Some(eyes.iter().map(count).collect())
    }

    fn eye(x: f32, ahead: Vec3) -> Eye {
        Eye {
            place: Vec3::X * x,
            ahead: ahead.normalize(),
        }
    }

    // In a browser an answer can come later than it is due. What hid the water may be gone by then.
    #[test]
    fn req_rnd_093_a_late_answer_hides_no_water() {
        let here = eye(0., Vec3::NEG_Z);
        let Some(in_time) = hidden(0, &[(here, 12)]) else {
            return;
        };
        assert_eq!(in_time, [12 - report::FRAMES]);
        assert_eq!(hidden(1, &[(here, 12)]), Some(vec![0]));
    }

    #[test]
    fn req_rnd_093_a_cut_away_and_back_begins_anew() {
        let (here, there) = (eye(0., Vec3::NEG_Z), eye(5., Vec3::NEG_Z));
        let turned = eye(0., Vec3::new(0.3, 0., -1.));
        for other in [there, turned] {
            let Some(frames) = hidden(0, &[(here, 8), (other, 1), (here, 4), (here, 4)]) else {
                return;
            };
            assert_eq!(frames, [4, 0, 0, 4]);
        }
        let step = eye(2.9, Vec3::new(0.2, 0., -1.));
        assert_eq!(hidden(0, &[(here, 8), (step, 4)]), Some(vec![4, 4]));
    }
}
