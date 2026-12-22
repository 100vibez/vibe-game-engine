//! A replacement may happen with both unannounced GPU work and editor-owned slots.

use super::*;
use crate::editor_channel::vulkan_tests::{clear, colour, compare_pixels, gpu};
use crate::editor_channel::{FrameGpu, GameListener, StoreKind};

fn draw(sender: &mut VulkanSender, device: &wgpu::Device, queue: &wgpu::Queue, slot: u32) {
    sender.prepare(device, queue, slot).expect("prepare");
    clear(
        device,
        queue,
        &sender.target(slot).expect("slot"),
        colour(slot).1,
    );
    sender.submit(device, queue, slot).expect("submit");
}

#[test]
fn req_core_029_retired_set_keeps_pending_work_and_editor_owned_slots() {
    let Some((device, queue)) = gpu() else {
        eprintln!("fallback only: no GPU");
        return;
    };
    let mut listener = GameListener::open().expect("listener");
    listener.expect_process(std::process::id());
    let offer = listener.stores(Some(FrameGpu::of(&device)));
    let Some(StoreKind::Vulkan { gpu, socket }) = offer.first() else {
        eprintln!("fallback only: no import");
        return;
    };
    let mut sender = VulkanSender::new(*gpu, socket.clone(), &listener.key);
    let Ok(first) = sender.make(&device, (64, 32), 1) else {
        eprintln!("fallback only: no export");
        return;
    };
    eprintln!("shared Vulkan path: retirement with submitted GPU work");
    verify_retirement(&device, &queue, &listener, &mut sender, &first);
}

fn verify_retirement(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    listener: &GameListener,
    sender: &mut VulkanSender,
    first: &FrameSet,
) {
    let mut reader = listener.open_receiver(first).expect("record");
    for slot in 0..3 {
        draw(sender, device, queue, slot);
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    assert_eq!(
        sender.finished(device, Duration::ZERO).expect("finished"),
        vec![0, 1, 2]
    );
    reader.show(device, queue, 0).expect("show first");
    reader.presented(0).expect("presented");
    let old = reader.show(device, queue, 1).expect("show second");
    reader.presented(1).expect("presented");
    // Two more submissions are in flight; slot 2 is queued, 1 shown, 0 being released.
    draw(sender, device, queue, 3);
    draw(sender, device, queue, 4);
    let second = sender.make(device, (64, 48), 2).expect("second");
    let _second = listener.open_receiver(&second).expect("second record");
    assert_eq!(sender.retired.len(), 1);
    assert_eq!(
        sender.retired[0].pending.len(),
        2,
        "discarded submissions retain their textures"
    );
    assert_eq!(sender.retired[0].handed, vec![0, 1, 2]);
    reader.stop_accepting();
    compare_pixels(device, queue, &old, colour(1).0);
    sender.returned(1, 2);
    sender.reap(device).expect("reap old submissions");
    assert_eq!(sender.retired[0].handed, vec![0, 1]);
    reader.retire();
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    let mut returned = reader.returned();
    returned.sort_unstable();
    assert_eq!(returned, vec![0, 1]);
    sender.returned(1, 0);
    assert_eq!(sender.retired[0].handed, vec![1]);
    sender.returned(1, 1);
    assert!(sender.retired.is_empty());
}
