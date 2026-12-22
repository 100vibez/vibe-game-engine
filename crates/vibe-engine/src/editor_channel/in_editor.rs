//! What a game that the editor plays in its Viewport keeps in place of a window: the size
//! and the scale of the Viewport, the frames that the renderer draws into, and the pacing of
//! the frames (REQ-CORE-019).
//!
//! The pacing, as a swapchain that keeps two frames queued paces a game in its own window
//! (ADR-0103, "The pacing"): a set has a ring of slots, and the game draws into a slot that is
//! free, neither being read back nor handed to the editor and not yet returned, so it never
//! draws into a frame that the editor may still read. At most [`UNSHOWN`] of its frames are
//! not yet shown, those that the GPU reads back while the game draws the next among them, and
//! the editor shows one on each of its frames, the oldest first. So the game draws no faster
//! than the editor shows its frames, and as fast as it can when it is the slower one. A frame
//! that the editor shows in place (`Shown`, ADR-0137) is shown, and its slot stays the
//! editor's until it is returned.

use uuid::Uuid;

use super::frames::FrameSender;
use super::{FrameSet, FrameView, StoreKind, ToEditor};

/// How many frames of the game may be read back or wait for the editor at once: the one that
/// the editor shows next, one more as a swapchain keeps two, and one that the GPU reads back.
pub(super) const UNSHOWN: usize = 3;

/// A game that the editor plays in its Viewport, in place of a window.
///
/// The loop of the game for the editor inserts it; the renderer draws into its frames when it
/// is there.
pub(crate) struct PlayInEditor {
    sender: Box<dyn FrameSender>,
    /// The size of the Viewport, in pixels, until the editor said none.
    size: Option<(u32, u32)>,
    /// The pixels to a point of the editor.
    scale: f32,
    /// The set of frames that the renderer draws into.
    frames: Option<FrameSet>,
    /// The slots of the set whose frames are read back and not yet in place.
    submitted: Vec<u32>,
    /// What the editor is told of each frame that is read back, by its slot (ADR-0130).
    views: Vec<(u32, FrameView)>,
    /// The entities whose places the editor watches (REQ-CORE-027).
    watched: Vec<Uuid>,
    pub(crate) camera: super::CameraRequest,
    /// The frames handed to the editor, not yet shown and not returned: their set and slot.
    handed: Vec<(u32, u32)>,
    /// The frames that the editor shows in place and has not returned: their set and slot.
    held: Vec<(u32, u32)>,
    /// The editor could not open the set made last: the next frame makes another.
    remake: bool,
    /// How many frames were started.
    pub(super) started: u64,
    /// How many frames were handed over.
    number: u64,
    /// The messages for the editor that the loop has not sent yet.
    pub(super) outbox: Vec<ToEditor>,
}
vibe_core::resource!(PlayInEditor);

impl PlayInEditor {
    pub(crate) fn new(sender: Box<dyn FrameSender>) -> Self {
        Self {
            sender,
            size: None,
            scale: 1.0,
            frames: None,
            submitted: Vec::new(),
            views: Vec::new(),
            watched: Vec::new(),
            camera: super::CameraRequest::default(),
            handed: Vec::new(),
            held: Vec::new(),
            remake: false,
            started: 0,
            number: 0,
            outbox: Vec::new(),
        }
    }

    /// The size of the Viewport, in pixels, once the editor said it.
    pub(crate) fn size(&self) -> Option<(u32, u32)> {
        self.size
    }

    /// How many pixels of the display make a point of the editor.
    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    /// Whether the game may start a frame: it knows the size, fewer than [`UNSHOWN`] of its
    /// frames are not yet shown, and a slot is free.
    pub(super) fn may_draw(&self) -> bool {
        let unshown = self.submitted.len() + self.handed.len();
        self.size.is_some() && unshown < UNSHOWN && self.free_slot().is_some()
    }

    /// Whether frames are being read back.
    pub(super) fn reading_back(&self) -> bool {
        !self.submitted.is_empty()
    }

    /// A slot of the set that is neither being read back nor with the editor; slot 0 before
    /// the first set.
    fn free_slot(&self) -> Option<u32> {
        let Some(frames) = &self.frames else {
            return Some(0);
        };
        (0..frames.slots).find(|slot| {
            let frame = (frames.set, *slot);
            !self.submitted.contains(slot)
                && !self.handed.contains(&frame)
                && !self.held.contains(&frame)
        })
    }

    /// Follows a new size of the Viewport. A size with no area is kept out: the renderer
    /// keeps the last one.
    pub(super) fn resize(&mut self, width: u32, height: u32, scale: f32) {
        if width > 0 && height > 0 {
            self.size = Some((width, height));
        }
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale;
        }
    }

    /// The entities whose places the editor watches, by their ids in the scene.
    pub(crate) fn watched(&self) -> &[Uuid] {
        &self.watched
    }

    /// The editor watches the places of these entities from the next frame on.
    pub(super) fn watch(&mut self, ids: Vec<Uuid>) {
        self.watched = ids;
    }

    /// The editor returned the frame of `slot` of the set `set`, after it showed it or unread.
    pub(super) fn taken(&mut self, set: u32, slot: u32) {
        self.handed.retain(|handed| *handed != (set, slot));
        self.held.retain(|held| *held != (set, slot));
        self.sender.taken(set, slot);
    }

    /// The editor shows the frame of `slot` of the set `set` in place, until it returns it.
    pub(super) fn shown(&mut self, set: u32, slot: u32) {
        let before = self.handed.len();
        self.handed.retain(|handed| *handed != (set, slot));
        if self.handed.len() < before {
            self.held.push((set, slot));
        }
    }

    /// The editor said which kinds of frames it can open.
    pub(super) fn offered(&mut self, kinds: &[StoreKind]) {
        self.sender.offered(kinds);
    }

    /// The editor cannot open the frames of the set `set`: when it is the last one made, the
    /// next frame makes another, in a file.
    pub(super) fn refused(&mut self, set: u32) {
        let vulkan = self.sender.refused_vulkan(set);
        if self.frames.as_ref().is_some_and(|frames| {
            frames.set == set
                || (vulkan && matches!(frames.store, super::FrameStore::Vulkan { .. }))
        }) {
            self.sender.refused();
            self.remake = true;
        }
    }

    /// The texture of the next frame, and its slot. A new set of frames is made first when
    /// the renderer draws at another size than the set has, and announced to the editor.
    pub(crate) fn target(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (width, height): (u32, u32),
    ) -> Result<(u32, wgpu::Texture), String> {
        let fits = self
            .frames
            .as_ref()
            .is_some_and(|frames| (frames.width, frames.height) == (width, height));
        if !fits || std::mem::take(&mut self.remake) {
            let number = self.frames.as_ref().map_or(1, |frames| frames.set + 1);
            let frames = self.sender.make(device, (width, height), number)?;
            self.outbox.push(ToEditor::Frames(frames.clone()));
            self.frames = Some(frames);
            // The frames of the set before that were read back are gone with it.
            self.submitted.clear();
            self.views.clear();
        }
        let slot = self.free_slot().ok_or("no slot is free")?;
        if let Err(error) = self.sender.prepare(device, queue, slot) {
            self.remake |= self.sender.failed(&error);
            return Err(error);
        }
        let texture = self.sender.target(slot).ok_or("no frames were made")?;
        Ok((slot, texture))
    }

    /// Starts handing the frame of `slot`, drawn and submitted, over to the editor, which is
    /// told `view` with it.
    pub(crate) fn submit(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        slot: u32,
        view: FrameView,
    ) -> Result<(), String> {
        if let Err(error) = self.sender.submit(device, queue, slot) {
            self.remake |= self.sender.failed(&error);
            return Err(error);
        }
        self.submitted.push(slot);
        self.views.retain(|(earlier, _)| *earlier != slot);
        self.views.push((slot, view));
        self.started += 1;
        Ok(())
    }

    /// Hands the frames that are in place over to the editor, waiting up to `wait` for the GPU
    /// to finish the oldest one first.
    pub(super) fn collect(
        &mut self,
        device: &wgpu::Device,
        wait: std::time::Duration,
    ) -> Result<(), String> {
        for slot in self.sender.finished(device, wait)? {
            self.in_place(slot);
        }
        Ok(())
    }

    /// Notes that the frame of `slot` is in place, and tells the editor.
    fn in_place(&mut self, slot: u32) {
        self.submitted.retain(|submitted| *submitted != slot);
        let Some(frames) = &self.frames else {
            return;
        };
        self.handed.push((frames.set, slot));
        let at = self.views.iter().position(|(earlier, _)| *earlier == slot);
        let view = at.map(|at| self.views.remove(at).1).unwrap_or_default();
        self.outbox.push(ToEditor::Frame {
            set: frames.set,
            slot,
            number: self.number,
            view,
        });
        self.number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_channel::FrameStore;

    /// Frames that are never drawn: for the rules of the pacing, without a GPU.
    struct NoFrames;

    impl FrameSender for NoFrames {
        fn make(&mut self, _: &wgpu::Device, _: (u32, u32), _: u32) -> Result<FrameSet, String> {
            Err("no GPU".to_owned())
        }
        fn target(&self, _: u32) -> Option<wgpu::Texture> {
            None
        }
        fn submit(&mut self, _: &wgpu::Device, _: &wgpu::Queue, _: u32) -> Result<(), String> {
            Ok(())
        }
        fn finished(
            &mut self,
            _: &wgpu::Device,
            _: std::time::Duration,
        ) -> Result<Vec<u32>, String> {
            Ok(Vec::new())
        }
    }

    /// A game with a set of three frames, told a size.
    fn playing() -> PlayInEditor {
        let mut play = PlayInEditor::new(Box::new(NoFrames));
        play.frames = Some(FrameSet {
            set: 3,
            width: 8,
            height: 4,
            slots: 3,
            store: FrameStore::File {
                path: "frames".into(),
                row_bytes: 256,
            },
        });
        play.resize(8, 4, 1.0);
        play
    }

    /// Starts a frame in the free slot, as the renderer does, and gives its slot.
    fn start(play: &mut PlayInEditor) -> u32 {
        assert!(play.may_draw());
        let slot = play.free_slot().expect("a free slot");
        play.submitted.push(slot);
        slot
    }

    /// Starts a frame and puts it in place, for the editor.
    fn draw(play: &mut PlayInEditor) -> u32 {
        let slot = start(play);
        play.in_place(slot);
        slot
    }

    #[test]
    fn req_core_019_nothing_is_drawn_before_the_editor_says_the_size() {
        let mut play = PlayInEditor::new(Box::new(NoFrames));
        assert!(!play.may_draw());
        play.resize(0, 0, 2.0);
        assert!(!play.may_draw(), "a size with no area is not one");
        play.resize(640, 360, 2.0);
        assert!(play.may_draw());
        assert_eq!((play.size(), play.scale()), (Some((640, 360)), 2.0));
    }

    #[test]
    fn req_core_019_three_frames_are_not_yet_shown_at_most() {
        let mut play = playing();
        let first = draw(&mut play);
        let second = draw(&mut play);
        let third = start(&mut play);
        assert!(![first, second].contains(&third));
        assert!(
            !play.may_draw(),
            "two wait for the editor, one is read back"
        );
        let frame = |slot, number| ToEditor::Frame {
            set: 3,
            slot,
            number,
            view: FrameView::default(),
        };
        assert_eq!(play.outbox, [frame(first, 0), frame(second, 1)]);
        play.in_place(third);
        assert!(!play.may_draw(), "three wait for the editor");
        // The editor showed the first: the game draws the next.
        play.taken(3, first);
        assert!(play.may_draw());
    }

    #[test]
    fn req_core_019_the_game_never_draws_into_a_frame_that_the_editor_has() {
        let mut play = playing();
        let first = draw(&mut play);
        let second = draw(&mut play);
        play.taken(3, first);
        let third = start(&mut play);
        // The editor has the second, the GPU reads the third back: two slots are free.
        let free = play.free_slot().expect("a free slot");
        assert!(![second, third].contains(&free));
        play.taken(2, second);
        assert!(
            play.handed.contains(&(3, second)),
            "a frame of the set before is another"
        );
    }

    #[test]
    fn req_core_020_a_frame_shown_in_place_is_shown_and_keeps_its_slot() {
        let mut play = playing();
        // As many slots as IOSurfaces have.
        play.frames.as_mut().expect("frames").slots = 5;
        let first = draw(&mut play);
        play.shown(3, first);
        let second = draw(&mut play);
        let third = draw(&mut play);
        // The editor shows the first in place: two wait, and a third may be drawn.
        assert!(play.may_draw(), "the frame that the editor shows is shown");
        let fourth = start(&mut play);
        assert!(!play.may_draw(), "three are not yet shown");
        assert!(![first, second, third].contains(&fourth));
        play.in_place(fourth);
        play.shown(3, second);
        assert!(
            play.may_draw(),
            "the editor holds two, two wait, one slot is free"
        );
        let fifth = start(&mut play);
        assert!(play.free_slot().is_none(), "every slot is taken");
        play.taken(3, first);
        assert_eq!(play.free_slot(), Some(first), "returned");
        assert!(![second, third, fourth].contains(&fifth));
        play.shown(2, third);
        assert!(
            play.handed.contains(&(3, third)),
            "a frame of the set before is another"
        );
    }

    #[test]
    fn req_core_020_a_set_that_the_editor_refused_is_made_again() {
        let mut play = playing();
        play.refused(2);
        assert!(!play.remake, "a set before is not this one");
        play.refused(3);
        assert!(play.remake);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod vulkan_pacing;
