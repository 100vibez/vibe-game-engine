//! A frame that the queue refused (REQ-RND-107): the graph reports it and does not count it,
//! and the timer takes nothing of it.
//!
//! The queue refuses a frame in two ways here. The device is destroyed, after which it
//! refuses every frame. Or a pass uses a buffer that is destroyed before the frame is
//! submitted: the library refuses that frame alone, and the device lives on, in a program
//! that catches the error as these tests do.

use std::sync::atomic::AtomicBool;

use super::*;
use crate::graph::{GraphExecuteError, GraphSubmission, PassTime};

/// A graph of a pass of work and of a pass that spoils the frame while `spoil` is set.
fn spoilable(device: &Device, spoil: &Arc<AtomicBool>) -> GraphExecutor {
    let step = Work::new(device).step(1);
    let (device, spoil) = (device.clone(), Arc::clone(spoil));
    let mut graph = RenderGraph::new();
    graph.add_compute_pass(ComputePassBuilder::new("work").build(), move |ctx| {
        step.run(ctx.encoder);
    });
    graph.add_compute_pass(ComputePassBuilder::new("spoil").build(), move |ctx| {
        if spoil.load(Ordering::Relaxed) {
            spoil_commands(&device, ctx.encoder);
        }
    });
    GraphExecutor::new(graph.compile().expect("the test graph compiles"))
}

/// Records a copy from a buffer that is destroyed before the commands are submitted: the
/// library refuses the submission that holds them, and the device lives on.
pub(super) fn spoil_commands(device: &Device, encoder: &mut CommandEncoder) {
    let buffer = |usage| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Destroyed before the frame is submitted"),
            size: 8,
            usage,
            mapped_at_creation: false,
        })
    };
    let from = buffer(wgpu::BufferUsages::COPY_SRC);
    let to = buffer(wgpu::BufferUsages::COPY_DST);
    encoder.copy_buffer_to_buffer(&from, 0, &to, 0, 8);
    from.destroy();
}

/// How a frame is run.
#[derive(Clone, Copy, Debug)]
enum Way {
    Plain,
    Timed,
    PassByPass,
}

/// What a frame of the graph answered, and the token of its recording.
struct Frame {
    answer: Result<Vec<PassTime>, GraphExecuteError>,
    token: GraphSubmission,
}

impl Frame {
    fn was_refused(&self) -> bool {
        let refused = matches!(self.answer, Err(GraphExecuteError::SubmissionRefused));
        refused && !self.token.pending() && !self.token.accepted()
    }

    fn was_taken(&self) -> bool {
        self.answer.is_ok() && self.token.accepted()
    }
}

struct Stage {
    device: Device,
    queue: Queue,
    executor: GraphExecutor,
    spoil: Arc<AtomicBool>,
}

impl Stage {
    fn new(features: wgpu::Features) -> Option<Self> {
        let (device, queue) = device(features)?;
        let spoil = Arc::new(AtomicBool::new(false));
        let executor = spoilable(&device, &spoil);
        Some(Self {
            device,
            queue,
            executor,
            spoil,
        })
    }

    /// Runs frame `number`.
    fn frame(&mut self, way: Way, number: u64) -> Frame {
        let (textures, buffers) = (HashMap::new(), HashMap::new());
        let token = GraphSubmission::default();
        let mut imports = GraphImports::new(&textures, &buffers);
        imports.submitted = Some(&token);
        let timer = self.executor.timer_mut();
        timer.begin_frame(number);
        timer.add_step("prepare", Duration::from_micros(1));
        let (device, queue) = (&self.device, &self.queue);
        let answer = match way {
            Way::PassByPass => self.executor.measure_with_imports(device, queue, &imports),
            Way::Plain | Way::Timed => self
                .executor
                .execute_with_imports(device, queue, &imports)
                .map(|()| Vec::new()),
        };
        Frame { answer, token }
    }

    /// Runs frame `number` with a pass that spoils it. The error of the library is caught, as
    /// by a program that goes on after it.
    fn spoiled_frame(&mut self, way: Way, number: u64) -> Frame {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.spoil.store(true, Ordering::Relaxed);
        let frame = self.frame(way, number);
        self.spoil.store(false, Ordering::Relaxed);
        let error = pollster::block_on(scope.pop());
        assert!(error.is_some(), "the library refused the frame");
        frame
    }
}

// REQ-RND-107, criteria 1 and 2
#[test]
fn req_rnd_107_a_refused_frame_is_an_error_of_the_graph_and_is_not_counted() {
    for way in [Way::Plain, Way::Timed, Way::PassByPass] {
        let Some(mut stage) = Stage::new(wgpu::Features::empty()) else {
            return;
        };
        stage.executor.timer_mut().set_on(matches!(way, Way::Timed));
        assert!(stage.frame(way, 0).was_taken(), "{way:?}: a frame");
        assert_eq!(stage.executor.frame_index(), 1, "{way:?}");

        // One frame is refused, and the device lives on.
        assert!(
            stage.spoiled_frame(way, 1).was_refused(),
            "{way:?}: spoiled"
        );
        assert_eq!(stage.executor.frame_index(), 1, "{way:?}: not counted");
        assert!(stage.frame(way, 1).was_taken(), "{way:?}: the frame after");
        assert_eq!(stage.executor.frame_index(), 2, "{way:?}");

        // The device is gone: every frame is refused.
        stage.device.destroy();
        for _ in 0..2 {
            assert!(stage.frame(way, 2).was_refused(), "{way:?}: no device");
            assert_eq!(stage.executor.frame_index(), 2, "{way:?}: not counted");
        }
    }
}

/// The numbers of the frames whose reports arrive while the frames from `from` to `to` run,
/// with a wait for the GPU after each, and whether each report has the GPU time of the work.
fn reports(stage: &mut Stage, frames: std::ops::Range<u64>) -> Vec<(u64, bool)> {
    let mut found = Vec::new();
    for number in frames {
        assert!(stage.frame(Way::Timed, number).was_taken());
        wait(&stage.device);
        let Some(times) = stage.executor.timer().last() else {
            continue;
        };
        // The other pass records nothing for the GPU in these frames.
        let work = times.passes.iter().find(|pass| pass.name == "work");
        let on_gpu = work
            .expect("the pass of work is in the report")
            .gpu
            .is_some();
        assert_eq!(times.steps.len(), 1, "the step of its own frame alone");
        if found.last() != Some(&(times.frame, on_gpu)) {
            found.push((times.frame, on_gpu));
        }
    }
    found
}

/// A refused frame has no report, and the frames after it have theirs. Before the repair the
/// timer took the refused frame as one that ran, and its report arrived like any other.
fn the_timer_takes_nothing_of_a_refused_frame(features: wgpu::Features) {
    let Some(mut stage) = Stage::new(features) else {
        return;
    };
    stage.executor.timer_mut().set_on(true);
    let before = reports(&mut stage, 0..2);
    assert!(before.iter().all(|report| report.0 < 2), "{before:?}");

    let refused = 2..2 + 2 * FRAMES_IN_FLIGHT as u64;
    for number in refused.clone() {
        assert!(stage.spoiled_frame(Way::Timed, number).was_refused());
        let last = stage.executor.timer().last().map(|times| times.frame);
        assert!(last.is_none_or(|frame| frame < 2), "a report of {last:?}");
    }

    let after = reports(&mut stage, refused.end..refused.end + 6);
    let gpu_times = !features.is_empty();
    assert!(
        after.iter().all(|report| !refused.contains(&report.0)),
        "a refused frame has a report: {after:?}"
    );
    assert!(
        after.contains(&(refused.end, gpu_times)),
        "the frame after the refused ones has its report: {after:?}"
    );

    // Without a device nothing arrives any more, and nothing is taken for a report.
    stage.device.destroy();
    let last = stage.executor.timer().last().map(|times| times.frame);
    assert!(stage.frame(Way::Timed, 99).was_refused());
    let now = stage.executor.timer().last().map(|times| times.frame);
    assert_eq!(now, last, "a frame without a device has no report");
}

// REQ-RND-107, criterion 3
#[test]
fn req_rnd_107_the_timer_takes_nothing_of_a_refused_frame_without_gpu_timers() {
    the_timer_takes_nothing_of_a_refused_frame(wgpu::Features::empty());
}

// REQ-RND-107, criterion 3
#[test]
fn req_rnd_107_the_timer_takes_nothing_of_a_refused_frame_with_timestamps_of_passes() {
    the_timer_takes_nothing_of_a_refused_frame(wgpu::Features::TIMESTAMP_QUERY);
}

// REQ-RND-107, criterion 3
#[test]
fn req_rnd_107_the_timer_takes_nothing_of_a_refused_frame_with_timestamps_in_encoders() {
    the_timer_takes_nothing_of_a_refused_frame(GPU_TIMER_FEATURES);
}
