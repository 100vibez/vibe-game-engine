//! On macOS the Viewport shows the frames of a game made with the engine in place, as
//! IOSurfaces that the game draws into and the editor's GPU reads, without a copy
//! (REQ-EDITOR-256, ADR-0137).
//!
//! The game is this test program, started again with the test `program_engine_game`, which
//! runs a `Game` of the engine as a user's game does.

use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_engine::editor_channel::FrameGpu;
use vibe_engine::EDITOR_CHANNEL;

use super::{session_playing_with, wait_until, write_types_if_asked, PATIENCE};

/// Plays the scene that the editor gives with the engine, for the Viewport. Run as a test of
/// its own, it does nothing.
#[test]
fn program_engine_game() {
    if write_types_if_asked() || std::env::var_os(EDITOR_CHANNEL).is_none() {
        return;
    }
    vibe_engine::Game::new().run();
}

/// Shows frames of the game until `count` were shown, and gives the last.
fn show_frames(
    session: &mut EditorSession,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    count: usize,
) -> wgpu::Texture {
    let start = Instant::now();
    let mut shown = Vec::new();
    while shown.len() < count {
        assert!(start.elapsed() < PATIENCE, "{} frames shown", shown.len());
        session.update_game();
        if let Some(frame) =
            session.show_game_frame(|frames, slot| frames.show(device, queue, slot))
        {
            shown.push(frame);
        }
        // As the window does, which submits a frame that reads the texture.
        queue.submit([]);
        std::thread::sleep(Duration::from_millis(5));
    }
    shown.pop().expect("a frame")
}

/// The pixel at the middle of `texture`.
fn middle_pixel(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> [u8; 4] {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let origin = wgpu::Origin3d {
        x: texture.width() / 2,
        y: texture.height() / 2,
        z: 0,
    };
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin,
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout::default(),
        },
        wgpu::Extent3d::default(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

#[cfg(target_os = "macos")]
#[test]
fn req_editor_256_the_viewport_shows_the_frames_of_an_engine_game_in_place() {
    let dir = TempDir::new().expect("temp dir");
    let (_, _, device, queue) = crate::support::viewport::gpu();
    let mut session = session_playing_with(&dir, Some("shared_frames::program_engine_game"));
    session.set_game_gpu(FrameGpu::of(&device));
    assert!(session.play());
    wait_until(&mut session, |s, _| s.game_in_viewport());
    session.set_game_view([96, 64], 2.0);
    let texture = show_frames(&mut session, (&device, &queue), 10);
    assert!(session.game_frames_shared(), "IOSurfaces, not a file");
    assert_eq!((texture.width(), texture.height()), (96, 64));
    let [.., alpha] = middle_pixel(&device, &queue, &texture);
    assert_eq!(alpha, 255, "the game drew the frame");
    // A new size makes new IOSurfaces of that size.
    session.set_game_view([48, 40], 2.0);
    let start = Instant::now();
    let resized = loop {
        assert!(start.elapsed() < PATIENCE, "no frame of the new size");
        let frame = show_frames(&mut session, (&device, &queue), 1);
        if frame.width() == 48 {
            break frame;
        }
    };
    assert_eq!(resized.height(), 40);
    assert!(session.game_frames_shared());
    session.stop();
    wait_until(&mut session, |s, _| !s.game_running());
}

#[cfg(target_os = "linux")]
mod linux;
