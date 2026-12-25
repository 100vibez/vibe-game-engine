//! How long the passes of a frame take on the CPU and on the GPU (REQ-RND-014).
//!
//! Every [`GraphExecutor`](crate::graph::GraphExecutor) has a [`PassTimer`]. It is off until
//! it is switched on, and can be switched at any time. While it is on, the executor notes for
//! every pass of the graph how long the CPU took to record it, and has GPU
//! timestamps written between the passes or by the passes themselves (below). Nothing that it adds
//! draws, so the picture is the same with the timer on or off.
//!
//! The timestamps are copied into a buffer, with the frame or after it, and the buffer is mapped
//! when the GPU has finished.
//! The timer looks for finished frames at the start of a later frame, and never waits for the
//! GPU. A report ([`FrameTimes`]) therefore arrives some frames after the frame that it
//! describes, and names that frame. At most [`FRAMES_IN_FLIGHT`] frames are measured at once;
//! a frame that starts while all of them are still on the GPU gets no report.
//!
//! # Without GPU timers
//!
//! GPU times need the device feature [`wgpu::Features::TIMESTAMP_QUERY`]. With
//! [`wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS`] too, the timestamps are written between
//! the passes. With only the first, as on Apple GPUs, each render and compute pass writes its
//! own at its start and its end ([`TimedEncoder`]), and they are copied after the frame. A device
//! without the first has no GPU timers: the GPU time of every pass is `None`, not zero, and
//! the report is ready as soon as the frame has been recorded. [`GPU_TIMER_FEATURES`] are the
//! features to ask for when the device is created.
//!
//! # What a GPU time means
//!
//! It is the time that the pass added to the frame. With timestamps between the passes, that is
//! the time between the one before the pass and the one after it. With those of the passes
//! themselves, it is the time in which the pass ran and no pass that ended before it did. A GPU
//! may run passes at the same time, and that time belongs to the first that ends.
//!
//! Without timestamps between the passes, only render and compute passes that start with
//! [`TimedEncoder`] and have work are measured. Copies, clears and builds of acceleration
//! structures are not. A pass of the graph with none of the first has `None`, and so has one whose
//! timestamps are not valid. What is not measured is still work for the GPU: a pass that runs
//! beside it gets that time.
//!
//! A pass that is made of several render or compute passes is measured as a whole.

mod gpu;
mod passes;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use wgpu::{CommandEncoder, Device, Queue};

use crate::graph::PassHook;

pub use gpu::FRAMES_IN_FLIGHT;
pub use passes::TimedEncoder;

/// The device features that GPU times use, if the adapter has them.
pub const GPU_TIMER_FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// The CPU time of a step of a frame before the passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedStep {
    /// What the step does.
    pub name: &'static str,
    /// How long the CPU took.
    pub cpu: Duration,
}

/// The times of one pass of the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedPass {
    /// The name of the pass in the graph.
    pub name: String,
    /// How long the CPU took to record the pass.
    pub cpu: Duration,
    /// How long the GPU took to run it, or `None` where that is not known. See the
    /// [module](self).
    pub gpu: Option<Duration>,
}

/// The times of one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameTimes {
    /// The number of the frame that the times are of.
    pub frame: u64,
    /// The steps before the passes, in the order in which they ran.
    pub steps: Vec<TimedStep>,
    /// The passes, in the order in which they ran.
    pub passes: Vec<TimedPass>,
}

/// Measures the passes of the frames of one executor. See the [module](self).
#[derive(Debug, Default)]
pub struct PassTimer {
    on: bool,
    /// The number of the next frame.
    frame: u64,
    /// The steps of the next frame.
    steps: Vec<TimedStep>,
    gpu: gpu::GpuTimes,
    last: Option<FrameTimes>,
}

impl PassTimer {
    /// Creates a timer that is off.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the passes are measured.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Switches measuring on or off. Switching it off forgets the frames that were measured.
    pub fn set_on(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        if !on {
            self.steps.clear();
            self.gpu.forget();
            self.last = None;
        }
    }

    /// Starts the next frame with its number, and forgets steps that were added before.
    /// Without this, frames are numbered from 0 in the order in which they run.
    pub fn begin_frame(&mut self, frame: u64) {
        self.frame = frame;
        self.steps.clear();
    }

    /// Adds the CPU time of a step before the passes to the next frame. Does nothing while
    /// the timer is off.
    pub fn add_step(&mut self, name: &'static str, cpu: Duration) {
        if self.on {
            self.steps.push(TimedStep { name, cpu });
        }
    }

    /// Returns the report of the last frame whose times are known, if any.
    #[must_use]
    pub fn last(&self) -> Option<&FrameTimes> {
        self.last.as_ref()
    }

    /// Collects frames that the GPU has finished, and starts to record a frame of `passes`
    /// passes.
    pub(crate) fn start_frame(
        &mut self,
        device: &Device,
        queue: &Queue,
        passes: usize,
    ) -> FrameRecording {
        if let Some(report) = self.gpu.collect(device, queue) {
            self.last = Some(report);
        }
        let report = FrameTimes {
            frame: self.frame,
            steps: std::mem::take(&mut self.steps),
            passes: Vec::with_capacity(passes),
        };
        let stamps = u32::try_from(passes + 1).unwrap_or(u32::MAX);
        FrameRecording {
            report,
            started: None,
            gpu: self.gpu.begin(device, queue, stamps),
        }
    }

    /// Takes a frame whose commands were submitted.
    pub(crate) fn finish_frame(&mut self, recording: FrameRecording) {
        self.frame = self.frame.wrapping_add(1);
        match recording.gpu {
            gpu::Stamps::None => self.last = Some(recording.report),
            gpu::Stamps::Busy => {}
            gpu::Stamps::Writing(writing) => self.gpu.submitted(writing, recording.report),
        }
    }
}

/// The times of a frame while its passes are recorded.
pub(crate) struct FrameRecording {
    report: FrameTimes,
    started: Option<Instant>,
    gpu: gpu::Stamps,
}

impl FrameRecording {
    /// Writes the last timestamp, and the commands that bring the timestamps to the CPU.
    pub(crate) fn end(&mut self, encoder: &mut CommandEncoder) {
        if let gpu::Stamps::Writing(writing) = &mut self.gpu {
            writing.end(encoder);
        }
    }
}

impl PassHook for FrameRecording {
    fn before_pass(&mut self, encoder: &mut CommandEncoder) {
        if let gpu::Stamps::Writing(writing) = &mut self.gpu {
            writing.before_pass(encoder);
        }
        self.started = Some(Instant::now());
    }

    fn after_pass(
        &mut self,
        name: &str,
        _device: &Device,
        _queue: &Queue,
        _encoder: &mut CommandEncoder,
    ) {
        let cpu = self.started.take().map_or(Duration::ZERO, |s| s.elapsed());
        if let gpu::Stamps::Writing(writing) = &mut self.gpu {
            writing.after_pass();
        }
        self.report.passes.push(TimedPass {
            name: name.to_string(),
            cpu,
            gpu: None,
        });
    }
}

/// The time of `ticks` of the timestamps, of which each takes `period` nanoseconds.
fn time_of(ticks: u64, period: f32) -> Duration {
    let nanos = (ticks as f64 * f64::from(period)).round();
    Duration::from_nanos(nanos as u64)
}

/// Gives each pass the time between its timestamp and the next one. `period` is the number of
/// nanoseconds per tick of the timestamps.
fn fill_gpu_times(passes: &mut [TimedPass], stamps: &[u64], period: f32) {
    for (pass, pair) in passes.iter_mut().zip(stamps.windows(2)) {
        pass.gpu = Some(time_of(pair[1].saturating_sub(pair[0]), period));
    }
}
