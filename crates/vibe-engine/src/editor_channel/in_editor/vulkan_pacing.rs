//! The real five-slot store obeys the pacing rules across a resize and delayed acknowledgments.

use super::*;
use crate::editor_channel::chosen::ChosenSender;
use crate::editor_channel::vulkan_tests::{clear, colour, compare_pixels, gpu};
use crate::editor_channel::{FrameGpu, FrameReceiver, FrameStore, GameListener};

struct Playing {
    play: PlayInEditor,
    listener: GameListener,
    game: (wgpu::Device, wgpu::Queue),
    editor: (wgpu::Device, wgpu::Queue),
}

impl Playing {
    fn new() -> Option<Self> {
        let (Some(game), Some(editor)) = (gpu(), gpu()) else {
            eprintln!("fallback only: no GPU");
            return None;
        };
        let mut listener = GameListener::open().expect("listener");
        listener.expect_process(std::process::id());
        let mut play = PlayInEditor::new(Box::new(ChosenSender::new(&listener.key)));
        play.offered(&listener.stores(Some(FrameGpu::of(&editor.0))));
        play.resize(64, 32, 1.0);
        Some(Self {
            play,
            listener,
            game,
            editor,
        })
    }

    fn submit(&mut self, size: (u32, u32), number: u32) -> u32 {
        assert!(self.play.may_draw());
        let (slot, texture) = self
            .play
            .target((&self.game.0, &self.game.1), size)
            .expect("target");
        clear(&self.game.0, &self.game.1, &texture, colour(number).1);
        self.play
            .submit((&self.game.0, &self.game.1), slot, FrameView::default())
            .expect("submit");
        slot
    }

    fn collect(&mut self) {
        while self.play.reading_back() {
            self.play
                .collect(&self.game.0, std::time::Duration::from_secs(5))
                .expect("collect");
        }
    }

    fn draw(&mut self, size: (u32, u32), number: u32) -> u32 {
        let slot = self.submit(size, number);
        self.collect();
        slot
    }

    fn receiver(&self) -> Box<dyn FrameReceiver> {
        self.listener
            .open_receiver(self.play.frames.as_ref().expect("set"))
            .expect("receiver")
    }

    fn show(&mut self, reader: &mut dyn FrameReceiver, slot: u32) -> wgpu::Texture {
        let texture = reader
            .show(&self.editor.0, &self.editor.1, slot)
            .expect("shown");
        reader.presented(slot).expect("presented");
        self.play.shown(reader.set().set, slot);
        texture
    }

    fn compare(&self, texture: &wgpu::Texture, number: u32) {
        compare_pixels(&self.editor.0, &self.editor.1, texture, colour(number).0);
    }
}

#[test]
fn req_core_029_shared_store_paces_three_unshown_and_keeps_late_shown_slot() {
    let Some(mut game) = Playing::new() else {
        return;
    };
    for number in 0..2 {
        assert_eq!(game.draw((64, 32), number), number);
    }
    assert_eq!(game.submit((64, 32), 2), 2);
    assert!(
        !game.play.may_draw(),
        "three unshown frames block drawing while GPU work is pending"
    );
    game.collect();
    let set = game.play.frames.as_ref().expect("set");
    if !matches!(set.store, FrameStore::Vulkan { .. }) {
        assert!(
            std::env::var_os("VIBE_REQUIRE_SHARED_VULKAN").is_none(),
            "shared Vulkan store required"
        );
        eprintln!("fallback only: no shared Vulkan store");
        return;
    }
    eprintln!("shared Vulkan path: pacing, five occupied slots and delayed Shown");
    let mut reader = game.receiver();
    let old_display = fill_ring(&mut game, reader.as_mut());
    resize_with_late_ack(&mut game, reader.as_mut(), &old_display);
}

fn fill_ring(game: &mut Playing, reader: &mut dyn FrameReceiver) -> wgpu::Texture {
    assert!(!game.play.may_draw(), "three unshown frames block drawing");
    let first = game.show(reader, 0);
    assert!(
        game.play.may_draw(),
        "Shown removes one from the unshown count"
    );
    assert!(game.play.held.contains(&(1, 0)));
    assert_eq!(game.draw((64, 32), 3), 3);
    // Submit a read of slot zero before the next image replaces it. The editor has not polled
    // its release or sent Taken yet, even if the driver has already completed the work.
    submit_read(&game.editor.0, &game.editor.1, &first);
    let second = game.show(reader, 1);
    assert_eq!(game.draw((64, 32), 4), 4);
    assert!(!game.play.may_draw());
    assert_eq!(game.play.handed, vec![(1, 2), (1, 3), (1, 4)]);
    assert_eq!(game.play.held, vec![(1, 0), (1, 1)]);
    assert_eq!(
        game.play.free_slot(),
        None,
        "three queued, one shown, one still read"
    );
    second
}

fn resize_with_late_ack(
    game: &mut Playing,
    reader: &mut dyn FrameReceiver,
    old_display: &wgpu::Texture,
) {
    game.play.resize(64, 48, 1.0);
    assert!(
        !game.play.may_draw(),
        "resize requested with all five slots occupied"
    );
    // Return a queued frame unread. The other queued frames and the shown/fading slots remain
    // the editor's; a new frame can now be drawn into the new set.
    game.play.taken(1, 4);
    assert!(game.play.may_draw());
    assert_eq!(game.draw((64, 48), 5), 0);
    assert_eq!(game.play.frames.as_ref().expect("new set").set, 2);
    assert!(
        !game.play.may_draw(),
        "two old queued frames and one new wait"
    );
    game.compare(old_display, 1);
    let late = game.show(reader, 2);
    game.compare(&late, 2);
    assert!(
        game.play.may_draw(),
        "late Shown must remove the old frame from pacing"
    );
    assert!(
        game.play.held.contains(&(1, 2)),
        "old slot remains held until Taken"
    );
    assert!(!game.play.handed.contains(&(1, 2)));
    assert!(game.play.handed.contains(&(2, 0)), "new set still unshown");
    let last = game.show(reader, 3);
    game.compare(&last, 3);
    reader.retire();
    game.editor
        .0
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    assert!(
        game.play.held.contains(&(1, 2)),
        "GPU completion alone does not return the slot"
    );
    for slot in reader.returned() {
        game.play.taken(1, slot);
    }
    assert!(
        !game.play.held.contains(&(1, 2)),
        "Taken returned the old slot"
    );
    assert!(
        game.play.handed.contains(&(2, 0)),
        "old Taken does not return the new slot"
    );
}

fn submit_read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * u64::from(texture.height()),
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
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
}
