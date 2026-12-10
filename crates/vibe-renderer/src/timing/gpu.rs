//! GPU timestamps of the passes, and reading them back without waiting.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use wgpu::{CommandEncoder, Device, Queue};

use super::{fill_gpu_times, FrameTimes};
use crate::work::CountedDevice;

/// The most frames whose timestamps are on their way to the CPU at once.
pub const FRAMES_IN_FLIGHT: usize = 4;

/// Bytes of one timestamp.
const STAMP_BYTES: u64 = wgpu::QUERY_SIZE as u64;

const WAITING: u8 = 0;
const READY: u8 = 1;
const FAILED: u8 = 2;

/// How the device writes timestamps between passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writer {
    /// It has no GPU timers.
    None,
    /// At the start of an empty compute pass.
    EmptyPass,
    /// Into the command encoder.
    Encoder,
}

impl Writer {
    fn of(features: wgpu::Features) -> Self {
        if !features.contains(wgpu::Features::TIMESTAMP_QUERY) {
            Self::None
        } else if features.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) {
            Self::Encoder
        } else {
            Self::EmptyPass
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
        }
    }

    /// Reads the timestamps of a mapped slot, and unmaps it.
    fn read(&self, count: u32) -> Option<Vec<u64>> {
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
}

impl Writing {
    /// Writes the next timestamp.
    pub(super) fn stamp(&mut self, encoder: &mut CommandEncoder) {
        if self.written >= self.slot.capacity {
            return;
        }
        let index = self.written;
        self.written += 1;
        if self.writer == Writer::Encoder {
            encoder.write_timestamp(&self.slot.queries, index);
            return;
        }
        encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Pass Timestamp"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.slot.queries,
                beginning_of_pass_write_index: Some(index),
                end_of_pass_write_index: None,
            }),
        });
    }

    /// Writes the last timestamp, copies all into the buffer that is read, and maps it when
    /// the GPU has finished.
    pub(super) fn end(&mut self, encoder: &mut CommandEncoder) {
        self.stamp(encoder);
        let slot = &self.slot;
        let bytes = u64::from(self.written) * STAMP_BYTES;
        encoder.resolve_query_set(&slot.queries, 0..self.written, &slot.resolved, 0);
        encoder.copy_buffer_to_buffer(&slot.resolved, 0, &slot.read, 0, bytes);
        slot.state.store(WAITING, Ordering::Release);
        let state = Arc::clone(&slot.state);
        encoder.map_buffer_on_submit(&slot.read, wgpu::MapMode::Read, ..bytes, move |result| {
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
    report: FrameTimes,
}

/// The GPU side of a [`PassTimer`](super::PassTimer).
#[derive(Debug, Default)]
pub(super) struct GpuTimes {
    writer: Option<Writer>,
    /// Nanoseconds per tick.
    period: f32,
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
        })
    }

    /// Takes a frame whose commands were submitted.
    pub(super) fn submitted(&mut self, writing: Writing, report: FrameTimes) {
        self.in_flight.push_back(InFlight {
            slot: writing.slot,
            written: writing.written,
            report,
        });
    }

    /// Returns the report of the newest frame that the GPU has finished since the last call,
    /// without waiting for the GPU.
    pub(super) fn collect(&mut self, device: &Device) -> Option<FrameTimes> {
        if self.in_flight.is_empty() {
            return None;
        }
        if let Err(err) = device.poll(wgpu::PollType::Poll) {
            log::warn!("Polling the GPU for pass times failed: {err}");
        }
        let mut newest = None;
        while let Some(frame) = self.in_flight.front() {
            let state = frame.slot.state.load(Ordering::Acquire);
            if state == WAITING {
                break;
            }
            let mut frame = self.in_flight.pop_front().expect("a frame is in flight");
            if state == FAILED {
                continue;
            }
            if let Some(stamps) = frame.slot.read(frame.written) {
                fill_gpu_times(&mut frame.report.passes, &stamps, self.period);
                newest = Some(frame.report);
                self.free.push(frame.slot);
            }
        }
        newest
    }

    /// Forgets the frames that are on their way.
    pub(super) fn forget(&mut self) {
        self.in_flight.clear();
        self.free.clear();
    }
}
