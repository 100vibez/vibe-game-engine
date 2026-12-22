//! Actual pass timestamp pairs, resolved only after the measured submission completes.
use std::time::Instant;
use vibe_renderer::timing::with_shadow_benchmark_queries;
use vibe_renderer::work::CountedDevice;

use super::{block_marker, now_ms, Harness, PERIOD, SAMPLES, WARM};

struct PassTimes {
    trace: f64,
    horizontal: f64,
    vertical: f64,
    resolve: f64,
    ray: f64,
    motion: f64,
}

struct Queries {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    last_tick: u64,
}

impl Queries {
    fn new(device: &wgpu::Device) -> Self {
        assert!(device.features().contains(wgpu::Features::TIMESTAMP_QUERY));
        let buffer = |usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Sized lamp benchmark timestamps"),
                size: 12 * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Sized lamp actual pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 12,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            last_tick: 0,
        }
    }

    fn read(&mut self, h: &Harness, object_drawn: bool) -> PassTimes {
        let (device, queue) = (&h.state.context.device, &h.state.context.queue);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.set, 0..12, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, 96);
        let (send, receive) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&self.read, wgpu::MapMode::Read, .., move |result| {
            let _ = send.send(result);
        });
        queue
            .submit([encoder.finish()])
            .expect("timestamp read submitted");
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("timestamp resolve complete");
        receive
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("timestamp mapping")
            .expect("readable timestamps");
        let view = self
            .read
            .slice(..)
            .get_mapped_range()
            .expect("mapped timestamps");
        let stamps: &[u64] = bytemuck::cast_slice(&view);
        let (times, last) = pass_times(
            stamps,
            f64::from(queue.get_timestamp_period()),
            self.last_tick,
            object_drawn,
        );
        self.last_tick = last;
        drop(view);
        self.read.unmap();
        times
    }
}

fn pass_times(stamps: &[u64], period: f64, last_tick: u64, object_drawn: bool) -> (PassTimes, u64) {
    let ms = |start: usize, end: usize| {
        assert!(
            stamps[start] > last_tick && stamps[end] > stamps[start] && stamps[end] != u64::MAX,
            "invalid GPU counters {stamps:?}"
        );
        let time = (stamps[end] - stamps[start]) as f64 * period * 1e-6;
        assert!(time.is_finite() && time > 0.0, "invalid GPU time {time}");
        time
    };
    let motion_end = if object_drawn { 3 } else { 1 };
    let times = PassTimes {
        trace: ms(4, 5),
        horizontal: ms(6, 7),
        vertical: ms(8, 9),
        resolve: ms(10, 11),
        ray: ms(4, 11),
        motion: ms(0, motion_end),
    };
    let last = stamps[11].max(stamps[motion_end]);
    (times, last)
}

pub(super) fn measure(h: &mut Harness, name: &str, paced: bool, step: impl Fn(&mut Harness, u32)) {
    h.warm();
    let mut queries = Queries::new(&h.state.context.device);
    block_marker("start", name);
    for i in 0..WARM + SAMPLES {
        let begin = Instant::now();
        let stamp = now_ms();
        step(h, i as u32);
        let frame = h.state.frame_index();
        let object_drawn = with_shadow_benchmark_queries(&queries.set, || h.draw());
        // Metal must complete the measured submission before resolving its timestamps.
        h.state
            .context
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("measured frame complete");
        let frame_ms = begin.elapsed().as_secs_f64() * 1000.0;
        let times = queries.read(h, object_drawn);
        let elapsed = begin.elapsed().as_secs_f64() * 1000.0;
        if i >= WARM {
            report(name, frame, stamp, frame_ms, elapsed, &times);
        }
        if paced {
            std::thread::sleep(PERIOD.saturating_sub(begin.elapsed()));
        }
    }
    block_marker("end", name);
}

fn report(name: &str, frame: u64, stamp: u128, frame_ms: f64, elapsed: f64, times: &PassTimes) {
    let PassTimes {
        trace,
        horizontal,
        vertical,
        resolve,
        ray,
        motion,
    } = *times;
    let combined = ray + motion;
    // Keep the existing aggregate rows, including the diagnostic resolve overhead in elapsed.
    println!("TIMING,{name},{frame},{stamp},{elapsed:.4},{ray:.4},{motion:.4},unmeasured");
    println!(
        "SPLIT,{name},{frame},{stamp},{frame_ms:.4},{elapsed:.4},{motion:.4},{trace:.4},{horizontal:.4},{vertical:.4},{resolve:.4},{ray:.4},{combined:.4}"
    );
}
