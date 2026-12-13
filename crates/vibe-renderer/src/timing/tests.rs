//! Tests of the pass timer (REQ-RND-014). They look at which times there are, never at
//! their size. The GPU tests make their own device, with or without GPU timers, and are
//! skipped where there is no adapter or the adapter lacks the timers that a test needs.

use std::collections::HashMap;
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
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all().with_env(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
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

/// A graph of two render passes that clear a texture and a compute pass between them.
fn executor(device: &Device) -> GraphExecutor {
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
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
            let work = |ctx: &mut crate::graph::ComputePassExecutionContext<'_>| {
                ctx.encoder.begin_compute_pass(&Default::default());
            };
            graph.add_compute_pass(ComputePassBuilder::new(PASSES[1]).build(), work);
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
    let times = executor
        .timer()
        .last()
        .expect("frame 2 has arrived")
        .clone();
    check_report(&times, 2, &executor, true);

    executor.timer_mut().set_on(false);
    wait(&device);
    run_frame(&mut executor, &device, &queue, 4);
    assert!(executor.timer().last().is_none());
}

#[test]
fn reports_with_timestamps_inside_encoders_arrive_later() {
    reports_arrive_later(GPU_TIMER_FEATURES);
}

#[test]
fn reports_with_timestamps_at_the_start_of_passes_arrive_later() {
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
