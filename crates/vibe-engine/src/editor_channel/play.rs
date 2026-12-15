//! The loop of a game that the editor plays in its Viewport: it runs the frames of the app
//! without a window, as the editor's messages allow (REQ-CORE-019, REQ-INPUT-019).

use std::time::Duration;

use vibe_core::ecs::World;
use vibe_core::{App, CursorGrab, InputGate, WindowReport};

use super::frames::FrameSender;
use super::{FileFrameSender, FrameSet, Link, Received, ToEditor, ToGame, EDITOR_CHANNEL};

/// How long the loop waits for a message while it may not draw, before it looks again.
const WAIT: Duration = Duration::from_millis(100);

/// How long the loop waits for a message after a frame that drew nothing, such as the first,
/// which makes the renderer; so that a renderer that cannot draw does not keep a core busy.
const WAIT_AFTER_NOTHING: Duration = Duration::from_millis(10);

/// A game that the editor plays in its Viewport, in place of a window: the size and the scale
/// that the editor said, the frames that the renderer draws into, and whether the editor has
/// taken the last one.
///
/// The loop of [`run`] inserts it; the renderer draws into its frames when it is there.
pub(crate) struct PlayInEditor {
    sender: Box<dyn FrameSender>,
    /// The size of the Viewport, in pixels, until the editor said none.
    size: Option<(u32, u32)>,
    /// The pixels to a point of the editor.
    scale: f32,
    /// The set of frames that the renderer draws into.
    frames: Option<FrameSet>,
    /// The slot of the next frame.
    next_slot: u32,
    /// The frame that was handed over and that the editor has not taken: its set and slot.
    waiting: Option<(u32, u32)>,
    /// How many frames were handed over.
    handed: u64,
    /// The messages for the editor that the loop has not sent yet.
    outbox: Vec<ToEditor>,
}
vibe_core::resource!(PlayInEditor);

impl PlayInEditor {
    pub(crate) fn new(sender: Box<dyn FrameSender>) -> Self {
        Self {
            sender,
            size: None,
            scale: 1.0,
            frames: None,
            next_slot: 0,
            waiting: None,
            handed: 0,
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

    /// Whether the game may draw a frame: it knows the size, and the editor has taken the
    /// last frame.
    fn may_draw(&self) -> bool {
        self.size.is_some() && self.waiting.is_none()
    }

    /// Follows a new size of the Viewport. A size with no area is kept out: the renderer
    /// keeps the last one.
    fn resize(&mut self, width: u32, height: u32, scale: f32) {
        if width > 0 && height > 0 {
            self.size = Some((width, height));
        }
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale;
        }
    }

    /// The editor took the frame of `slot` of the set `set`.
    fn taken(&mut self, set: u32, slot: u32) {
        if self.waiting == Some((set, slot)) {
            self.waiting = None;
        }
    }

    /// The texture of the next frame, and its slot. A new set of frames is made first when
    /// the renderer draws at another size than the set has, and announced to the editor.
    pub(crate) fn target(
        &mut self,
        device: &wgpu::Device,
        (width, height): (u32, u32),
    ) -> Result<(u32, wgpu::Texture), String> {
        let fits = self
            .frames
            .as_ref()
            .is_some_and(|frames| (frames.width, frames.height) == (width, height));
        if !fits {
            let number = self.frames.as_ref().map_or(1, |frames| frames.set + 1);
            let frames = self.sender.make(device, (width, height), number)?;
            self.outbox.push(ToEditor::Frames(frames.clone()));
            self.frames = Some(frames);
            self.next_slot = 0;
        }
        let slot = self.next_slot;
        let texture = self.sender.target(slot).ok_or("no frames were made")?;
        Ok((slot, texture))
    }

    /// Hands the frame of `slot`, drawn and submitted, over to the editor.
    pub(crate) fn hand_over(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        self.sender.hand_over(device, queue, slot)?;
        self.handed_over(slot);
        Ok(())
    }

    /// Notes that the frame of `slot` was handed over, and tells the editor.
    fn handed_over(&mut self, slot: u32) {
        let Some(frames) = &self.frames else {
            return;
        };
        self.waiting = Some((frames.set, slot));
        self.outbox.push(ToEditor::Frame {
            set: frames.set,
            slot,
            number: self.handed,
        });
        self.handed += 1;
        self.next_slot = (slot + 1) % frames.slots.max(1);
    }
}

/// Runs `app`: for the editor, when [`EDITOR_CHANNEL`] names its channel, or in a window of
/// its own.
pub(crate) fn run_app(app: App) {
    let channel = std::env::var(EDITOR_CHANNEL).ok();
    match channel.filter(|value| !value.trim().is_empty()) {
        Some(channel) => run(app, &channel),
        None => app.run(),
    }
}

/// Runs `app` for the editor at the other end of `variable`, the value of
/// [`EDITOR_CHANNEL`], without a window, until the editor closes the channel. A game that
/// cannot reach the editor ends the process with the exit code 1.
fn run(app: App, variable: &str) {
    let link = match Link::connect(variable) {
        Ok(link) => link,
        Err(error) => {
            eprintln!("The game cannot reach the editor ({EDITOR_CHANNEL}): {error}");
            std::process::exit(1);
        }
    };
    log::info!("Playing in the editor's Viewport");
    run_with(app, link, Box::new(FileFrameSender::default()));
}

/// Runs `app` over `link`, with frames of `sender`, until the channel closes.
pub(super) fn run_with(
    mut app: App,
    mut link: Link<ToEditor, ToGame>,
    sender: Box<dyn FrameSender>,
) {
    app.insert_resource(PlayInEditor::new(sender));
    let mut player = Player::default();
    while player.step(&mut app, &mut link) {}
    log::info!("The editor closed the channel");
}

/// What the loop keeps from one frame to the next.
#[derive(Default)]
pub(super) struct Player {
    /// Lets the input through as the window loop does, with the focus that the editor says.
    gate: InputGate,
    /// Whether the editor was told that the game holds the pointer.
    held: bool,
    /// Whether the last frame drew nothing.
    idle: bool,
}

impl Player {
    /// Takes the messages that came, and runs a frame when the game may draw one. Returns
    /// `false` once the channel is closed.
    fn step(&mut self, app: &mut App, link: &mut Link<ToEditor, ToGame>) -> bool {
        let wait = match play(app.world()).may_draw() {
            true if self.idle => WAIT_AFTER_NOTHING,
            true => Duration::ZERO,
            false => WAIT,
        };
        let mut received = link.receive(wait);
        loop {
            match received {
                Received::Message(message) => self.apply(app.world_mut(), message),
                Received::Nothing => break,
                Received::Closed => return false,
            }
            received = link.try_receive();
        }
        if !play(app.world()).may_draw() {
            return true;
        }
        let handed = play(app.world()).handed;
        app.update();
        self.idle = play(app.world()).handed == handed;
        self.send_news(app.world_mut(), link)
    }

    /// Follows one message of the editor.
    pub(super) fn apply(&mut self, world: &mut World, message: ToGame) {
        match message {
            ToGame::Size {
                width,
                height,
                scale,
            } => {
                play_mut(world).resize(width, height, scale);
                self.gate
                    .admit(world, WindowReport::Resized { width, height });
            }
            ToGame::Input(report) => {
                self.gate.admit(world, report);
            }
            ToGame::Taken { set, slot } => play_mut(world).taken(set, slot),
        }
    }

    /// Sends what the frame has for the editor: new frames, and whether the game holds the
    /// pointer. Returns `false` when the channel is closed.
    fn send_news(&mut self, world: &mut World, link: &mut Link<ToEditor, ToGame>) -> bool {
        let mut news = std::mem::take(&mut play_mut(world).outbox);
        let held = world.resource::<CursorGrab>().is_grabbed();
        if held != self.held {
            self.held = held;
            news.push(ToEditor::Cursor { held });
        }
        news.iter().all(|message| link.send(message).is_ok())
    }
}

fn play(world: &World) -> &PlayInEditor {
    world.resource::<PlayInEditor>()
}

fn play_mut(world: &mut World) -> vibe_core::ecs::Mut<'_, PlayInEditor> {
    world.resource_mut::<PlayInEditor>()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Frames that are never drawn: for the rules of the loop, without a GPU.
    pub(crate) struct NoFrames;

    impl FrameSender for NoFrames {
        fn make(&mut self, _: &wgpu::Device, _: (u32, u32), _: u32) -> Result<FrameSet, String> {
            Err("no GPU".to_owned())
        }
        fn target(&self, _: u32) -> Option<wgpu::Texture> {
            None
        }
        fn hand_over(&mut self, _: &wgpu::Device, _: &wgpu::Queue, _: u32) -> Result<(), String> {
            Ok(())
        }
    }

    fn with_frames(slots: u32) -> PlayInEditor {
        let mut play = PlayInEditor::new(Box::new(NoFrames));
        play.frames = Some(FrameSet {
            set: 3,
            width: 8,
            height: 4,
            slots,
            store: super::super::FrameStore::File {
                path: "frames".into(),
                row_bytes: 256,
            },
        });
        play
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
    fn req_core_019_the_next_frame_waits_until_the_editor_took_the_last() {
        let mut play = with_frames(2);
        play.resize(8, 4, 1.0);
        play.handed_over(0);
        assert!(!play.may_draw());
        assert_eq!(
            play.outbox,
            [ToEditor::Frame {
                set: 3,
                slot: 0,
                number: 0
            }]
        );
        play.taken(3, 1);
        play.taken(2, 0);
        assert!(
            !play.may_draw(),
            "another slot or set is not the last frame"
        );
        play.taken(3, 0);
        assert!(play.may_draw());
        assert_eq!(play.next_slot, 1, "the next frame goes into the next slot");
        play.handed_over(1);
        assert_eq!(play.next_slot, 0, "and round");
    }
}
