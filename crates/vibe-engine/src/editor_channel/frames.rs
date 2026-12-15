//! The frames that a game hands to the editor: the interface of both ends, which each way of
//! passing frames has (ADR-0076, decision 1). This step passes them through a file
//! ([`super::FileFrameSender`]); the shared textures of the next steps are other kinds of
//! [`FrameStore`].

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::FileFrameReceiver;

/// The format of the frames: 8 bits for each of red, green, blue and alpha, in sRGB, as the
/// editor's Viewport has its picture. A view of `Rgba8Unorm` can be made of a texture that
/// [`FrameReceiver::show`] gives, for a painter that mixes colours as they are stored.
pub const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A set of frames that the game made for one size, as [`super::ToEditor::Frames`] names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSet {
    /// The number of the set, counted from 1 in a run of the game.
    pub set: u32,
    /// The width of each frame, in pixels.
    pub width: u32,
    /// The height of each frame, in pixels.
    pub height: u32,
    /// How many frames the set has; a frame is named by its slot, from 0.
    pub slots: u32,
    /// Where the frames are.
    pub store: FrameStore,
}

/// Where the frames of a set are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameStore {
    /// In a file that both the game and the editor open (ADR-0103). The frames follow one
    /// another, from slot 0; each is `height` rows of `row_bytes` bytes, from the top row
    /// down, and each row has the pixels of [`FRAME_FORMAT`] from the left, followed by unused
    /// bytes up to `row_bytes`.
    File {
        /// The file.
        path: PathBuf,
        /// The bytes of a row: at least 4 for each pixel, a multiple of 256.
        row_bytes: u32,
    },
}

impl FrameSet {
    /// The bytes of one frame in a [`FrameStore::File`], whose rows are `row_bytes` long.
    #[must_use]
    pub fn frame_bytes(&self, row_bytes: u32) -> u64 {
        u64::from(row_bytes) * u64::from(self.height)
    }
}

/// The game's end of a way of passing frames: the textures that it draws into, and the
/// handing over of a frame that it drew.
pub(crate) trait FrameSender: Send + Sync {
    /// Makes the frames of the set number `set` at the size `size`, width and height, on
    /// `device`, in place of those before, and describes them for the editor.
    fn make(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String>;

    /// The texture into which the frame of `slot` is drawn, of [`FRAME_FORMAT`] and the size
    /// of the set; `None` before a set was made.
    fn target(&self, slot: u32) -> Option<wgpu::Texture>;

    /// Starts handing the frame of `slot`, which was drawn and submitted, over to the editor,
    /// without waiting for the GPU. [`FrameSender::finished`] says when it is in place.
    fn submit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String>;

    /// The slots whose frames are in place for the editor since the last call, waiting up to
    /// `wait` for the GPU to finish the oldest frame first.
    fn finished(
        &mut self,
        device: &wgpu::Device,
        wait: std::time::Duration,
    ) -> Result<Vec<u32>, String>;
}

/// The editor's end of a way of passing frames: makes a frame that the game handed over a
/// texture of the editor's device.
pub trait FrameReceiver: Send {
    /// The set of frames that this receiver opened.
    fn set(&self) -> &FrameSet;

    /// Makes the frame of `slot` a texture of `device`, of [`FRAME_FORMAT`] and the size of
    /// the set, that can be shown and copied, and gives it. After this the editor can say
    /// [`super::ToGame::Taken`].
    ///
    /// # Errors
    ///
    /// When the frame cannot be read.
    fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<wgpu::Texture, String>;
}

/// Opens the frames of `set` for the editor, with the receiver of its kind of store.
///
/// # Errors
///
/// When the frames cannot be opened, such as a file that is not there.
pub fn open_receiver(set: &FrameSet) -> Result<Box<dyn FrameReceiver>, String> {
    match &set.store {
        FrameStore::File { .. } => Ok(Box::new(FileFrameReceiver::open(set)?)),
    }
}
