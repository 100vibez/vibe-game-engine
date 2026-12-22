//! Descriptor cleanup through a real EditorSession, including an actual game falling back while alive.

use std::collections::BTreeSet;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;

use vibe_core::ecs::World;
use vibe_core::{App, Phase, Plugin};
use vibe_engine::editor_channel::{GameListener, StoreKind, CHANNEL_VERSION};

use super::*;

fn fd_count(pid: u32) -> usize {
    std::fs::read_dir(format!("/proc/{pid}/fd"))
        .expect("descriptors")
        .count()
}

/// The private listener created by this editor process, discovered by its socket inode.
/// No other session's socket path can match a descriptor in this process.
fn owned_sockets() -> BTreeSet<PathBuf> {
    let fds: BTreeSet<_> = std::fs::read_dir("/proc/self/fd")
        .expect("descriptors")
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter_map(|path| {
            path.to_str()?
                .strip_prefix("socket:[")?
                .strip_suffix(']')
                .map(str::to_owned)
        })
        .collect();
    std::fs::read_to_string("/proc/net/unix")
        .expect("socket table")
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let path = fields.get(7)?;
            (path.starts_with("/tmp/vge-")
                && path.ends_with("/frames")
                && fds.contains(*fields.get(6)?))
            .then(|| PathBuf::from(path))
        })
        .collect()
}

fn can_import(gpu: FrameGpu) -> bool {
    let mut listener = GameListener::open().expect("listener");
    listener.expect_process(std::process::id());
    listener
        .stores(Some(gpu))
        .iter()
        .any(|kind| matches!(kind, StoreKind::Vulkan { .. }))
}

fn isolated(name: &str) -> bool {
    if std::env::var_os("VGE_TEST_SESSION_TRANSFER_ISOLATED").is_some() {
        return true;
    }
    let name = format!("play_game::shared_frames::linux::transfer::{name}");
    let status = std::process::Command::new(std::env::current_exe().expect("test program"))
        .args(["--exact", &name, "--nocapture", "--test-threads=1"])
        .env("VGE_TEST_SESSION_TRANSFER_ISOLATED", "1")
        .status()
        .expect("isolated session");
    assert!(status.success());
    false
}

fn cutoff_program(phase: &str) {
    if write_types_if_asked() || std::env::var_os(EDITOR_CHANNEL).is_none() {
        return;
    }
    // exec preserves the actual child PID, including SO_PEERCRED on the descriptor socket.
    let error = std::process::Command::new("python3")
        .args([
            "-u",
            "-c",
            include_str!("cutoff_game.py"),
            phase,
            &CHANNEL_VERSION.to_string(),
        ])
        .exec();
    panic!("cutoff fixture did not exec: {error}");
}

#[test]
fn program_cutoff_connected() {
    cutoff_program("connected");
}
#[test]
fn program_cutoff_sent() {
    cutoff_program("sent");
}

#[test]
fn req_editor_291_game_ended_during_set_transfer_or_before_frames() {
    if !isolated("req_editor_291_game_ended_during_set_transfer_or_before_frames") {
        return;
    }
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let gpu = FrameGpu::of(&device);
    if !can_import(gpu) {
        assert!(
            std::env::var_os("VIBE_REQUIRE_SHARED_VULKAN").is_none(),
            "shared Vulkan import required"
        );
        eprintln!("fallback only: no Vulkan import for cutoff test");
        return;
    }
    for phase in ["connected", "sent"] {
        cutoff_play(&device, &queue, gpu, phase);
    }
    eprintln!("shared Vulkan offer: actual Play terminated at both descriptor-transfer boundaries");
}

fn cutoff_play(device: &wgpu::Device, queue: &wgpu::Queue, gpu: FrameGpu, phase: &str) {
    let dir = TempDir::new().expect("project");
    let program = format!("shared_frames::linux::transfer::program_cutoff_{phase}");
    let mut session = session_playing_with(&dir, Some(&program));
    session.set_game_gpu(gpu);
    session.set_build_in_background(false);
    let baseline = fd_count(std::process::id());
    assert!(session.play());
    wait_until(&mut session, |_, notices| {
        notices
            .iter()
            .any(|(_, line)| line.contains("TRANSFER_READY"))
    });
    let paths = owned_sockets();
    assert_eq!(paths.len(), 1, "private listener reached by the game");
    let pid = session.game_process_id().expect("actual process");
    let status = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("end game");
    assert!(status.success());
    wait_until(&mut session, |s, _| !s.game_running());
    assert!(!super::super::super::process_exists(pid));
    queue.submit([]);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("finished");
    assert!(
        paths
            .iter()
            .all(|path| !path.exists() && !path.parent().expect("directory").exists()),
        "cutoff socket paths {paths:?}"
    );
    assert_eq!(
        fd_count(std::process::id()),
        baseline,
        "editor descriptor count after cutoff {phase}"
    );
}

struct FdProbe;
impl Plugin for FdProbe {
    fn build(&self, app: &mut App) {
        let mut reported = false;
        app.add_system_in(Phase::Update, move |world: &mut World| {
            if !reported && world.contains_resource::<vibe_engine::RenderState>() {
                // The renderer exists, but no frame store has been allocated yet. read_dir
                // counts its own enumeration descriptor, unlike the parent's /proc/<pid>/fd.
                println!("\nVGE_GAME_FDS_BEFORE={}", fd_count(std::process::id()) - 1);
                reported = true;
            }
        });
    }
}

#[test]
fn program_reporting_descriptors() {
    if write_types_if_asked() || std::env::var_os(EDITOR_CHANNEL).is_none() {
        return;
    }
    let _ = env_logger::Builder::new()
        .filter_level(log::LevelFilter::Warn)
        .try_init();
    vibe_engine::Game::new().plugin(FdProbe).run();
}

#[test]
fn req_editor_291_failed_transfer_keeps_game_alive_and_closes_descriptors() {
    if !isolated("req_editor_291_failed_transfer_keeps_game_alive_and_closes_descriptors") {
        return;
    }
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let gpu = FrameGpu::of(&device);
    if !can_import(gpu) {
        assert!(
            std::env::var_os("VIBE_REQUIRE_SHARED_VULKAN").is_none(),
            "shared Vulkan import required"
        );
        eprintln!("fallback only: no Vulkan import for live failure test");
        return;
    }
    let control = run_file_play((&device, &queue), FrameGpu::default(), false);
    let failed = run_file_play((&device, &queue), gpu, true);
    assert_eq!(failed,control,"the failed shared transfer leaves only the ordinary file Play descriptors in both processes");
    eprintln!("shared Vulkan offer, descriptor send failure, file frames flowing; editor/game FD deltas {failed:?}");
}

fn run_file_play(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    gpu: FrameGpu,
    fail: bool,
) -> (isize, isize) {
    let dir = TempDir::new().expect("project");
    let mut session = session_playing_with(
        &dir,
        Some("shared_frames::linux::transfer::program_reporting_descriptors"),
    );
    session.set_game_gpu(gpu);
    session.set_build_in_background(false);
    let editor_before = fd_count(std::process::id());
    assert!(session.play());
    let missing = if fail {
        Some(remove_own_socket(&mut session))
    } else {
        wait_until(&mut session, |s, _| s.game_in_viewport());
        None
    };
    session.set_game_view([96, 64], 1.0);
    drop(show_frames(&mut session, (device, queue), 5));
    assert!(!session.game_frames_shared());
    let pid = session.game_process_id().expect("game still alive");
    assert!(super::super::super::process_exists(pid));
    session.update_game();
    let game_before = check_fallback_notices(&mut session, fail);
    let game_after = fd_count(pid);
    let editor_after = fd_count(std::process::id());
    eprintln!("file Play fail={fail}: editor before/after={editor_before}/{editor_after}, game before/after={game_before}/{game_after}");
    if let Some(path) = missing {
        assert!(!path.parent().expect("directory").exists());
    }
    session.stop();
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    assert_eq!(
        fd_count(std::process::id()),
        editor_before,
        "editor descriptors after Stop"
    );
    (
        editor_after as isize - editor_before as isize,
        game_after as isize - game_before as isize,
    )
}

fn remove_own_socket(session: &mut EditorSession) -> PathBuf {
    let before = owned_sockets();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < PATIENCE, "game never greeted the editor");
        session.update_game();
        if let Some(path) = owned_sockets().difference(&before).next() {
            std::fs::remove_file(path).expect("inject send failure in this session's own socket");
            return path.clone();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn check_fallback_notices(session: &mut EditorSession, fail: bool) -> usize {
    let notices = session.take_notices();
    let reasons: Vec<_> = notices
        .iter()
        .filter(|notice| {
            notice
                .message
                .contains("The frames go to the editor through a file:")
        })
        .collect();
    assert_eq!(reasons.len(), 1, "one fallback reason: {notices:?}");
    if fail {
        assert!(reasons[0]
            .message
            .contains("cannot send Vulkan frame descriptors"));
    } else {
        assert!(reasons[0]
            .message
            .contains("offered only frames through a file"));
    }
    notices
        .iter()
        .find_map(|notice| {
            notice
                .message
                .split_once("VGE_GAME_FDS_BEFORE=")
                .and_then(|(_, count)| count.trim().parse::<usize>().ok())
        })
        .expect("game's count before failed set")
}
