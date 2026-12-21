//! The game that Play shows in the Viewport (ADR-0076, ADR-0103): the editor's end of the
//! channel, the frames that the game hands over, and which of the two has the input
//! (REQ-EDITOR-250 to REQ-EDITOR-253).

use std::collections::VecDeque;
use std::process::Command;

use vibe_core::WindowReport;
use vibe_engine::editor_channel::{
    FrameGpu, FrameReceiver, FrameSet, FrameStore, FrameView, GameListener, Link, Received,
    ToEditor, ToGame,
};
use vibe_engine::renderer::RenderChoices;
use vibe_engine::EDITOR_CHANNEL;
use vibe_scene::{SceneDocument, SceneEdit};

use super::content_watch::ContentWatch;
use super::game_sight::GameSight;
use super::{EditorSession, NoticeLevel};

/// The editor's end of a game in the Viewport.
pub(super) struct ViewportGame {
    listener: GameListener,
    /// The channel, once the game connected and said hello with the key.
    link: Option<Link<ToGame, ToEditor>>,
    /// Whether the link said hello with the key.
    greeted: bool,
    /// The frames of the set that the game made last.
    receiver: Option<Box<dyn FrameReceiver>>,
    /// The frames that the game handed over and the Viewport has not shown, oldest first: their
    /// set and slot, and what the game said of each.
    waiting: VecDeque<(u32, u32, FrameView)>,
    /// How many frames were shown.
    shown: u64,
    /// The game has the pointer and the keys; otherwise the editor has them.
    has_input: bool,
    /// The game asked to hold the pointer.
    holds_pointer: bool,
    /// The size of the Viewport in pixels and its pixels to a point, as the game was told.
    view: Option<([u32; 2], f32)>,
    /// The size that the game is to be told.
    wanted_view: Option<([u32; 2], f32)>,
    /// The GPU that shows the frames, for frames that the game shares with it (ADR-0137).
    gpu: Option<FrameGpu>,
    /// The edits of the scene made before the game said hello, sent after it (ADR-0120).
    edits: Vec<SceneEdit>,
    /// The scene of a restart asked for before the game said hello, sent after it, before
    /// the edits made since (REQ-EDITOR-268).
    restart: Option<Box<SceneDocument>>,
    /// The files of the project's content, whose changes the game is told (REQ-EDITOR-269).
    content: Option<ContentWatch>,
    /// The render settings of the project changed last before the game said hello, sent
    /// after it (REQ-EDITOR-267).
    choices: Option<RenderChoices>,
    /// What the editor knows of the game's picture for its tools (ADR-0130).
    pub(super) sight: GameSight,
}

impl ViewportGame {
    /// Listens for the game, and sets the variable of the channel on `command`. Frames shared
    /// with the game are offered for `gpu`.
    fn start(command: &mut Command, gpu: Option<FrameGpu>) -> std::io::Result<Self> {
        let listener = GameListener::open()?;
        command.env(EDITOR_CHANNEL, listener.variable()?);
        Ok(Self {
            listener,
            link: None,
            greeted: false,
            receiver: None,
            waiting: VecDeque::new(),
            shown: 0,
            has_input: true,
            holds_pointer: false,
            view: None,
            wanted_view: None,
            gpu,
            edits: Vec::new(),
            restart: None,
            content: None,
            choices: None,
            sight: GameSight::default(),
        })
    }

    /// Sends `message`, if the game is connected. A channel that closed is seen when the
    /// game's process ends.
    pub(super) fn send(&mut self, message: &ToGame) {
        if let Some(link) = self.link.as_mut().filter(|_| self.greeted) {
            if let Err(error) = link.send(message) {
                log::debug!("The game did not get {message:?}: {error}");
            }
        }
    }

    /// Takes the game's connection, if it came, and its messages. Returns what the user is to
    /// be told: a game that cannot be shown.
    fn update(&mut self) -> Vec<(NoticeLevel, String)> {
        let mut notices = Vec::new();
        if self.link.is_none() {
            match self.listener.accept() {
                Ok(link) => self.link = link,
                Err(error) => notices.push((NoticeLevel::Error, error.to_string())),
            }
        }
        while let Some(message) = self.next_message() {
            if let Err(problem) = self.follow(message) {
                notices.push((NoticeLevel::Error, problem));
            }
        }
        self.return_frames();
        self.tell_view();
        self.tell_changed_files();
        notices
    }

    /// Returns to the game the frames that the editor no longer reads.
    fn return_frames(&mut self) {
        let Some(receiver) = self.receiver.as_mut() else {
            return;
        };
        let set = receiver.set().set;
        for slot in receiver.returned() {
            self.send(&ToGame::Taken { set, slot });
        }
    }

    /// The next message of the game, if one came.
    fn next_message(&mut self) -> Option<ToEditor> {
        match self.link.as_ref()?.try_receive() {
            Received::Message(message) => Some(message),
            Received::Nothing | Received::Closed => None,
        }
    }

    /// Follows one message of the game.
    fn follow(&mut self, message: ToEditor) -> Result<(), String> {
        if !self.greeted {
            if let Err(problem) = self.listener.check_hello(&message) {
                // Not the game: the editor waits for its game.
                self.link = None;
                return Err(problem);
            }
            self.greeted = true;
            self.send_camera();
            let stores = self.listener.stores(self.gpu);
            self.send(&ToGame::Stores(stores));
            let focus = WindowReport::Focused(self.has_input);
            self.send(&ToGame::Input(focus));
            if let Some(scene) = self.restart.take() {
                self.send(&ToGame::Restart(scene));
            }
            for edit in std::mem::take(&mut self.edits) {
                self.send(&ToGame::Edit(edit));
            }
            if let Some(choices) = self.choices.take() {
                self.send(&ToGame::RenderChoices(choices));
            }
            // Told again with the next selection.
            self.sight.forget_watched();
            return Ok(());
        }
        match message {
            ToEditor::Frames(frames) => self.open_frames(&frames)?,
            ToEditor::Frame {
                set, slot, view, ..
            } => {
                // Shown in turn, one on each frame of the editor (ADR-0103, "The pacing").
                self.waiting.push_back((set, slot, view));
            }
            ToEditor::Places(places) => self.sight.places_came(places),
            ToEditor::Cursor { held } => self.holds_pointer = held,
            ToEditor::Hello { .. } => {}
        }
        Ok(())
    }

    /// Opens a new set of frames of the game in place of the set before, whose frames the game
    /// gets back. Frames that are not in a file and cannot be opened are refused: the game
    /// makes its next ones in a file.
    fn open_frames(&mut self, frames: &FrameSet) -> Result<(), String> {
        for (set, slot, _) in std::mem::take(&mut self.waiting) {
            self.send(&ToGame::Taken { set, slot });
        }
        if let Some(mut before) = self.receiver.take() {
            let set = before.set().set;
            for slot in before.close() {
                self.send(&ToGame::Taken { set, slot });
            }
        }
        match self.listener.open_receiver(frames) {
            Ok(receiver) => {
                log::info!("The game's frames come {}", store_name(&frames.store));
                self.receiver = Some(receiver);
                Ok(())
            }
            Err(error) if !matches!(frames.store, FrameStore::File { .. }) => {
                log::warn!("The game's frames will come through a file: {error}");
                self.send(&ToGame::Refused { set: frames.set });
                Ok(())
            }
            Err(error) => Err(format!("Cannot show the game: {error}")),
        }
    }

    /// Sends an edit of the scene to the game, or keeps it until the game has said hello.
    pub(super) fn send_edit(&mut self, edit: SceneEdit) {
        if self.greeted {
            self.send(&ToGame::Edit(edit));
        } else {
            self.edits.push(edit);
        }
    }

    /// Asks the game to restart its scene with `scene`, or keeps it until the game has said
    /// hello, in place of the edits before it.
    pub(super) fn send_restart(&mut self, scene: SceneDocument) {
        if self.greeted {
            self.send(&ToGame::Restart(Box::new(scene)));
        } else {
            self.edits.clear();
            self.restart = Some(Box::new(scene));
        }
    }

    /// Sends the render settings of the project to the game, or keeps the last until the
    /// game has said hello.
    pub(super) fn send_render_choices(&mut self, choices: RenderChoices) {
        if self.greeted {
            self.send(&ToGame::RenderChoices(choices));
        } else {
            self.choices = Some(choices);
        }
    }

    /// Tells the game which files of the project's content changed, so that it reads them
    /// again (REQ-EDITOR-269). Before its hello the game reads them when it starts.
    fn tell_changed_files(&mut self) {
        let Some(content) = &self.content else {
            return;
        };
        for path in content.take() {
            log::info!("'{path}' changed: the game reads it again");
            self.send(&ToGame::AssetChanged { path });
        }
    }

    /// Tells the game the size of the Viewport, when it changed.
    fn tell_view(&mut self) {
        let Some(wanted) = self.wanted_view else {
            return;
        };
        if !self.greeted || self.view == Some(wanted) {
            return;
        }
        let ([width, height], scale) = wanted;
        self.send(&ToGame::Size {
            width,
            height,
            scale,
        });
        self.view = Some(wanted);
    }

    /// Gives the input to the game, or back to the editor, and tells the game.
    fn set_input(&mut self, to_game: bool) {
        if self.has_input == to_game {
            return;
        }
        if to_game {
            self.return_camera();
        }
        self.has_input = to_game;
        self.send(&ToGame::Input(WindowReport::Focused(to_game)));
        if !to_game {
            self.send(&ToGame::Input(WindowReport::PointerLeft));
        }
    }

    /// Shows the oldest frame of the game that waits with `show`, returns it to the game, and
    /// gives what `show` gave.
    fn show<T>(
        &mut self,
        show: impl FnOnce(&mut dyn FrameReceiver, u32) -> Result<T, String>,
    ) -> Option<Result<T, String>> {
        let (set, slot, view) = self.waiting.pop_front()?;
        let Some(receiver) = self.receiver.as_mut() else {
            // Taken also when the frames could not be opened, which was told once, so that
            // the game goes on.
            self.send(&ToGame::Taken { set, slot });
            return None;
        };
        let shown = show(receiver.as_mut(), slot);
        let returned = receiver.returned();
        let in_file = matches!(receiver.set().store, FrameStore::File { .. });
        match &shown {
            Ok(_) if !returned.contains(&slot) => self.send(&ToGame::Shown { set, slot }),
            Ok(_) => {}
            Err(_) => {
                self.send(&ToGame::Taken { set, slot });
                if !in_file {
                    // The frames that cannot be shown are refused, as when they cannot be opened.
                    self.send(&ToGame::Refused { set });
                    self.receiver = None;
                }
            }
        }
        for slot in returned {
            self.send(&ToGame::Taken { set, slot });
        }
        if shown.is_ok() {
            self.shown += 1;
            let frames = self.receiver.as_ref().map(|receiver| receiver.set());
            let size = frames.map_or([0, 0], |frames| [frames.width, frames.height]);
            self.sight.frame_shown(view, size);
        }
        Some(shown)
    }
}

impl EditorSession {
    /// Whether Play shows the game in the Viewport: in play mode, with a program of the game
    /// that was started for the Viewport and not in a window of its own (REQ-EDITOR-250).
    #[must_use]
    pub fn game_in_viewport(&self) -> bool {
        self.viewport_game.is_some()
    }

    /// Whether the game in the Viewport has the pointer and the keys. The editor has them
    /// otherwise, and without a game in the Viewport (REQ-EDITOR-251).
    #[must_use]
    pub fn game_has_input(&self) -> bool {
        self.viewport_game
            .as_ref()
            .is_some_and(|game| game.has_input)
    }

    /// Whether the game in the Viewport holds the pointer: it has the input and asked for
    /// the pointer to be hidden and kept in the Viewport.
    #[must_use]
    pub fn game_holds_pointer(&self) -> bool {
        let game = self.viewport_game.as_ref();
        game.is_some_and(|game| game.has_input && game.holds_pointer)
    }

    /// Whether the Viewport has shown a frame of the game.
    #[must_use]
    pub fn game_frame_shown(&self) -> bool {
        self.viewport_game
            .as_ref()
            .is_some_and(|game| game.shown > 0)
    }

    /// Whether the frames of the game in the Viewport are textures that the game shares with
    /// the editor's GPU, shown in place without a copy (ADR-0137), and not copies through a
    /// file.
    #[must_use]
    pub fn game_frames_shared(&self) -> bool {
        let receiver = self
            .viewport_game
            .as_ref()
            .and_then(|game| game.receiver.as_ref());
        receiver.is_some_and(|receiver| !matches!(receiver.set().store, FrameStore::File { .. }))
    }

    /// Gives the pointer and the keys to the game in the Viewport, or back to the editor
    /// (REQ-EDITOR-251, REQ-EDITOR-252). Without a game in the Viewport it does nothing.
    pub fn set_game_input(&mut self, to_game: bool) {
        if let Some(game) = self.viewport_game.as_mut() {
            game.set_input(to_game);
        }
    }

    /// Sends a report of input to the game in the Viewport, while it has the input; the
    /// pointer's place is in pixels from the top left corner of the Viewport.
    pub fn send_game_input(&mut self, report: WindowReport) {
        if let Some(game) = self.viewport_game.as_mut().filter(|game| game.has_input) {
            if game.sight.free.admits(&game.sight.shown, report) {
                game.send(&ToGame::Input(report));
            }
        }
    }

    /// Tells the game in the Viewport the size of the Viewport in pixels and its pixels to a
    /// point, when they changed. A size with no area is kept out.
    pub fn set_game_view(&mut self, size: [u32; 2], scale: f32) {
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        if !size.contains(&0) {
            game.wanted_view = Some((size, scale));
            game.tell_view();
        }
    }

    /// Shows the oldest frame of the game that waits, in the Viewport, with `show`, which makes the frame
    /// of a slot a picture of the window, such as with [`FrameReceiver::show`] on its GPU, and
    /// gives what `show` gave; `None` when no new frame came since the last call. The window
    /// calls it once for each of its frames, which pace the game. The frame is returned to the
    /// game, and the first frame ends the start of Play (REQ-EDITOR-250).
    pub fn show_game_frame<T>(
        &mut self,
        show: impl FnOnce(&mut dyn FrameReceiver, u32) -> Result<T, String>,
    ) -> Option<T> {
        let shown = self.viewport_game.as_mut()?.show(show)?;
        match shown {
            Ok(picture) => {
                self.game_shown();
                Some(picture)
            }
            Err(error) => {
                log::warn!("A frame of the game cannot be shown: {error}");
                None
            }
        }
    }

    /// Sets the GPU that shows the frames of a game in the Viewport. On macOS with Metal the
    /// game then draws into textures that it shares with this GPU (ADR-0137); without it, or
    /// elsewhere, its frames come through a file.
    pub fn set_game_gpu(&mut self, gpu: FrameGpu) {
        self.game_gpu = Some(gpu);
        // A game that has not said hello yet is offered them too.
        if let Some(game) = self.viewport_game.as_mut() {
            game.gpu = Some(gpu);
        }
    }

    /// Starts listening for a game that Play shows in the Viewport, and gives `command` the
    /// channel. Returns `false`, with a notice, when no channel can be had.
    pub(super) fn listen_for_viewport_game(&mut self, command: &mut Command) -> bool {
        match ViewportGame::start(command, self.game_gpu) {
            Ok(mut game) => {
                game.content = self.watch_content();
                self.viewport_game = Some(game);
                true
            }
            Err(error) => {
                let message = format!("Cannot open the channel to the game: {error}");
                self.notify(NoticeLevel::Error, message.clone());
                self.fail_task(message);
                false
            }
        }
    }

    /// A watch of the folders of the project's content, while the game plays in the Viewport.
    /// Without it changed files reach the game at the next Play.
    fn watch_content(&self) -> Option<ContentWatch> {
        let project = self.project.as_ref()?;
        let root = std::path::absolute(&project.root).unwrap_or_else(|_| project.root.clone());
        let folders = project
            .paths
            .content_dirs
            .iter()
            .map(|folder| root.join(folder));
        match ContentWatch::start(root.clone(), folders.collect()) {
            Ok(watch) => Some(watch),
            Err(error) => {
                log::warn!("The files of the content are not watched: {error}");
                None
            }
        }
    }

    /// Takes the connection and the messages of the game in the Viewport.
    pub(super) fn update_viewport_game(&mut self) {
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        for (level, message) in game.update() {
            self.notify(level, message);
        }
        self.follow_game_sight();
    }

    /// Closes the channel to the game in the Viewport, which ends a game that still runs, and
    /// removes the file of its frames, which a game that crashed leaves behind.
    pub(super) fn end_viewport_game(&mut self) {
        let Some(game) = self.viewport_game.take() else {
            return;
        };
        let frames = game
            .receiver
            .as_ref()
            .map(|receiver| receiver.set().store.clone());
        drop(game);
        if let Some(FrameStore::File { path, .. }) = frames {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// How the frames of a store come, for the log.
fn store_name(store: &FrameStore) -> &'static str {
    match store {
        FrameStore::File { .. } => "through a file",
        FrameStore::Surface { .. } => "as IOSurfaces shared with the editor",
    }
}
