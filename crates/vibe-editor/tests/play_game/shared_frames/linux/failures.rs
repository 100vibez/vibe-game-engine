//! Missing descriptor records and cleanup on Stop, crash and refusal.

use vibe_engine::editor_channel::{
    FrameSet, FrameStore, GameListener, Link, Received, StoreKind, ToEditor, ToGame,
};

use super::*;

fn next(link: &Link<ToEditor, ToGame>) -> ToGame {
    match link.receive(PATIENCE) {
        Received::Message(message) => message,
        other => panic!("message: {other:?}"),
    }
}

/// The test game announces a Vulkan set with no descriptor record. The editor must refuse it
/// without blocking, and accept the next set through a file.
#[test]
fn program_with_missing_descriptors() {
    if write_types_if_asked() {
        return;
    }
    let Ok(variable) = std::env::var(EDITOR_CHANNEL) else {
        return;
    };
    let mut link = Link::connect(&variable).expect("connect");
    let shared = loop {
        if let ToGame::Stores(stores) = next(&link) {
            break stores.into_iter().find_map(|kind| match kind {
                StoreKind::Vulkan { gpu, .. } => Some(gpu),
                _ => None,
            });
        }
    };
    if let Some(gpu) = shared {
        link.send(&ToEditor::Frames(FrameSet {
            set: 1,
            width: 64,
            height: 32,
            slots: 5,
            store: FrameStore::Vulkan { gpu },
        }))
        .expect("set");
        loop {
            if matches!(next(&link), ToGame::Refused { set: 1 }) {
                break;
            }
        }
    }
    send_file(&mut link);
    while !matches!(link.receive(PATIENCE), Received::Closed) {}
}

fn send_file(link: &mut Link<ToEditor, ToGame>) {
    let path = std::env::temp_dir().join(format!("vge-open-failure-{}", std::process::id()));
    std::fs::write(&path, vec![255; 256 * 32]).expect("frame file");
    link.send(&ToEditor::Frames(FrameSet {
        set: 2,
        width: 64,
        height: 32,
        slots: 1,
        store: FrameStore::File {
            path,
            row_bytes: 256,
        },
    }))
    .expect("file set");
    link.send(&ToEditor::Frame {
        set: 2,
        slot: 0,
        number: 0,
        view: Default::default(),
    })
    .expect("frame");
}

#[test]
fn req_editor_291_unopened_shared_set_is_refused_and_file_shown() {
    let dir = TempDir::new().expect("temp dir");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut capability = GameListener::open().expect("listener");
    capability.expect_process(std::process::id());
    let supports = capability
        .stores(Some(FrameGpu::of(&device)))
        .iter()
        .any(|kind| matches!(kind, StoreKind::Vulkan { .. }));
    drop(capability);
    eprintln!(
        "REQ-EDITOR-291 import refusal: {}",
        if supports {
            "shared offer, transfer refused"
        } else {
            "fallback only"
        }
    );
    let mut session = session_playing_with(
        &dir,
        Some("shared_frames::linux::failures::program_with_missing_descriptors"),
    );
    session.set_game_gpu(FrameGpu::of(&device));
    assert!(session.play());
    let texture = show_frames(&mut session, (&device, &queue), 1);
    assert!(!session.game_frames_shared());
    assert_eq!(
        middle_pixel(&device, &queue, &texture),
        [255, 255, 255, 255]
    );
    session.stop();
}

fn fd_count() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("descriptors")
        .count()
}

#[test]
fn req_editor_291_descriptors_close_after_stop_crash_and_refusal() {
    if std::env::var_os("VGE_TEST_EDITOR_FDS_ISOLATED").is_none() {
        let status = std::process::Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", "play_game::shared_frames::linux::failures::req_editor_291_descriptors_close_after_stop_crash_and_refusal", "--nocapture", "--test-threads=1"])
            .env("VGE_TEST_EDITOR_FDS_ISOLATED", "1").status().expect("isolated descriptor test");
        assert!(status.success());
        return;
    }
    check_play_descriptors();
}

fn check_play_descriptors() {
    let dir = TempDir::new().expect("temp dir");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut session = session_playing_with(&dir, Some("shared_frames::program_engine_game"));
    session.set_game_gpu(FrameGpu::of(&device));
    session.set_build_in_background(false);
    let baseline = fd_count();
    for ending in 0..3 {
        assert!(session.play());
        wait_until(&mut session, |s, _| s.game_in_viewport());
        session.set_game_view([96, 64], 1.0);
        drop(show_frames(&mut session, (&device, &queue), 3));
        assert_path(&session);
        drop(resize(&mut session, (&device, &queue)));
        end_play(&mut session, (&device, &queue), ending);
        wait_until(&mut session, |s, _| !s.game_running());
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU finishes");
        assert_eq!(
            fd_count(),
            baseline,
            "descriptor count after ending {ending}"
        );
    }
}

fn end_play(session: &mut EditorSession, gpu: (&wgpu::Device, &wgpu::Queue), ending: usize) {
    if ending == 1 {
        let pid = session.game_process_id().expect("game");
        let status = std::process::Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status()
            .expect("kill game");
        assert!(status.success());
        return;
    }
    if ending == 2 && session.game_frames_shared() {
        let start = Instant::now();
        let mut refused = false;
        while !refused {
            assert!(start.elapsed() < PATIENCE);
            session.update_game();
            session.show_game_frame(|_, _| {
                refused = true;
                Err::<wgpu::Texture, _>("injected refusal".into())
            });
            gpu.1.submit([]);
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(show_frames(session, gpu, 3));
        assert!(!session.game_frames_shared());
    }
    session.stop();
}

#[test]
fn req_editor_291_viewport_target_releases_last_game_after_stop_and_crash() {
    use vibe_editor::shell::EditorShell;
    use vibe_editor::window::{EguiPainter, PainterOptions, ViewportTarget};
    let dir = TempDir::new().expect("temp dir");
    let gpu = crate::support::viewport::gpu();
    let device = gpu.2.clone();
    let queue = gpu.3.clone();
    let mut painter = EguiPainter::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        PainterOptions::default(),
    );
    let mut target = ViewportTarget::new(gpu, &mut painter).expect("viewport");
    let mut shell = EditorShell::new(session_playing_with(
        &dir,
        Some("shared_frames::program_engine_game"),
    ));
    shell.viewport.size_px = [96, 64];
    shell.session.set_build_in_background(false);
    target.render(&mut painter, &mut shell);
    for crash in [false, true] {
        assert!(shell.session.play());
        wait_until(&mut shell.session, |s, _| s.game_in_viewport());
        shell.session.set_game_view([96, 64], 1.0);
        let start = Instant::now();
        while shell.viewport.game_texture.is_none() {
            assert!(start.elapsed() < PATIENCE, "game picture");
            shell.session.update_game();
            target.render(&mut painter, &mut shell);
            queue.submit([]);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_path(&shell.session);
        if crash {
            end_play(&mut shell.session, (&device, &queue), 1);
        } else {
            shell.session.stop();
        }
        wait_until(&mut shell.session, |s, _| !s.game_running());
        target.render(&mut painter, &mut shell);
        queue.submit([]);
        target.frame_submitted(&mut painter);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU finished");
        assert!(
            shell.viewport.game_texture.is_none(),
            "ViewportTarget releases game frame on end"
        );
    }
}
