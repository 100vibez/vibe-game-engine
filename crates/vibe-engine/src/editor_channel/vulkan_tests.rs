//! Linux shared-frame tests. A child process draws into the imported allocations.

use std::process::{Child, Command};

use super::chosen::ChosenSender;
use super::frames::FrameSender;
use super::link::split;
use super::tests::{accept, next, PATIENCE};
use super::*;

pub(super) fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let context = crate::render::test_gpu::headless(1, 1)?;
    eprintln!("Default renderer adapter: {:?}", context.adapter.get_info());
    Some((context.device, context.queue))
}

pub(super) fn colour(number: u32) -> ([u8; 4], wgpu::Color) {
    let palette = [
        [1, 0, 0, 1],
        [0, 1, 0, 1],
        [0, 0, 1, 1],
        [1, 1, 1, 1],
        [0, 0, 0, 1],
        [0, 1, 1, 1],
        [1, 0, 1, 1],
        [1, 1, 0, 1],
        [0, 0, 0, 0],
        [1, 0, 0, 0],
    ];
    let [r, g, b, a] = palette[number as usize % palette.len()];
    (
        [r * 255, g * 255, b * 255, a * 255],
        wgpu::Color {
            r: r.into(),
            g: g.into(),
            b: b.into(),
            a: a.into(),
        },
    )
}

pub(super) fn clear(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    colour: wgpu::Color,
) {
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

pub(super) fn compare_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    expected: [u8; 4],
) {
    assert_eq!(texture.width(), 64);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * u64::from(texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
    assert!(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == expected),
        "expected {expected:?}; first pixel {:?}",
        &bytes[..4]
    );
}

fn start_game(listener: &GameListener, test: &str) -> Child {
    let name = format!("editor_channel::vulkan_tests::{test}");
    Command::new(std::env::current_exe().expect("test program"))
        .args(["--exact", &name, "--nocapture", "--test-threads=1"])
        .env(EDITOR_CHANNEL, listener.variable().expect("address"))
        .spawn()
        .expect("game starts")
}

fn draw_frame(
    sender: &mut ChosenSender,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slot: u32,
    number: u32,
) {
    sender.prepare(device, queue, slot).expect("acquire slot");
    clear(
        device,
        queue,
        &sender.target(slot).expect("target"),
        colour(number).1,
    );
    sender.submit(device, queue, slot).expect("submitted");
    loop {
        let ready = sender.finished(device, PATIENCE).expect("finished");
        if ready.contains(&slot) {
            break;
        }
    }
}

#[test]
fn program_that_clears_vulkan_frames() {
    let Ok(variable) = std::env::var(EDITOR_CHANNEL) else {
        return;
    };
    let (device, queue) = gpu().expect("game GPU");
    serve_frames(&variable, &device, &queue, false);
}

fn serve_frames(variable: &str, device: &wgpu::Device, queue: &wgpu::Queue, software: bool) {
    let mut link = Link::connect(variable).expect("editor connects");
    let ToGame::Stores(kinds) = next(&link) else {
        panic!("Stores");
    };
    if software {
        let Some(StoreKind::Vulkan { gpu, .. }) = kinds.first() else {
            panic!("hardware editor must offer Vulkan sharing");
        };
        assert_ne!(super::vulkan_frames::gpu_id(device, true), Some(*gpu));
    }
    let mut sender = ChosenSender::new(split(variable).expect("key").1);
    sender.offered(&kinds);
    let frames = sender.make(device, (64, 32), 1).expect("frames");
    let count = frames.slots;
    link.send(&ToEditor::Frames(frames)).expect("sent");
    let mut held = Vec::new();
    for number in 0..10 {
        let slot = number % count;
        while held.contains(&slot) {
            if let ToGame::Taken { set, slot } = next(&link) {
                sender.taken(set, slot);
                held.retain(|held| *held != slot);
            }
        }
        draw_frame(&mut sender, device, queue, slot, number);
        held.push(slot);
        link.send(&ToEditor::Frame {
            set: 1,
            slot,
            number: number.into(),
            view: FrameView::default(),
        })
        .expect("sent");
        wait_for_ack(&link, &mut sender, &mut held, slot);
    }
    while !matches!(link.receive(PATIENCE), Received::Closed) {}
}

fn wait_for_ack(
    link: &Link<ToEditor, ToGame>,
    sender: &mut ChosenSender,
    held: &mut Vec<u32>,
    slot: u32,
) {
    loop {
        match next(link) {
            ToGame::Shown { slot: shown, .. } if shown == slot => break,
            ToGame::Taken { set, slot: taken } => {
                sender.taken(set, taken);
                held.retain(|held| *held != taken);
                if taken == slot {
                    break;
                }
            }
            _ => {}
        }
    }
}

#[test]
fn req_core_029_frames_from_another_process_match_every_pixel_in_every_slot() {
    let Some((device, queue)) = gpu() else {
        eprintln!("fallback only: no GPU");
        return;
    };
    let mut listener = GameListener::open().expect("listener");
    let mut game = start_game(&listener, "program_that_clears_vulkan_frames");
    listener.expect_process(game.id());
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    let mut link = accept(&listener);
    listener.check_hello(&next(&link)).expect("hello");
    link.send(&ToGame::Stores(stores)).expect("stores");
    let ToEditor::Frames(set) = next(&link) else {
        panic!("Frames");
    };
    let shared = matches!(set.store, FrameStore::Vulkan { .. });
    eprintln!(
        "REQ-CORE-029 pixels: {}",
        if shared {
            "shared Vulkan path"
        } else {
            "fallback only"
        }
    );
    if std::env::var_os("VIBE_REQUIRE_SHARED_VULKAN").is_some() {
        assert!(shared, "{set:?}");
    }
    compare_frames(&listener, &mut link, &set, (&device, &queue), shared);
    drop(link);
    assert!(game.wait().expect("game exits").success());
}

fn compare_frames(
    listener: &GameListener,
    link: &mut Link<ToGame, ToEditor>,
    set: &FrameSet,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    shared: bool,
) {
    let mut receiver = listener.open_receiver(set).expect("opened");
    let mut seen = std::collections::HashSet::new();
    for number in 0..10 {
        let ToEditor::Frame {
            set: id,
            slot,
            number: actual,
            ..
        } = next(link)
        else {
            panic!("Frame");
        };
        assert_eq!(actual, u64::from(number));
        let texture = receiver.show(device, queue, slot).expect("show");
        receiver.presented(slot).expect("presented");
        compare_pixels(device, queue, &texture, colour(number).0);
        seen.insert(slot);
        for returned in receiver.returned() {
            link.send(&ToGame::Taken {
                set: id,
                slot: returned,
            })
            .expect("taken");
        }
        if shared {
            link.send(&ToGame::Shown { set: id, slot }).expect("shown");
        }
    }
    assert_eq!(seen.len(), set.slots as usize);
}

#[test]
fn req_core_029_incompatible_offers_and_old_refusal_latch_file_fallback() {
    let Some((device, _)) = gpu() else {
        eprintln!("fallback only: no GPU");
        return;
    };
    let mut listener = GameListener::open().expect("listener");
    listener.expect_process(std::process::id());
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    let mut sender = ChosenSender::new(
        split(&listener.variable().expect("variable"))
            .expect("key")
            .1,
    );
    sender.offered(&[StoreKind::File]);
    assert!(matches!(
        sender.make(&device, (64, 32), 1).expect("frames").store,
        FrameStore::File { .. }
    ));
    let Some(StoreKind::Vulkan { gpu, socket }) = stores.first() else {
        eprintln!("fallback only: cannot import Vulkan memory");
        return;
    };
    wrong_gpu_falls_back(&device, *gpu, socket);
    old_refusal(&device, &listener, &stores);
    assert!(matches!(
        sender.make(&device, (64, 48), 2).expect("latched").store,
        FrameStore::File { .. }
    ));
}

fn old_refusal(device: &wgpu::Device, listener: &GameListener, stores: &[StoreKind]) {
    let variable = listener.variable().expect("variable");
    let mut shared = ChosenSender::new(split(&variable).expect("key").1);
    shared.offered(stores);
    let first = shared.make(device, (64, 32), 1).expect("frames");
    if !matches!(first.store, FrameStore::Vulkan { .. }) {
        eprintln!("fallback only: cannot export Vulkan memory");
        return;
    }
    eprintln!("shared Vulkan path: refusal of previous set");
    let _first = listener.open_receiver(&first).expect("first import record");
    let second = shared.make(device, (64, 48), 2).expect("second");
    let _second = listener
        .open_receiver(&second)
        .expect("second import record");
    assert!(shared.refused_vulkan(1));
    for (set, height) in [(3, 64), (4, 80)] {
        let frame = shared
            .make(&device, (64, height), set)
            .expect("fallback after refusal");
        assert!(matches!(frame.store, FrameStore::File { .. }));
    }
}

fn wrong_gpu_falls_back(device: &wgpu::Device, gpu: VulkanGpuId, socket: &std::path::Path) {
    for wrong in [
        VulkanGpuId {
            device: [0; 16],
            driver: gpu.driver,
        },
        VulkanGpuId {
            device: gpu.device,
            driver: [0; 16],
        },
    ] {
        let mut mismatch = ChosenSender::new("key");
        mismatch.offered(&[StoreKind::Vulkan {
            gpu: wrong,
            socket: socket.to_path_buf(),
        }]);
        assert!(matches!(
            mismatch.make(device, (64, 32), 1).expect("fallback").store,
            FrameStore::File { .. }
        ));
    }
}

mod resize;

mod fallback;
