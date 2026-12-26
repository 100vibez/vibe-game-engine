//! Tests of the pass timer (REQ-RND-014). They look at which times there are, and only the two
//! `times_*_follow_the_work` at the size of those from a GPU. The GPU tests make their own device,
//! with or without GPU timers, and are skipped where there is no adapter or the adapter lacks the
//! timers that a test needs.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::graph::{
    ComputePassBuilder, GraphExecutor, GraphImports, RenderGraph, RenderPassBuilder,
};
use crate::work::CountedDevice;

const PASSES: [&str; 3] = ["clear", "work", "clear again"];

#[test]
fn a_pass_takes_the_time_between_its_timestamp_and_the_next() {
    let mut passes: Vec<TimedPass> = ["a", "b", "c"]
        .iter()
        .map(|name| TimedPass {
            name: (*name).to_string(),
            cpu: Duration::ZERO,
            gpu: None,
        })
        .collect();
    fill_gpu_times(&mut passes, &[100, 140, 140, 90], 2.5);
    let gpu: Vec<_> = passes.iter().map(|pass| pass.gpu).collect();
    assert_eq!(
        gpu,
        [
            Some(Duration::from_nanos(100)),
            Some(Duration::ZERO),
            // A timestamp before the one of the pass gives no time, not a huge one.
            Some(Duration::ZERO),
        ]
    );
}

fn added(stamps: &[u64], ranges: &[std::ops::Range<u32>]) -> Vec<Option<u64>> {
    let (older, ended) = (90, 95);
    let written = passes::Written {
        stamps,
        older,
        ended,
    };
    written.added(ranges).0
}

#[test]
fn a_pass_takes_the_time_that_it_adds_to_those_that_ended_before_it() {
    // The second starts early, the third ends before it, and the fourth has two parts.
    let stamps = [100, 140, 130, 160, 135, 150, 170, 180, 200, 210];
    let ranges = [0..2, 2..4, 4..6, 6..10];
    let times = [Some(40), Some(10), Some(10), Some(20)];
    assert_eq!(added(&stamps, &ranges), times);
    // The first of the graph runs last, as a pass may on which nothing else waits.
    let stamps = [300, 310, 100, 140, 110, 160];
    let times = [Some(10), Some(40), Some(20)];
    assert_eq!(added(&stamps, &[0..2, 2..4, 4..6]), times);
    // A pass that contains another keeps the time before the other started, and the time between
    // two that it contains.
    let inside = [100, 1100, 1000, 1050];
    assert_eq!(added(&inside, &[0..2, 2..4]), [Some(950), Some(50)]);
    let inside = [100, 200, 110, 120, 150, 160, 155, 170];
    let times = [Some(70), Some(10), Some(10), Some(10)];
    assert_eq!(added(&inside, &[0..2, 2..4, 4..6, 6..8]), times);
    // A pass that began while the frame before still ran.
    assert_eq!(added(&[92, 100], std::slice::from_ref(&(0..2))), [Some(5)]);
}

// #1281: timestamps that the GPU did not write must not look like a time.
#[test]
fn a_pass_without_valid_timestamps_has_no_time() {
    // Never written, left from an earlier frame, backwards, failed, half written, no pass, and
    // more than there are.
    let stamps = [0, 0, 70, 80, 300, 290, 300, u64::MAX, 0, 300];
    let ranges = [0..2, 2..4, 4..6, 6..8, 8..10, 4..4, 8..12];
    assert_eq!(added(&stamps, &ranges), [None; 7]);
    // One part had no work, and the other has a time.
    assert_eq!(
        added(&[0, 0, 100, 140], std::slice::from_ref(&(0..4))),
        [Some(40)]
    );
}

#[test]
fn the_timer_is_off_at_first_and_forgets_when_switched_off() {
    let mut timer = PassTimer::new();
    assert!(!timer.is_on());
    timer.add_step("read", Duration::from_millis(1));
    assert!(timer.steps.is_empty(), "nothing is noted while off");

    timer.set_on(true);
    timer.add_step("read", Duration::from_millis(1));
    timer.last = Some(FrameTimes::default());
    timer.set_on(false);
    assert!(timer.steps.is_empty());
    assert!(timer.last().is_none());
}

/// A device with the given features, as far as the adapter has them.
fn device(features: wgpu::Features) -> Option<(Device, Queue)> {
    crate::test_gpu::keep_driver_loaded();
    let instance = crate::RenderContext::instance().unwrap_or_else(|error| panic!("{error}"));
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }));
    let Ok(adapter) = adapter else {
        assert!(
            std::env::var_os("VIBE_REQUIRE_GPU").is_none(),
            "no GPU adapter"
        );
        eprintln!("skipped: no GPU adapter");
        return None;
    };
    if !adapter.features().contains(features) {
        eprintln!("skipped: the adapter lacks {features:?}");
        return None;
    }
    let descriptor = wgpu::DeviceDescriptor {
        label: Some("Pass Timer Test"),
        required_features: features,
        ..Default::default()
    };
    pollster::block_on(adapter.request_device(&descriptor)).ok()
}

/// Work for the GPU whose size is known. Each step reads what the one before it wrote, so they
/// cannot run at the same time.
struct Work {
    device: Device,
    module: wgpu::ShaderModule,
    data: wgpu::Buffer,
}

/// A part of the work, as many times a unit of it as was asked for.
#[derive(Clone)]
struct Step {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
}

const WORK: &str = "
@group(0) @binding(0) var<storage, read_write> data: array<f32>;
override UNITS: i32 = 1;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    var value = data[id.x];
    for (var i = 0; i < UNITS * 500; i++) { value = sin(value) + 0.5; }
    data[id.x] = value;
}";

impl Work {
    fn new(device: &Device) -> Self {
        Self {
            device: device.clone(),
            module: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(WORK.into()),
            }),
            data: device.make_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 256 * 64 * 4,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
        }
    }

    fn step(&self, units: i32) -> Step {
        let constants = [("UNITS", f64::from(units))];
        let pipeline = self
            .device
            .make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &self.module,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                cache: None,
            });
        let group = self.device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.data.as_entire_binding(),
            }],
        });
        Step { pipeline, group }
    }
}

impl Step {
    fn run(&self, encoder: &mut CommandEncoder) {
        let mut pass = encoder.start_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(256, 1, 1);
    }
}

/// A graph of two render passes that clear a texture and a compute pass between them.
fn executor(device: &Device) -> GraphExecutor {
    let step = Work::new(device).step(1);
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Pass Timer Test Target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = Arc::new(texture.create_view(&Default::default()));
    let mut graph = RenderGraph::new();
    for name in [PASSES[0], PASSES[2]] {
        let view = Arc::clone(&view);
        let clear = move |encoder: &mut wgpu::CommandEncoder| {
            encoder.start_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLUE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        };
        if name == PASSES[2] {
            let step = step.clone();
            graph.add_compute_pass(ComputePassBuilder::new(PASSES[1]).build(), move |ctx| {
                step.run(ctx.encoder);
            });
        }
        let pass = RenderPassBuilder::new(name).build();
        graph.add_render_pass(pass, move |ctx| clear(ctx.encoder));
    }
    GraphExecutor::new(graph.compile().expect("the test graph compiles"))
}

fn run_frame(executor: &mut GraphExecutor, device: &Device, queue: &Queue, frame: u64) {
    let (textures, buffers) = (HashMap::new(), HashMap::new());
    let timer = executor.timer_mut();
    timer.begin_frame(frame);
    timer.add_step("prepare", Duration::from_micros(1));
    executor
        .execute_with_imports(device, queue, &GraphImports::new(&textures, &buffers))
        .expect("the test graph runs");
}

fn wait(device: &Device) {
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
}

/// Checks a report of frame `frame`: the step, and every pass in the order in which they ran.
fn check_report(times: &FrameTimes, frame: u64, executor: &GraphExecutor, gpu_times: bool) {
    assert_eq!(times.frame, frame);
    assert_eq!(times.steps.len(), 1);
    assert_eq!(times.steps[0].name, "prepare");
    let ran: Vec<_> = executor
        .compiled()
        .execution_order()
        .map(|p| p.name())
        .collect();
    let names: Vec<_> = times.passes.iter().map(|pass| pass.name.as_str()).collect();
    assert_eq!(names, ran);
    let mut sorted = names.clone();
    sorted.sort_unstable();
    let mut expected = PASSES.to_vec();
    expected.sort_unstable();
    assert_eq!(sorted, expected, "every pass has one entry");
    for pass in &times.passes {
        assert_eq!(pass.gpu.is_some(), gpu_times, "GPU time of {}", pass.name);
    }
}

/// With GPU timers, a report does not exist right after its frame: reading it would mean
/// waiting for the GPU. Once the GPU is done, the next frame collects it.
fn reports_arrive_later(features: wgpu::Features) {
    let Some((device, queue)) = device(features) else {
        return;
    };
    let mut executor = executor(&device);
    run_frame(&mut executor, &device, &queue, 0);
    wait(&device);
    run_frame(&mut executor, &device, &queue, 1);
    assert!(
        executor.timer().last().is_none(),
        "measuring is off at first"
    );

    executor.timer_mut().set_on(true);
    run_frame(&mut executor, &device, &queue, 2);
    assert!(executor.timer().last().is_none(), "the frame did not wait");
    wait(&device);
    run_frame(&mut executor, &device, &queue, 3);
    if features == wgpu::Features::TIMESTAMP_QUERY {
        // The timestamps of the passes are copied by the frame after theirs.
        assert!(executor.timer().last().is_none(), "the frame did not wait");
        wait(&device);
        run_frame(&mut executor, &device, &queue, 4);
    }
    let times = executor
        .timer()
        .last()
        .expect("frame 2 has arrived")
        .clone();
    check_report(&times, 2, &executor, true);

    executor.timer_mut().set_on(false);
    wait(&device);
    run_frame(&mut executor, &device, &queue, 5);
    assert!(executor.timer().last().is_none());
}

#[test]
fn reports_with_timestamps_inside_encoders_arrive_later() {
    reports_arrive_later(GPU_TIMER_FEATURES);
}

#[test]
fn reports_with_timestamps_of_the_passes_arrive_later() {
    reports_arrive_later(wgpu::Features::TIMESTAMP_QUERY);
}

/// Without GPU timers, the report has the CPU times at once and no GPU times.
#[test]
fn without_gpu_timers_the_gpu_times_are_missing() {
    let Some((device, queue)) = device(wgpu::Features::empty()) else {
        return;
    };
    let mut executor = executor(&device);
    executor.timer_mut().set_on(true);
    run_frame(&mut executor, &device, &queue, 7);
    let times = executor
        .timer()
        .last()
        .expect("the report is ready")
        .clone();
    check_report(&times, 7, &executor, false);
}

/// Frames keep their numbers when the GPU is behind, and a report is never of a frame
/// that is not done.
#[test]
fn many_frames_without_waiting_give_reports_of_earlier_frames() {
    let Some((device, queue)) = device(wgpu::Features::TIMESTAMP_QUERY) else {
        return;
    };
    let mut executor = executor(&device);
    executor.timer_mut().set_on(true);
    for frame in 0..3 * FRAMES_IN_FLIGHT as u64 {
        run_frame(&mut executor, &device, &queue, frame);
        if let Some(times) = executor.timer().last() {
            assert!(times.frame < frame, "frame {frame} has its own report");
            check_report(times, times.frame, &executor, true);
        }
    }
}

/// A graph of the passes "first" and "second", with one and with eight units of work. They change
/// places in every frame, whose number is `frame`.
fn changing_places(device: &Device, frame: &Arc<AtomicUsize>) -> RenderGraph {
    let work = Work::new(device);
    let steps = [work.step(1), work.step(8)];
    let mut graph = RenderGraph::new();
    for place in 0..2 {
        let (steps, frame) = (steps.clone(), Arc::clone(frame));
        let pass = ComputePassBuilder::new(["first", "second"][place]).build();
        graph.add_compute_pass(pass, move |ctx| {
            steps[(place + frame.load(Ordering::Relaxed)) % 2].run(ctx.encoder);
        });
    }
    graph
}

/// #1281: on an Apple GPU all times were zero. The passes change places in every frame, so that a
/// time of another frame shows too.
fn times_follow_the_work(features: wgpu::Features) {
    let Some((device, queue)) = device(features) else {
        return;
    };
    let frame = Arc::new(AtomicUsize::new(0));
    let graph = changing_places(&device, &frame);
    let mut executor = GraphExecutor::new(graph.compile().expect("the test graph compiles"));
    executor.timer_mut().set_on(true);
    let (mut seen, mut shorts, mut longs) = (Vec::new(), Vec::new(), Vec::new());
    for number in 0..12 {
        frame.store(number, Ordering::Relaxed);
        run_frame(&mut executor, &device, &queue, number as u64);
        wait(&device);
        let Some(times) = executor.timer().last() else {
            continue;
        };
        let time = |name: &str| {
            let pass = times.passes.iter().find(|pass| pass.name == name);
            let gpu = pass.expect("the pass is listed").gpu;
            gpu.expect("it has a time").as_secs_f64()
        };
        let (short, long) = if times.frame % 2 == 0 {
            (time("first"), time("second"))
        } else {
            (time("second"), time("first"))
        };
        assert!(short > 0.0, "frame {}: {short} s", times.frame);
        shorts.push(short);
        longs.push(long);
        seen.push(times.frame);
    }
    // Other work on the GPU can make a pass of a single frame longer, so the medians count.
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let (short, long) = (median(shorts), median(longs));
    assert!(
        long > 3.0 * short,
        "eight units take {long} s and one takes {short} s"
    );
    seen.dedup();
    assert!(seen.len() >= 8, "reports of the frames {seen:?}");
}

#[test]
fn times_between_the_passes_follow_the_work() {
    times_follow_the_work(GPU_TIMER_FEATURES);
}

#[test]
fn times_of_the_passes_themselves_follow_the_work() {
    times_follow_the_work(wgpu::Features::TIMESTAMP_QUERY);
}

/// A pass that starts no pass of the GPU has no time of its own, and the report still comes.
#[test]
fn a_frame_without_passes_of_the_gpu_has_a_report_without_times() {
    let Some((device, queue)) = device(wgpu::Features::TIMESTAMP_QUERY) else {
        return;
    };
    let mut graph = RenderGraph::new();
    graph.add_compute_pass(ComputePassBuilder::new("nothing").build(), |_| ());
    let mut executor = GraphExecutor::new(graph.compile().expect("the test graph compiles"));
    executor.timer_mut().set_on(true);
    for frame in 0..3 {
        run_frame(&mut executor, &device, &queue, frame);
        wait(&device);
    }
    let times = executor.timer().last().expect("a report");
    assert_eq!(times.passes.len(), 1);
    assert_eq!(times.passes[0].gpu, None);
}

mod in_parts;
mod refused;
