//! GPU timestamps of the passes, and reading them back without waiting.

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use wgpu::{CommandEncoder, Device, Queue};

use super::{fill_gpu_times, passes, time_of, FrameTimes};
use crate::work::CountedDevice;

/// The most frames whose timestamps are on their way to the CPU at once.
pub const FRAMES_IN_FLIGHT: usize = 4;

/// Bytes of one timestamp.
const STAMP_BYTES: u64 = wgpu::QUERY_SIZE as u64;

/// Timestamps of a frame whose passes write their own: two for each of 512 passes.
const PASS_STAMPS: u32 = 1024;

const WAITING: u8 = 0;
/// The buffer with the timestamps can be read.
const READY: u8 = 1;
const FAILED: u8 = 2;
/// The GPU has finished the frame, and its timestamps can be copied.
const DRAWN: u8 = 3;

/// How the device writes timestamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writer {
    /// It has no GPU timers.
    None,
    /// At the start and the end of each render and compute pass.
    Passes,
    /// Into the command encoder, between the passes of the graph.
    Encoder,
}

impl Writer {
    fn of(features: wgpu::Features) -> Self {
        if !features.contains(wgpu::Features::TIMESTAMP_QUERY) {
            Self::None
        } else if features.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) {
            Self::Encoder
        } else {
            Self::Passes
        }
    }
}

/// The timestamps of one frame and the buffers that bring them to the CPU.
#[derive(Debug)]
struct Slot {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    capacity: u32,
    state: Arc<AtomicU8>,
    /// The latest time that its last frame can have written.
    newest: u64,
}

impl Slot {
    fn new(device: &Device, capacity: u32) -> Self {
        let capacity = capacity.min(wgpu::QUERY_SET_MAX_QUERIES);
        let size = u64::from(capacity) * STAMP_BYTES;
        let buffer = |label, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Pass Timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: capacity,
            }),
            resolved: buffer(
                "Pass Timestamps Resolved",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: buffer(
                "Pass Timestamps Read",
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            ),
            capacity,
            state: Arc::new(AtomicU8::new(WAITING)),
            newest: 0,
        }
    }

    /// Reads the timestamps of a mapped slot, and unmaps it.
    fn read(&self, count: u32) -> Option<Vec<u64>> {
        if count == 0 {
            return Some(Vec::new());
        }
        let bytes = u64::from(count) * STAMP_BYTES;
        let stamps = {
            let view = self.read.slice(..bytes).get_mapped_range().ok()?;
            let (chunks, _) = view.as_chunks::<8>();
            chunks
                .iter()
                .map(|chunk| u64::from_le_bytes(*chunk))
                .collect()
        };
        self.read.unmap();
        Some(stamps)
    }
}

/// What a frame does about GPU times.
pub(super) enum Stamps {
    /// The device has no GPU timers.
    None,
    /// All slots are still on their way; the frame gets no report.
    Busy,
    /// The frame writes timestamps.
    Writing(Writing),
}

/// Writes the timestamps of one frame.
pub(super) struct Writing {
    slot: Slot,
    writer: Writer,
    written: u32,
    /// The timestamps of each pass of the graph, if its passes write their own.
    ranges: Vec<Range<u32>>,
}

impl Writing {
    /// Before a pass of the graph is recorded.
    pub(super) fn before_pass(&mut self, encoder: &mut CommandEncoder) {
        match self.writer {
            Writer::Passes => passes::enter(&self.slot.queries, self.written, self.slot.capacity),
            _ => self.stamp(encoder),
        }
    }

    /// After a pass of the graph was recorded.
    pub(super) fn after_pass(&mut self) {
        if self.writer == Writer::Passes {
            let first = self.written;
            self.written = passes::leave().unwrap_or(first);
            self.ranges.push(first..self.written);
        }
    }

    /// Writes the next timestamp into the encoder.
    fn stamp(&mut self, encoder: &mut CommandEncoder) {
        if self.written < self.slot.capacity {
            encoder.write_timestamp(&self.slot.queries, self.written);
            self.written += 1;
        }
    }

    /// Ends the frame. Timestamps between the passes come to the CPU with the frame itself.
    /// Those of the passes are copied when the GPU has finished it: on Apple GPUs, a copy in the
    /// same submission gets some of them from an earlier frame.
    pub(super) fn end(&mut self, encoder: &mut CommandEncoder) {
        self.slot.state.store(WAITING, Ordering::Release);
        if self.writer == Writer::Passes {
            let state = Arc::clone(&self.slot.state);
            encoder.on_submitted_work_done(move || state.store(DRAWN, Ordering::Release));
            return;
        }
        self.stamp(encoder);
        self.slot.copy(encoder, self.written);
    }
}

impl Slot {
    /// Copies the first `count` timestamps into the buffer that is read, and maps it when the
    /// GPU has finished.
    fn copy(&self, encoder: &mut CommandEncoder, count: u32) {
        let bytes = u64::from(count) * STAMP_BYTES;
        encoder.resolve_query_set(&self.queries, 0..count, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, bytes);
        self.state.store(WAITING, Ordering::Release);
        let state = Arc::clone(&self.state);
        encoder.map_buffer_on_submit(&self.read, wgpu::MapMode::Read, ..bytes, move |result| {
            let done = if result.is_ok() { READY } else { FAILED };
            state.store(done, Ordering::Release);
        });
    }
}

/// A frame whose timestamps are on their way to the CPU.
#[derive(Debug)]
struct InFlight {
    slot: Slot,
    written: u32,
    ranges: Vec<Range<u32>>,
    report: FrameTimes,
}

impl InFlight {
    /// Copies the timestamps if the GPU has just finished the frame.
    fn fetch(&self, device: &Device, queue: &Queue) {
        if self.slot.state.load(Ordering::Acquire) != DRAWN {
            return;
        }
        if self.written == 0 {
            // No pass of the GPU ran, so there is nothing to copy.
            self.slot.state.store(READY, Ordering::Release);
            return;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Pass Timestamps"),
        });
        self.slot.copy(&mut encoder, self.written);
        // In a browser, `submit` returns nothing also when all is well. A copy that fails there
        // ends in the callback of the mapping.
        let submitted = queue.submit([encoder.finish()]).is_some();
        if !submitted && !cfg!(target_arch = "wasm32") {
            self.slot.state.store(FAILED, Ordering::Release);
        }
    }
}

/// The GPU side of a [`PassTimer`](super::PassTimer).
#[derive(Debug, Default)]
pub(super) struct GpuTimes {
    writer: Option<Writer>,
    /// Nanoseconds per tick.
    period: f32,
    /// The latest end of a pass so far, where the passes write their own timestamps.
    ended: u64,
    free: Vec<Slot>,
    in_flight: VecDeque<InFlight>,
}

impl GpuTimes {
    /// Starts the timestamps of a frame with `stamps` timestamps.
    pub(super) fn begin(&mut self, device: &Device, queue: &Queue, stamps: u32) -> Stamps {
        let writer = *self
            .writer
            .get_or_insert_with(|| Writer::of(device.features()));
        if writer == Writer::None {
            return Stamps::None;
        }
        self.period = queue.get_timestamp_period();
        let stamps = match writer {
            Writer::Passes => PASS_STAMPS,
            _ => stamps,
        };
        let slot = match self.free.pop() {
            Some(slot) if slot.capacity >= stamps => slot,
            Some(_) => Slot::new(device, stamps),
            None if self.in_flight.len() < FRAMES_IN_FLIGHT => Slot::new(device, stamps),
            None => return Stamps::Busy,
        };
        Stamps::Writing(Writing {
            slot,
            writer,
            written: 0,
            ranges: Vec::new(),
        })
    }

    /// Takes a frame whose commands were submitted.
    pub(super) fn submitted(&mut self, writing: Writing, report: FrameTimes) {
        self.in_flight.push_back(InFlight {
            slot: writing.slot,
            written: writing.written,
            ranges: writing.ranges,
            report,
        });
    }

    /// Returns the report of the newest frame that the GPU has finished since the last call,
    /// without waiting for the GPU.
    pub(super) fn collect(&mut self, device: &Device, queue: &Queue) -> Option<FrameTimes> {
        if self.in_flight.is_empty() {
            return None;
        }
        if let Err(err) = device.poll(wgpu::PollType::Poll) {
            log::warn!("Polling the GPU for pass times failed: {err}");
        }
        for frame in &self.in_flight {
            frame.fetch(device, queue);
        }
        let mut newest = None;
        while let Some(frame) = self.in_flight.front() {
            let state = frame.slot.state.load(Ordering::Acquire);
            if state == WAITING || state == DRAWN {
                break;
            }
            let mut frame = self.in_flight.pop_front().expect("a frame is in flight");
            if state == FAILED {
                continue;
            }
            if let Some(stamps) = frame.slot.read(frame.written) {
                self.fill(&mut frame, &stamps);
                newest = Some(frame.report);
                self.free.push(frame.slot);
            }
        }
        newest
    }

    /// Gives the passes of a frame their GPU times.
    fn fill(&mut self, frame: &mut InFlight, stamps: &[u64]) {
        let timed = &mut frame.report.passes;
        if self.writer != Some(Writer::Passes) {
            fill_gpu_times(timed, stamps, self.period);
            return;
        }
        let written = passes::Written {
            stamps,
            older: frame.slot.newest,
            ended: self.ended,
        };
        let (added, ended) = written.added(&frame.ranges);
        for (pass, ticks) in timed.iter_mut().zip(added) {
            pass.gpu = ticks.map(|ticks| time_of(ticks, self.period));
        }
        self.ended = ended;
        frame.slot.newest = written.newest();
    }

    /// Forgets the frames that are on their way.
    pub(super) fn forget(&mut self) {
        self.in_flight.clear();
        self.free.clear();
        self.ended = 0;
    }
}
