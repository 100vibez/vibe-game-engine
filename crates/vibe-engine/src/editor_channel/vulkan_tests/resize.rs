//! New sets, views, late acknowledgements and latched fallback through PlayInEditor.

use super::*;

fn make_view(number: u32, size: (u32, u32)) -> FrameView {
    FrameView {
        camera_serial: number.into(),
        camera: Some(vibe_renderer::CameraView::new(
            &vibe_renderer::Camera::default(),
            glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.0, number as f32 + 5.0)),
            glam::Vec2::new(size.0 as f32, size.1 as f32),
        )),
        places: vec![Placed {
            id: uuid::Uuid::nil(),
            place: glam::Mat4::from_translation(glam::Vec3::new(number as f32, 0.0, 0.0)),
            parent: glam::Mat4::from_translation(glam::Vec3::new(0.0, number as f32, 0.0)),
        }],
        ..Default::default()
    }
}

fn draw(
    play: &mut PlayInEditor,
    gpu: (&wgpu::Device, &wgpu::Queue),
    size: (u32, u32),
    number: u32,
) -> u32 {
    let (slot, texture) = play.target(gpu, size).expect("target");
    clear(gpu.0, gpu.1, &texture, colour(number).1);
    play.submit(gpu, slot, make_view(number, size))
        .expect("submit");
    slot
}

fn collect(play: &mut PlayInEditor, device: &wgpu::Device) -> Vec<ToEditor> {
    let start = std::time::Instant::now();
    while play.reading_back() {
        assert!(start.elapsed() < PATIENCE);
        play.collect(device, PATIENCE).expect("collect");
    }
    std::mem::take(&mut play.outbox)
}

fn set_and_frame(messages: &[ToEditor], number: u32) -> FrameSet {
    let set = messages
        .iter()
        .find_map(|message| match message {
            ToEditor::Frames(set) => Some(set.clone()),
            _ => None,
        })
        .expect("new set");
    assert!(messages.iter().any(|message| matches!(message, ToEditor::Frame { set: id, view, .. } if *id == set.set && *view == make_view(number, (set.width, set.height)))));
    set
}

#[test]
fn req_core_029_view_and_late_replies_across_resize_and_fallback() {
    let Some((device, queue)) = gpu() else {
        eprintln!("fallback only: no GPU");
        return;
    };
    let mut listener = GameListener::open().expect("listener");
    listener.expect_process(std::process::id());
    let variable = listener.variable().expect("variable");
    let mut play = PlayInEditor::new(Box::new(ChosenSender::new(
        split(&variable).expect("key").1,
    )));
    play.offered(&listener.stores(Some(FrameGpu::of(&device))));
    let gpu = (&device, &queue);
    play.resize(64, 32, 1.0);
    let first_slot = draw(&mut play, gpu, (64, 32), 1);
    let first = set_and_frame(&collect(&mut play, &device), 1);
    let shared = matches!(first.store, FrameStore::Vulkan { .. });
    eprintln!(
        "REQ-CORE-029 view and resize: {}",
        if shared {
            "shared Vulkan path"
        } else {
            "fallback only"
        }
    );
    let _first = listener.open_receiver(&first).expect("record");
    play.resize(64, 48, 1.0);
    let second_slot = draw(&mut play, gpu, (64, 48), 2);
    let second = set_and_frame(&collect(&mut play, &device), 2);
    let _second = listener.open_receiver(&second).expect("record");
    play.shown(first.set, first_slot);
    assert!(play.may_draw());
    play.taken(first.set, first_slot);
    if shared {
        play.refused(first.set);
    }
    play.shown(second.set, second_slot);
    play.taken(second.set, second_slot);
    play.resize(64, 64, 1.0);
    draw(&mut play, gpu, (64, 64), 3);
    let third = set_and_frame(&collect(&mut play, &device), 3);
    assert!(matches!(third.store, FrameStore::File { .. }));
}
