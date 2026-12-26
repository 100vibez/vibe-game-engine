//! Linux shared frames through the normal editor session, including failures and resize.

use super::*;

fn assert_path(session: &EditorSession) {
    let shared = session.game_frames_shared();
    eprintln!(
        "REQ-EDITOR-291: {}",
        if shared {
            "shared Vulkan path"
        } else {
            "fallback only"
        }
    );
    if std::env::var_os("VIBE_REQUIRE_SHARED_VULKAN").is_some() {
        assert!(shared, "shared Vulkan memory required");
    }
}

/// The open descriptors of the process `pid`, each with its number and what it is: a file, a
/// pipe or a socket. Folders are left out, and what closes meanwhile: the threads that look at
/// the content of the project open its folders for a moment, at any time.
fn open_descriptors(pid: u32) -> Vec<String> {
    let entries = std::fs::read_dir(format!("/proc/{pid}/fd")).expect("descriptors");
    let named = entries.flatten().filter_map(|entry| {
        let target = std::fs::read_link(entry.path()).ok()?;
        // Asked last, and an error when the descriptor was closed since its name was read.
        let is_folder = std::fs::metadata(entry.path()).ok()?.is_dir();
        let number = entry.file_name();
        (!is_folder).then(|| format!("{} {}", number.to_string_lossy(), target.display()))
    });
    named.collect()
}

/// The open descriptors of this process before Play, once the project that `session` opened is
/// read.
fn descriptors_before_play(session: &mut EditorSession) -> Vec<String> {
    let start = std::time::Instant::now();
    while session.background_work_runs() {
        assert!(start.elapsed() < PATIENCE, "the project is read");
        session.update_background_work();
        std::thread::sleep(Duration::from_millis(5));
    }
    open_descriptors(std::process::id())
}

/// The names of the threads of this process.
fn threads() -> Vec<String> {
    let tasks = std::fs::read_dir("/proc/self/task").expect("threads");
    let names = tasks.flatten().map(|task| {
        let name = std::fs::read_to_string(task.path().join("comm"));
        name.unwrap_or_default().trim().to_owned()
    });
    names.collect()
}

/// Checks that this process has as many open descriptors as `before`. When it has not, the
/// message names them, and those that are still open half a second later (#1474).
fn assert_descriptors(before: &[String], when: &str) {
    let now = open_descriptors(std::process::id());
    if now.len() == before.len() {
        return;
    }
    let threads = threads();
    std::thread::sleep(Duration::from_millis(500));
    let later = open_descriptors(std::process::id());
    panic!(
        "editor descriptors {when}: {} and not {}\nbefore: {before:?}\nnow: {now:?}\n\
         half a second later: {later:?}\nthreads: {threads:?}",
        now.len(),
        before.len()
    );
}

fn start_session(dir: &TempDir, device: &wgpu::Device) -> EditorSession {
    let mut session = session_playing_with(dir, Some("shared_frames::program_engine_game"));
    session.set_game_gpu(FrameGpu::of(device));
    assert!(session.play());
    wait_until(&mut session, |s, _| s.game_in_viewport());
    session.set_game_view([96, 64], 2.0);
    session
}

fn resize(session: &mut EditorSession, gpu: (&wgpu::Device, &wgpu::Queue)) -> wgpu::Texture {
    session.set_game_view([48, 40], 2.0);
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < PATIENCE, "no frame of the new size");
        let frame = show_frames(session, gpu, 1);
        if frame.width() == 48 {
            return frame;
        }
    }
}

#[test]
fn req_editor_291_the_viewport_shows_shared_frames_and_resizes() {
    let dir = TempDir::new().expect("temp dir");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut session = start_session(&dir, &device);
    let texture = show_frames(&mut session, (&device, &queue), 10);
    assert_path(&session);
    assert_eq!((texture.width(), texture.height()), (96, 64));
    assert_eq!(middle_pixel(&device, &queue, &texture)[3], 255);
    let resized = resize(&mut session, (&device, &queue));
    assert_path(&session);
    assert_eq!(resized.height(), 40);
    assert_eq!(middle_pixel(&device, &queue, &resized)[3], 255);
    session.stop();
    wait_until(&mut session, |s, _| !s.game_running());
}

#[test]
fn req_editor_291_failed_show_falls_back_and_keeps_receiving_after_resize() {
    let dir = TempDir::new().expect("temp dir");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut session = start_session(&dir, &device);
    let old = show_frames(&mut session, (&device, &queue), 2);
    assert_path(&session);
    if session.game_frames_shared() {
        // Force a failure after successful opening and acquisition of the next frame. The old
        // frame remains displayed and must stay readable until a replacement is shown.
        let mut failed = false;
        let start = Instant::now();
        while !failed {
            assert!(start.elapsed() < PATIENCE);
            session.update_game();
            session.show_game_frame(|receiver, slot| {
                let _ = receiver.show(&device, &queue, slot)?;
                failed = true;
                Err::<wgpu::Texture, _>("injected failure to show".into())
            });
            queue.submit([]);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            middle_pixel(&device, &queue, &old)[3],
            255,
            "the displayed shared frame remains readable"
        );
        let _ = show_frames(&mut session, (&device, &queue), 3);
        assert!(!session.game_frames_shared(), "shared store refused");
    }
    let _ = resize(&mut session, (&device, &queue));
    assert!(
        !session.game_frames_shared(),
        "fallback stays latched after resize"
    );
    session.set_game_view([64, 32], 1.0);
    let _ = show_frames(&mut session, (&device, &queue), 5);
    assert!(!session.game_frames_shared());
    session.stop();
}

mod cargo_play;

mod failures;
mod transfer;
