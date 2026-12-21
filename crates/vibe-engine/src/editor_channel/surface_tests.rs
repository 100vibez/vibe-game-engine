//! Frames as IOSurfaces on macOS (REQ-CORE-020, ADR-0137). The tests need a GPU of Metal; they
//! return early without one.

use std::process::{Child, Command};

use super::chosen::ChosenSender;
use super::frames::FrameSender;
use super::link::split;
use super::play::run_with;
use super::tests::{accept, cube_scene, next, PATIENCE};
use super::*;
use crate::render::test_gpu::headless;

/// The colour that the game of the first test clears each slot to: red, green, blue, white
/// and black, which an sRGB texture stores exactly.
fn colour(slot: u32) -> ([u8; 4], wgpu::Color) {
    let [r, g, b] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 1], [0, 0, 0]][slot as usize % 5];
    let float = |c: u8| f64::from(c);
    let colour = wgpu::Color {
        r: float(r),
        g: float(g),
        b: float(b),
        a: 1.0,
    };
    ([r * 255, g * 255, b * 255, 255], colour)
}

/// The GPU of a test, `None` without one.
fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let context = headless(1, 1)?;
    Some((context.device.clone(), context.queue.clone()))
}

/// Clears `texture` to `colour` on the GPU.
fn clear(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, colour: wgpu::Color) {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(colour),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    queue.submit([encoder.finish()]);
}

/// The pixel of `texture` at `(x, y)`.
fn pixel(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    x: u32,
    y: u32,
) -> [u8; 4] {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let origin = wgpu::Origin3d { x, y, z: 0 };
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

/// The game of the first test, as a process of its own: clears three slots of IOSurfaces to
/// their colours and hands them over. Run as a test of its own, it does nothing.
#[test]
fn program_that_clears_iosurfaces() {
    let Ok(variable) = std::env::var(EDITOR_CHANNEL) else {
        return;
    };
    let mut link = Link::connect(&variable).expect("the game reaches the editor");
    let (device, queue) = gpu().expect("the game's GPU");
    let ToGame::Stores(kinds) = next(&link) else {
        panic!("the editor says the stores first");
    };
    let mut sender = ChosenSender::new(split(&variable).expect("a key").1);
    sender.offered(&kinds);
    let frames = sender.make(&device, (64, 32), 1).expect("the frames");
    link.send(&ToEditor::Frames(frames)).expect("sent");
    for slot in 0..3 {
        let target = sender.target(slot).expect("a texture");
        clear(&device, &queue, &target, colour(slot).1);
        sender.submit(&device, &queue, slot).expect("submitted");
    }
    let mut drawn = Vec::new();
    while drawn.len() < 3 {
        drawn.extend(sender.finished(&device, PATIENCE).expect("drawn"));
    }
    for (number, slot) in drawn.into_iter().enumerate() {
        let number = number as u64;
        link.send(&ToEditor::Frame {
            set: 1,
            slot,
            number,
            view: FrameView::default(),
        })
        .expect("sent");
    }
    // Until the editor closes the channel.
    while !matches!(link.receive(PATIENCE), Received::Closed) {}
}

/// Starts this test program again as the game of `test`, with the channel of `listener`.
fn start_game(listener: &GameListener, test: &str) -> Child {
    let program = std::env::current_exe().expect("this test program");
    let name = format!("editor_channel::surface_tests::{test}");
    Command::new(program)
        .args(["--exact", &name, "--nocapture", "--test-threads=1"])
        .env(EDITOR_CHANNEL, listener.variable().expect("the address"))
        .spawn()
        .expect("the game starts")
}

#[test]
fn req_core_020_frames_that_a_game_process_draws_arrive_in_the_editors_textures() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut listener = GameListener::open().expect("a port");
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    assert!(
        matches!(stores.first(), Some(StoreKind::Surface { .. })),
        "IOSurfaces first: {stores:?}"
    );
    assert_eq!(stores.last(), Some(&StoreKind::File));
    let mut game = start_game(&listener, "program_that_clears_iosurfaces");
    let mut editor = accept(&listener);
    listener.check_hello(&next(&editor)).expect("the hello");
    editor.send(&ToGame::Stores(stores)).expect("sent");
    let ToEditor::Frames(frames) = next(&editor) else {
        panic!("the frames come first");
    };
    assert!(
        matches!(frames.store, FrameStore::Surface { .. }),
        "{frames:?}"
    );
    assert_eq!((frames.width, frames.height, frames.slots), (64, 32, 5));
    let mut receiver = listener.open_receiver(&frames).expect("the surfaces open");
    let mut shown = Vec::new();
    for _ in 0..3 {
        let ToEditor::Frame { set: 1, slot, .. } = next(&editor) else {
            panic!("a frame of the set");
        };
        let texture = receiver.show(&device, &queue, slot).expect("shown");
        assert_eq!((texture.width(), texture.height()), (64, 32));
        assert_eq!(
            pixel(&device, &queue, &texture, 63, 31),
            colour(slot).0,
            "slot {slot}"
        );
        shown.push(slot);
    }
    // The editor read the first two in place; its GPU is done with them now.
    let mut returned = receiver.returned();
    returned.sort_unstable();
    let mut read = shown[..2].to_vec();
    read.sort_unstable();
    assert_eq!(returned, read);
    assert_eq!(receiver.close(), [shown[2]], "the one shown last is held");
    drop(editor);
    let status = game.wait().expect("the game ends");
    assert!(status.success(), "{status}");
}

/// The editor's end of the next test: offers IOSurfaces, shows frames in place, and resizes.
fn show_iosurfaces(mut listener: GameListener) -> Vec<FrameSet> {
    let (device, queue) = gpu().expect("the editor's GPU");
    let mut editor = accept(&listener);
    listener.check_hello(&next(&editor)).expect("the hello");
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    editor.send(&ToGame::Stores(stores)).expect("sent");
    let size = |width, height| ToGame::Size {
        width,
        height,
        scale: 2.0,
    };
    editor.send(&size(64, 48)).expect("sent");
    let ToEditor::Frames(frames) = next(&editor) else {
        panic!("the frames come first");
    };
    let mut receiver = listener.open_receiver(&frames).expect("the surfaces open");
    let mut slots = Vec::new();
    for _ in 0..4 {
        let ToEditor::Frame { set: 1, slot, .. } = next(&editor) else {
            panic!("a frame of the set");
        };
        let texture = receiver.show(&device, &queue, slot).expect("shown");
        let middle = pixel(&device, &queue, &texture, 32, 24);
        assert_ne!(middle, pixel(&device, &queue, &texture, 0, 0), "the cube");
        editor.send(&ToGame::Shown { set: 1, slot }).expect("sent");
        for slot in receiver.returned() {
            editor.send(&ToGame::Taken { set: 1, slot }).expect("sent");
        }
        slots.push(slot);
    }
    assert!(slots.windows(2).all(|pair| pair[0] != pair[1]), "{slots:?}");
    // A new size makes a new set, of IOSurfaces again.
    editor.send(&size(32, 16)).expect("sent");
    let resized = loop {
        match next(&editor) {
            ToEditor::Frames(resized) => break resized,
            // Not shown: the game gets them back.
            ToEditor::Frame { set, slot, .. } => {
                editor.send(&ToGame::Taken { set, slot }).expect("sent");
            }
            other => panic!("{other:?}"),
        }
    };
    for slot in receiver.close() {
        editor.send(&ToGame::Taken { set: 1, slot }).expect("sent");
    }
    listener
        .open_receiver(&resized)
        .expect("the new surfaces open");
    assert!(matches!(next(&editor), ToEditor::Frame { set: 2, .. }));
    vec![frames, resized]
}

#[test]
fn req_core_020_the_game_draws_into_iosurfaces_that_the_editor_offers_and_resizes_them() {
    if gpu().is_none() {
        return;
    }
    let listener = GameListener::open().expect("a port");
    let variable = listener.variable().expect("the address");
    let editor = std::thread::spawn(move || show_iosurfaces(listener));
    let app = crate::Game::new().scene_document(cube_scene()).into_app();
    let link = Link::connect(&variable).expect("the game connects");
    let key = split(&variable).expect("a key").1;
    // Returns when the editor has closed the channel.
    run_with(app, link, Box::new(ChosenSender::new(key)));
    let sets = editor.join().expect("the editor's end passed");
    assert_eq!(
        sets.iter()
            .map(|set| (set.set, set.width, set.height))
            .collect::<Vec<_>>(),
        [(1, 64, 48), (2, 32, 16)]
    );
    assert!(sets
        .iter()
        .all(|set| matches!(set.store, FrameStore::Surface { .. })));
}

/// The store of the set that `sender` makes.
fn store_of(sender: &mut ChosenSender, device: &wgpu::Device, set: u32) -> FrameStore {
    sender.make(device, (16, 8), set).expect("frames").store
}

#[test]
fn req_core_020_frames_go_through_a_file_when_iosurfaces_are_not_offered_or_cannot_be_used() {
    let Some((device, _)) = gpu() else {
        return;
    };
    let mut listener = GameListener::open().expect("a port");
    assert_eq!(
        listener.stores(None),
        [StoreKind::File],
        "no GPU, no IOSurfaces"
    );
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    let key = split(&listener.variable().expect("the address"))
        .expect("a key")
        .1
        .to_owned();
    let is_file = |store: &FrameStore| matches!(store, FrameStore::File { .. });

    let mut sender = ChosenSender::new(&key);
    assert!(is_file(&store_of(&mut sender, &device, 1)), "not offered");
    sender.offered(&[StoreKind::File]);
    assert!(
        is_file(&store_of(&mut sender, &device, 2)),
        "only a file offered"
    );

    let Some(StoreKind::Surface { gpu, service }) = stores.first().cloned() else {
        panic!("IOSurfaces offered: {stores:?}");
    };
    let mut other_gpu = ChosenSender::new(&key);
    other_gpu.offered(&[StoreKind::Surface {
        gpu: gpu.wrapping_add(1),
        service,
    }]);
    assert!(
        is_file(&store_of(&mut other_gpu, &device, 1)),
        "another GPU"
    );

    let mut refused = ChosenSender::new(&key);
    refused.offered(&stores);
    let store = store_of(&mut refused, &device, 1);
    assert_eq!(store, FrameStore::Surface { gpu });
    // The editor receives the surfaces, which the game sent before it named the set.
    listener
        .open_receiver(&FrameSet {
            set: 1,
            width: 16,
            height: 8,
            slots: 5,
            store,
        })
        .expect("opened");
    refused.refused();
    assert!(is_file(&store_of(&mut refused, &device, 2)), "refused");
}

#[test]
fn req_core_020_the_channel_names_the_iosurfaces_by_their_gpu() {
    let stores = ToGame::Stores(vec![
        StoreKind::Surface {
            gpu: 7,
            service: "vibe-engine.frames.1.00".to_owned(),
        },
        StoreKind::File,
    ]);
    let text = r#"{"Stores":[{"Surface":{"gpu":7,"service":"vibe-engine.frames.1.00"}},"File"]}"#;
    assert_eq!(serde_json::to_string(&stores).expect("written"), text);
    assert_eq!(serde_json::from_str::<ToGame>(text).expect("read"), stores);
    let shown = ToGame::Shown { set: 2, slot: 4 };
    let text = r#"{"Shown":{"set":2,"slot":4}}"#;
    assert_eq!(serde_json::to_string(&shown).expect("written"), text);
    let refused = ToGame::Refused { set: 2 };
    assert_eq!(
        serde_json::to_string(&refused).expect("written"),
        r#"{"Refused":{"set":2}}"#
    );
    let store = FrameStore::Surface { gpu: 7 };
    assert_eq!(
        serde_json::to_string(&store).expect("written"),
        r#"{"Surface":{"gpu":7}}"#
    );
    const { assert!(CHANNEL_VERSION >= 2, "version 2 added these messages") };
}

#[test]
fn req_core_020_surfaces_of_another_key_are_not_opened() {
    let Some((device, _)) = gpu() else {
        return;
    };
    let mut listener = GameListener::open().expect("a port");
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    let mut stranger = ChosenSender::new("not the key");
    stranger.offered(&stores);
    let store = store_of(&mut stranger, &device, 1);
    let set = FrameSet {
        set: 1,
        width: 16,
        height: 8,
        slots: 5,
        store,
    };
    let refused = listener.open_receiver(&set).err().expect("not opened");
    assert!(refused.contains("in time"), "{refused}");
}

/// A resize, then a refusal while earlier pictures can still be in flight.
fn camera_across_stores(mut listener: GameListener) {
    let (device, _) = gpu().expect("Metal");
    let mut editor = accept(&listener);
    listener.check_hello(&next(&editor)).expect("hello");
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    editor.send(&ToGame::Stores(stores)).expect("stores");
    let place = glam::Mat4::from_translation(glam::Vec3::Z * 5.);
    let projection = vibe_renderer::Camera::orthographic(7., 0.1, 50.).projection;
    let request = CameraRequest {
        serial: 16,
        editor: Some((place, projection)),
    };
    editor.send(&ToGame::Camera(request)).expect("camera");
    let resize = |width| ToGame::Size {
        width,
        height: 48,
        scale: 2.,
    };
    editor.send(&resize(64)).expect("size");
    let mut target = 1;
    loop {
        match next(&editor) {
            ToEditor::Frames(set) => {
                assert_eq!(set.set, target);
                assert_eq!(matches!(set.store, FrameStore::Surface { .. }), target < 3);
            }
            ToEditor::Frame {
                set, slot, view, ..
            } => {
                let camera = view.camera.expect("editor lens");
                assert!(view.editor_camera && view.camera_serial == 16);
                assert_eq!(camera.position().z, 5.);
                assert_eq!(camera.size().x, if set == 1 { 64. } else { 80. });
                if set == target {
                    match target {
                        1 => editor.send(&resize(80)).expect("resize"),
                        2 => editor.send(&ToGame::Refused { set }).expect("fallback"),
                        _ => return,
                    }
                    target += 1;
                }
                editor.send(&ToGame::Taken { set, slot }).expect("taken");
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn req_core_031_an_editor_camera_survives_surface_resize_and_file_fallback() {
    if gpu().is_none() {
        eprintln!("No shareable Metal GPU, only file coverage available");
        return;
    }
    let listener = GameListener::open().expect("port");
    let variable = listener.variable().expect("address");
    let editor = std::thread::spawn(move || camera_across_stores(listener));
    let app = crate::Game::new().scene_document(cube_scene()).into_app();
    let link = Link::connect(&variable).expect("connect");
    let key = split(&variable).expect("key").1;
    run_with(app, link, Box::new(ChosenSender::new(key)));
    editor.join().expect("editor checked both stores");
}
