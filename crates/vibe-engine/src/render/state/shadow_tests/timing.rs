//! Continuous paced frames with the graph's GPU timestamp queries (no wait between passes).
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};
use vibe_renderer::timing::FrameTimes;

use super::{area, lid, Harness};

mod metal;

const PERIOD: Duration = Duration::from_nanos(16_666_667);
const WARM: u64 = 30;
const SAMPLES: u64 = 120;

pub(super) fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis()
}

pub(super) fn block_marker(phase: &str, name: &str) {
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_else(|_| "unavailable".into());
    println!("BLOCK,{phase},{name},{},{}", now_ms(), load.trim());
}

fn report(times: &FrameTimes, name: &str, frames: &BTreeMap<u64, (u128, f64)>) {
    let (stamp, elapsed) = frames[&times.frame];
    let gpu = |name| {
        times
            .passes
            .iter()
            .find(|pass| pass.name == name)
            .and_then(|pass| pass.gpu)
            .expect("GPU timestamp")
            .as_secs_f64()
            * 1000.0
    };
    let ray = gpu("ray_lamp_shadows");
    let motion = gpu("motion_vectors");
    let all: f64 = times
        .passes
        .iter()
        .map(|pass| pass.gpu.expect("GPU timestamp").as_secs_f64() * 1000.0)
        .sum();
    for (pass, time) in [("ray", ray), ("motion", motion), ("total", all)] {
        assert!(
            time.is_finite() && time > 0.0,
            "{name} frame {}: invalid {pass} GPU time {time}",
            times.frame
        );
    }
    println!(
        "TIMING,{name},{},{stamp},{elapsed:.4},{ray:.4},{motion:.4},{all:.4}",
        times.frame
    );
}

#[derive(Clone, Copy)]
enum Measurement {
    Paced,
    Split { paced: bool },
}

impl Measurement {
    fn block_name(self, name: String) -> String {
        match self {
            Self::Paced => name,
            Self::Split { paced: true } => format!("{name}-Paced"),
            Self::Split { paced: false } => format!("{name}-Unpaced"),
        }
    }
}

fn measure(h: &mut Harness, name: &str, mode: Measurement, step: impl Fn(&mut Harness, u32)) {
    if let Measurement::Split { paced } = mode {
        metal::measure(h, name, paced, step);
        return;
    }
    if h.state.context.adapter.get_info().backend == wgpu::Backend::Metal
        || std::env::var_os("VIBE_RAY_SHADOW_PASS_TIMESTAMPS").is_some()
    {
        metal::measure(h, name, true, step);
        return;
    }
    h.warm();
    h.state.set_measuring(true);
    let first = h.state.frame_index();
    let mut frames = BTreeMap::new();
    let mut reported = None;
    let mut samples = 0;
    block_marker("start", name);
    for i in 0..WARM + SAMPLES + 8 {
        let begin = Instant::now();
        let stamp = now_ms();
        step(h, i as u32);
        let frame = h.state.frame_index();
        h.draw();
        h.state
            .context
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("continuous frame completed");
        frames.insert(frame, (stamp, begin.elapsed().as_secs_f64() * 1000.0));
        if let Some(times) = h
            .state
            .frame_times()
            .filter(|times| reported != Some(times.frame))
        {
            reported = Some(times.frame);
            if (first + WARM..first + WARM + SAMPLES).contains(&times.frame) {
                report(times, name, &frames);
                samples += 1;
            }
        }
        std::thread::sleep(PERIOD.saturating_sub(begin.elapsed()));
    }
    block_marker("end", name);
    assert_eq!(samples, SAMPLES, "missing timestamp samples in {name}");
}

fn requested(name: &str) -> bool {
    std::env::var("VIBE_RAY_SHADOW_BLOCK").map_or(true, |block| block == name)
}

fn measure_area(
    size: (u32, u32),
    filter: RayShadowDenoiser,
    motion: area::Motion,
    mode: Measurement,
) {
    let name = mode.block_name(format!("{}x{}-{filter:?}-{motion:?}", size.0, size.1));
    if !requested(&name) {
        return;
    }
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, filter) else {
        panic!("timing needs ray hardware");
    };
    let area = area::Area::new(&mut h, 10.0);
    area.pose(&mut h, motion, 0);
    measure(&mut h, &name, mode, |h, frame| {
        area.pose(h, motion, frame);
    });
}

fn measure_lid(size: (u32, u32), filter: RayShadowDenoiser, mode: Measurement) {
    let name = mode.block_name(format!("{}x{}-{filter:?}-LidWalk", size.0, size.1));
    if !requested(&name) {
        return;
    }
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, filter) else {
        panic!("timing needs ray hardware");
    };
    let (lamp, lid_entity) = lid::stage(&mut h, 3.0);
    lid::carry(&mut h, lamp, lid_entity, 0);
    measure(&mut h, &name, mode, |h, frame| {
        lid::carry(h, lamp, lid_entity, frame);
    });
}

#[test]
#[ignore = "measures the paced 1080p and 1440p frame budget"]
fn measure_req_rnd_027_sized_lamp_paced() {
    for size in [(1920, 1080), (2560, 1440)] {
        for filter in [RayShadowDenoiser::Adaptive, RayShadowDenoiser::AdaptiveFour] {
            for motion in [
                area::Motion::Still,
                area::Motion::Sway,
                area::Motion::Turn,
                area::Motion::Walk,
            ] {
                measure_area(size, filter, motion, Measurement::Paced);
            }
            measure_lid(size, filter, Measurement::Paced);
        }
    }
}

/// Compare the actual pass durations on Metal and Vulkan. Each block contains 120 measured
/// frames after 30 warmup frames; without pacing the harness starts the next frame immediately
/// after reading the timestamps of the completed submission.
#[test]
#[ignore = "measures individual ray shadow passes with and without 60 Hz pacing"]
fn measure_req_rnd_027_sized_lamp_split() {
    println!("SPLIT,block,frame,epoch_ms,frame_ms,cycle_ms,motion_ms,trace_ms,horizontal_ms,vertical_ms,resolve_ms,ray_span_ms,ray_plus_motion_ms");
    for size in [(1920, 1080), (2560, 1440)] {
        for filter in [RayShadowDenoiser::Adaptive, RayShadowDenoiser::AdaptiveFour] {
            for paced in [true, false] {
                let mode = Measurement::Split { paced };
                measure_area(size, filter, area::Motion::Walk, mode);
                measure_lid(size, filter, mode);
            }
        }
    }
}
