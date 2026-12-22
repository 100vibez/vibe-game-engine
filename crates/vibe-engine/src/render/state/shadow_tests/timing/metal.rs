//! Actual pass timestamp pairs, resolved only after the measured submission completes.
use std::time::Instant;
use vibe_renderer::timing::with_shadow_benchmark_queries;
use vibe_renderer::work::CountedDevice;

use super::{block_marker, now_ms, Harness, PERIOD, SAMPLES, WARM};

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
                size: 6 * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Sized lamp actual pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 6,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            last_tick: 0,
        }
    }

    fn read(&mut self, h: &Harness, object_drawn: bool) -> (f64, f64) {
        let (device, queue) = (&h.state.context.device, &h.state.context.queue);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("measured frame complete");
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&self.set, 0..6, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, 48);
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
        let period = f64::from(queue.get_timestamp_period());
        let ms = |start: usize, end: usize| {
            assert!(
                stamps[start] > self.last_tick
                    && stamps[end] > stamps[start]
                    && stamps[end] != u64::MAX,
                "invalid GPU counters {stamps:?}"
            );
            let time = (stamps[end] - stamps[start]) as f64 * period * 1e-6;
            assert!(time.is_finite() && time > 0.0, "invalid GPU time {time}");
            time
        };
        let times = (ms(4, 5), ms(0, if object_drawn { 3 } else { 1 }));
        self.last_tick = stamps[5].max(stamps[if object_drawn { 3 } else { 1 }]);
        drop(view);
        self.read.unmap();
        times
    }
}

pub(super) fn measure(h: &mut Harness, name: &str, step: impl Fn(&mut Harness, u32)) {
    h.warm();
    let mut queries = Queries::new(&h.state.context.device);
    block_marker("start", name);
    for i in 0..WARM + SAMPLES {
        let begin = Instant::now();
        let stamp = now_ms();
        step(h, i as u32);
        let frame = h.state.frame_index();
        let object_drawn = with_shadow_benchmark_queries(&queries.set, || h.draw());
        let (ray, motion) = queries.read(h, object_drawn);
        let elapsed = begin.elapsed().as_secs_f64() * 1000.0;
        if i >= WARM {
            // The test measures actual ray and motion passes, not the whole graph on Metal.
            println!("TIMING,{name},{frame},{stamp},{elapsed:.4},{ray:.4},{motion:.4},unmeasured");
        }
        std::thread::sleep(PERIOD.saturating_sub(begin.elapsed()));
    }
    block_marker("end", name);
}
