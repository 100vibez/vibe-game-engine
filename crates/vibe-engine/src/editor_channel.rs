//! The channel between the editor and a game that it plays in its Viewport (ADR-0076, step 2;
//! ADR-0103).
//!
//! The editor starts the game with the environment variable [`EDITOR_CHANNEL`]. A game made
//! with [`Game`](crate::Game) then opens no window: it connects to the editor, draws its
//! frames at the size of the Viewport into frames that it hands to the editor, and reads its
//! input from the channel (REQ-CORE-019, REQ-INPUT-019).
//!
//! The channel is a TCP connection on the loopback address. Each message is one line of JSON,
//! [`ToGame`] from the editor and [`ToEditor`] from the game. The pictures do not go through
//! the channel: they go through the frames of [`FrameSet`], which the channel only names.
//!
//! A conversation, from the start:
//!
//! 1. The game connects to the address of [`EDITOR_CHANNEL`] and says [`ToEditor::Hello`],
//!    with the key of the variable.
//! 2. The editor says which kinds of frames it can open, [`ToGame::Stores`], and the size of
//!    its Viewport, [`ToGame::Size`]. The game draws nothing before it knows the size.
//! 3. The game makes its frames of a kind that the editor can open, says [`ToEditor::Frames`],
//!    draws, and says [`ToEditor::Frame`] for each frame that is ready. When the editor cannot
//!    open them it says [`ToGame::Refused`], and the game makes its next frames in a file.
//! 4. The editor shows one frame on each of its frames, the oldest that waits, and returns it
//!    with [`ToGame::Taken`] once it no longer reads it; a frame that it reads in place, as an
//!    IOSurface, it marks [`ToGame::Shown`] until then. The game draws into a slot that the
//!    editor does not have, while at most three of its frames are not yet shown: the editor's
//!    frames pace the game, as a display paces a game in its own window.
//! 5. The editor sends the input of the Viewport as [`ToGame::Input`] while the game has the
//!    input, among it the focus; the game says [`ToEditor::Cursor`] when it holds the pointer
//!    or gives it back.
//! 6. The editor sends each change of the scene as [`ToGame::Edit`]: the entities removed and
//!    added, the values that changed, and the settings of the scene that changed, which the
//!    game puts on its world before its next frame (ADR-0115, ADR-0120); and each change of
//!    the project's render settings as [`ToGame::RenderChoices`].
//! 7. The editor sends [`ToGame::Restart`] with the scene as it is, and the game spawns it
//!    in place of the spawn of the scene of Play (ADR-0120, step 4 of ADR-0115).
//! 8. The editor sends [`ToGame::AssetChanged`] with the name of each file of the project's
//!    content that changed; the game reads the file again into the same handles, and the
//!    renderer drops its copies of them (REQ-CORE-026, step 5 of ADR-0115). When a `.vmeta`
//!    file is new, changed or gone it sends [`ToGame::IdentitiesChanged`] first, and the game
//!    finds the assets of identities where they are now (ADR-0189).
//! 9. The editor says which entities of the scene it watches, [`ToGame::Watch`]: the
//!    selection. With each frame the game says the view of the camera that drew it and where
//!    those entities are drawn, [`FrameView`], and on [`ToGame::AskPlaces`] where every entity
//!    of the scene with a mesh or a sprite is, [`ToEditor::Places`]; so the editor draws its
//!    gizmo over the game, and finds what a click hits (ADR-0130).
//! 10. The game ends when the editor closes the channel, or the editor ends the game. When a
//!     system of the game asks to end ([`EndRequest`](vibe_core::EndRequest)), the game
//!     ends after that frame; the editor sees its program end and leaves Play (REQ-CORE-024).

mod chosen;
mod edits;
mod file_frames;
mod frames;
mod in_editor;
mod link;
mod play;
mod rereads;
mod sight;
#[cfg(target_os = "macos")]
mod surface_frames;
#[cfg(target_os = "linux")]
mod vulkan_frames;

pub use file_frames::FileFrameReceiver;
pub(crate) use file_frames::FileFrameSender;
pub use frames::{
    FrameGpu, FrameReceiver, FrameSet, FrameStore, StoreKind, VulkanGpuId, FRAME_FORMAT,
};
pub(crate) use in_editor::PlayInEditor;
pub use link::{GameListener, Link, Received};
pub(crate) use play::run_app;
pub(crate) use sight::frame_view;

use glam::Mat4;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vibe_core::WindowReport;
use vibe_renderer::{CameraView, RenderChoices};
use vibe_scene::{SceneDocument, SceneEdit};

/// The environment variable with which the editor starts a game in its Viewport: the address
/// of the editor's end of the channel and a key, with a space between, such as
/// `127.0.0.1:50123 5f0c…`.
///
/// Every game made with [`Game`](crate::Game) honours it, as it does
/// [`START_SCENE`](crate::START_SCENE): [`Game::run`](crate::Game::run) then opens no window.
/// A game that cannot reach the editor ends with the exit code 1.
pub const EDITOR_CHANNEL: &str = "VIBE_EDITOR_CHANNEL";

/// The version of the messages of the channel. The game says it in [`ToEditor::Hello`]; the
/// editor ends a game that speaks another version, built with another version of the engine.
///
/// Version 2 added [`ToGame::Stores`], [`ToGame::Shown`], [`ToGame::Refused`] and
/// [`FrameStore::Surface`] (ADR-0137); version 3 added [`ToGame::Edit`] (ADR-0120); version
/// 4 added the entities that an edit removes and adds (ADR-0120, step 2 of ADR-0115), which
/// a game of version 3 would leave out without a word; version 5 added the settings of the
/// scene of an edit and [`ToGame::RenderChoices`] (step 3), which a game of version 4 would
/// leave out, or not read; version 6 added [`ToGame::Restart`] (step 4), which a game of
/// version 5 cannot read; version 7 added [`ToGame::AssetChanged`] (step 5); version 8 added
/// [`ToGame::Watch`], [`ToGame::AskPlaces`], [`ToEditor::Places`] and the [`FrameView`] of each
/// [`ToEditor::Frame`] (ADR-0130), which a game of version 7 would not send. Version 9
/// adds [`ToGame::Camera`] and tags each frame with the camera request (ADR-0151). Version 10
/// adds shared Vulkan memory (ADR-0169). Version 11 adds [`ToGame::IdentitiesChanged`]
/// (ADR-0189), which a game of version 10 cannot read.
pub const CHANNEL_VERSION: u32 = 11;

/// The camera for drawing in the Viewport, independent of the game's world (ADR-0151).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CameraRequest {
    /// Number of this change during Play. Zero is the initial game camera.
    pub serial: u64,
    /// World pose and lens, or the game's own view when absent.
    pub editor: Option<(Mat4, vibe_renderer::Projection)>,
}

/// A message from the editor to the game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToGame {
    /// Use this camera for frames started after this message.
    Camera(CameraRequest),
    /// The size of the Viewport, in pixels of the display, and how many pixels of the display
    /// make a point of the editor's interface. The game draws at this size.
    Size {
        /// The width, in pixels.
        width: u32,
        /// The height, in pixels.
        height: u32,
        /// The pixels to a point: 2 on most Mac displays.
        scale: f32,
    },
    /// Input of the Viewport, as the game's window would report it. The pointer's place is
    /// in pixels from the top left corner of the Viewport.
    Input(WindowReport),
    /// The editor returns the frame in `slot` of the set `set`: it showed it, or it will not,
    /// because the game made a new set, and does not read it any more.
    Taken {
        /// The number of the set of frames.
        set: u32,
        /// The frame of the set.
        slot: u32,
    },
    /// The kinds of frames that the editor can open, said once, before the first size. The
    /// game makes frames of the first kind that it can make; without this message, in a file.
    Stores(Vec<StoreKind>),
    /// The editor shows the frame in `slot` of the set `set` in place and reads it until it
    /// returns it with [`ToGame::Taken`]. The frame counts as shown for the pacing, and its
    /// slot stays the editor's.
    Shown {
        /// The number of the set of frames.
        set: u32,
        /// The frame of the set.
        slot: u32,
    },
    /// The editor cannot open the frames of the set `set`, which are not in a file; the game
    /// makes its next frames in a file.
    Refused {
        /// The number of the set of frames.
        set: u32,
    },
    /// The scene changed in the editor: before its next frame the game removes the entities
    /// that the edit removes, spawns those that it adds into the spawn of the scene of Play
    /// (REQ-CORE-022), and puts exactly the values that changed on the entities that have
    /// their ids, keeping every other value (REQ-CORE-021). What it cannot use is a warning
    /// on its output.
    Edit(SceneEdit),
    /// The render settings of the project changed in the editor: before its next frame the
    /// game puts them into the slots of its [`RenderConfigResource`](crate::render::RenderConfigResource),
    /// as it puts those of the project's file there when it starts, and keeps its own
    /// features, output and debug settings (REQ-CORE-023). Settings that the renderer
    /// refuses are a warning on its output, and the game draws as before.
    RenderChoices(RenderChoices),
    /// The user restarted the scene: before its next frame the game removes the spawn of the
    /// scene of Play and spawns this scene, the scene of the editor as it is, in its place
    /// (REQ-CORE-025). The game's resources, the other scenes that it loaded and the
    /// entities that it made in code stay. A scene that cannot be spawned is a warning on
    /// its output, and the world stays as it was.
    Restart(Box<SceneDocument>),
    /// A file of the project's content changed: the game reads it again on another thread,
    /// and puts what it read in place of its assets of that file, in the same handles; the
    /// renderer drops its copies of them (REQ-CORE-026). A file that cannot be read keeps
    /// the assets as they were, with a warning on the game's output. A file that the game
    /// has no asset of is passed over.
    AssetChanged {
        /// The name of the file, as the game names its assets: its path in the project's
        /// folder, with `/` between the folders.
        path: String,
    },
    /// A `.vmeta` file of the project's content is new, changed, moved or gone: the game reads
    /// the identities of the assets again on another thread. Then a name with an identity finds
    /// its asset where it is now, and an asset that failed because nothing had its identity is
    /// read (REQ-CORE-026). A table that cannot be read leaves the one before, with a warning.
    IdentitiesChanged,
    /// The entities of the scene, by their ids, whose places the game says with each frame
    /// in [`FrameView::places`], from its next frame on: the editor's selection. An empty
    /// list ends it (REQ-CORE-027).
    Watch(Vec<Uuid>),
    /// The editor asks where every entity of the scene with a mesh or a sprite is drawn: the
    /// game answers with [`ToEditor::Places`], from the frame that it drew last (REQ-CORE-027).
    AskPlaces,
}

/// Where an entity of the scene is drawn in a frame of the game (ADR-0130).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    /// The id of the entity in the scene.
    pub id: Uuid,
    /// Its world matrix, as the frame draws it: between two steps of physics for a body.
    pub place: Mat4,
    /// The world matrix of its parent as the frame draws it; the identity for an entity
    /// without a parent.
    pub parent: Mat4,
}

/// What the editor needs of a frame of the game to draw its tools over it (ADR-0130).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameView {
    /// The request in effect when drawing started, even if the frame arrived later.
    pub camera_serial: u64,
    /// Whether this frame was drawn with the editor's camera.
    pub editor_camera: bool,
    /// The drawn view in frame pixels, absent without either camera.
    pub camera: Option<CameraView>,
    /// Where the entities that the editor watches ([`ToGame::Watch`]) are drawn, of those
    /// that the game has.
    pub places: Vec<Placed>,
}

/// A message from the game to the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToEditor {
    /// The first message: the game's version of the channel, and the key of
    /// [`EDITOR_CHANNEL`], which shows that the editor started it.
    Hello {
        /// [`CHANNEL_VERSION`] of the game.
        version: u32,
        /// The key of the environment variable.
        key: String,
    },
    /// The game made a new set of frames, for a new size. Every later [`ToEditor::Frame`] is
    /// one of this set, until the next.
    Frames(FrameSet),
    /// A frame is ready in `slot` of the set `set`.
    Frame {
        /// The number of the set of frames.
        set: u32,
        /// The frame of the set.
        slot: u32,
        /// The number of the frame, counted from the first frame of the game.
        number: u64,
        /// The view of the camera that drew it, and the places of the entities watched.
        view: FrameView,
    },
    /// Where every entity of the scene with a mesh or a sprite is drawn in the last frame,
    /// by its id: the answer to [`ToGame::AskPlaces`].
    Places(Vec<(Uuid, Mat4)>),
    /// The game holds the pointer, hidden and kept in the Viewport, or gives it back
    /// ([`CursorGrab`](vibe_core::CursorGrab)).
    Cursor {
        /// Whether it holds the pointer.
        held: bool,
    },
}

#[cfg(test)]
mod add_remove_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod held_scene_tests;
#[cfg(test)]
mod reread_tests;
#[cfg(test)]
mod restart_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod sight_tests;
#[cfg(all(test, target_os = "macos"))]
mod surface_tests;
#[cfg(test)]
mod tests;
#[cfg(all(test, target_os = "linux"))]
mod vulkan_tests;
