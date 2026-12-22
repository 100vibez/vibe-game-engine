//! Exercise the real Cargo Play path and measure the two stores with the demo on Linux.

use std::path::{Path, PathBuf};

use super::*;

fn demo_session(workspace: &Path) -> (TempDir, EditorSession) {
    let temp = tempfile::Builder::new()
        .prefix("vulkan-play-")
        .tempdir_in(workspace.join("target"))
        .expect("project on disk");
    let source = workspace.join("demo/project");
    let root = temp.path().join("project");
    std::fs::create_dir(&root).expect("project folder");
    std::fs::copy(source.join("Demo.vproject"), root.join("Demo.vproject")).expect("descriptor");
    std::os::unix::fs::symlink(source.join("Content"), root.join("Content"))
        .expect("read-only scene content");
    std::fs::create_dir(root.join("Config")).expect("config folder");
    for entry in std::fs::read_dir(source.join("Config")).expect("demo config") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            std::fs::copy(entry.path(), root.join("Config").join(entry.file_name()))
                .expect("config file");
        }
    }
    let mut session = EditorSession::with_preferences_path(temp.path().join("preferences.json"));
    session.set_build_in_background(false);
    session.open_project(&root).expect("demo project");
    assert!(session.open_scene(&root.join("Content/Scenes/Courtyard.vscene")));
    (temp, session)
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace")
}

fn show_at_rate(
    session: &mut EditorSession,
    gpu: (&wgpu::Device, &wgpu::Queue),
    interval: Duration,
    count: usize,
) -> (f64, Vec<f64>, Vec<f64>) {
    let start = Instant::now();
    assert!(session.play());
    let mut tick = Instant::now();
    let mut shown = Vec::new();
    let mut costs = Vec::new();
    let mut first = None;
    while shown.len() < count {
        assert!(
            start.elapsed() < Duration::from_secs(180),
            "Play did not produce {count} frames"
        );
        session.update_game();
        session.set_game_view([1790, 1048], 1.0);
        let before = Instant::now();
        if session
            .show_game_frame(|receiver, slot| receiver.show(gpu.0, gpu.1, slot))
            .is_some()
        {
            let now = Instant::now();
            if first.is_none() {
                assert_game_pid(session);
                first = Some((now - start).as_secs_f64());
            }
            costs.push(before.elapsed().as_secs_f64() * 1000.0);
            shown.push(now);
        }
        gpu.1.submit([]);
        tick += interval;
        if let Some(wait) = tick.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        } else {
            tick = Instant::now();
        }
    }
    let skip = if count > 30 { 30 } else { 0 };
    let periods = shown[skip..]
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
        .collect();
    (first.expect("first frame"), costs[skip..].to_vec(), periods)
}

fn assert_game_pid(session: &EditorSession) {
    let pid = session.game_process_id().expect("spawned game");
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).expect("spawned executable");
    assert_eq!(
        exe.file_name().and_then(|name| name.to_str()),
        Some("vibe-demo")
    );
    eprintln!(
        "Cargo Play: spawned executable {exe:?}, PID {pid}, shared={}",
        session.game_frames_shared()
    );
}

fn percentile(values: &mut [f64], fraction: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * fraction).ceil() as usize]
}

#[test]
#[ignore = "needs real Cargo-built demo and Vulkan device; physical PID and timing evidence for #861"]
fn req_editor_291_cargo_play_and_shared_frame_timings() {
    let workspace = workspace();
    let (_temp, mut session) = demo_session(&workspace);
    let (_, adapter, device, queue) = crate::support::viewport::gpu();
    eprintln!("Default editor adapter: {:?}", adapter.get_info());
    let gpu = (&device, &queue);
    if std::env::var_os("VGE_MEASURE_VULKAN_FRAMES").is_none() {
        session.set_game_gpu(FrameGpu::of(&device));
        show_at_rate(&mut session, gpu, Duration::from_millis(5), 3);
        assert_path(&session);
        session.stop();
        return;
    }
    // Warm up the Cargo build, type record and renderer before measuring Play repeatedly.
    session.set_game_gpu(FrameGpu::default());
    show_at_rate(&mut session, gpu, Duration::from_millis(5), 3);
    session.stop();
    let selected_rate = std::env::var("VGE_VULKAN_MEASURE_RATE")
        .ok()
        .map(|rate| rate.parse::<u32>().expect("60, 120 or 0"));
    let order = if std::env::var_os("VGE_VULKAN_MEASURE_SHARED_FIRST").is_some() {
        [true, false]
    } else {
        [false, true]
    };
    for rate in [60, 120, 0] {
        if selected_rate.is_some_and(|selected| selected != rate) {
            continue;
        }
        let interval = if rate == 0 {
            Duration::from_millis(1)
        } else {
            Duration::from_secs_f64(1.0 / f64::from(rate))
        };
        for repeat in 1..=3 {
            for shared in order {
                measure(&mut session, gpu, rate, interval, repeat, shared);
            }
        }
    }
}

fn measure(
    session: &mut EditorSession,
    gpu: (&wgpu::Device, &wgpu::Queue),
    rate: u32,
    interval: Duration,
    repeat: u32,
    shared: bool,
) {
    session.set_game_gpu(if shared {
        FrameGpu::of(gpu.0)
    } else {
        FrameGpu::default()
    });
    let load = std::fs::read_to_string("/proc/loadavg").expect("load average");
    let (first, mut costs, mut periods) = show_at_rate(session, gpu, interval, 330);
    assert_eq!(
        session.game_frames_shared(),
        shared,
        "requested measurement store"
    );
    let mean = periods.iter().sum::<f64>() / periods.len() as f64;
    eprintln!("MEASURE rate={rate} repeat={repeat} shared={shared} load={} first_s={first:.3} show_median_ms={:.3} show_p95_ms={:.3} frame_mean_ms={mean:.3} frame_p95_ms={:.3}", load.trim(), percentile(&mut costs,0.5), percentile(&mut costs,0.95), percentile(&mut periods,0.95));
    session.stop();
    gpu.0
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
}
