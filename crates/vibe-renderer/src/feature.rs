//! A part of the picture, which adds its passes to a frame.
//!
//! The engine's parts are features, and so are those of a game. How they are chosen and
//! ordered is on the page "Features and slots" (`docs/rendering/features.md`).

use crate::{FrameBuilder, FrameTargets};

/// A part of the picture. It adds passes to a frame.
///
/// A feature lives as long as it stays chosen. Its passes, and what they measured over earlier
/// frames, belong to it. It decides what it keeps when the frame is put together again for
/// another size or another setting.
pub trait RenderFeature: Send + Sync + 'static {
    /// A name for logs, timings and errors.
    fn name(&self) -> &'static str;

    /// What this feature reads that earlier features make only on request. Asked of all
    /// features before any of them builds.
    fn reads(&self) -> Reads {
        Reads::NOTHING
    }

    /// Adds the passes of this feature. `targets` offers what earlier features made and takes
    /// what this one makes.
    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets);
}

/// What a feature reads that is only made when some feature asks for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reads {
    /// The normals and the roughness of solid surfaces, written with their depth. A frame
    /// with [`Surface::None`](crate::Surface::None) has none.
    pub normals: bool,
    /// The pyramid of depth, for passes that march a ray over the picture.
    pub depth_pyramid: bool,
    /// How far each pixel moved since the frame before.
    pub motion: bool,
    /// The tone mapped picture as a texture, before it reaches the display.
    pub tone_mapped: bool,
}

impl Reads {
    /// Nothing that is made on request.
    pub const NOTHING: Self = Self {
        normals: false,
        depth_pyramid: false,
        motion: false,
        tone_mapped: false,
    };

    /// What either of two features reads.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            normals: self.normals || other.normals,
            depth_pyramid: self.depth_pyramid || other.depth_pyramid,
            motion: self.motion || other.motion,
            tone_mapped: self.tone_mapped || other.tone_mapped,
        }
    }
}
