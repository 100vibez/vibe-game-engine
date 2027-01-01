//! Why a configuration of the frame is refused.

use thiserror::Error;

/// Validation errors for pipeline configuration.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConfigError {
    #[error("output scale must be > 0")]
    InvalidOutputScale,
    /// A fixed view without a width or a height.
    #[error("`Smoothing::FixedView` needs a width and a height of at least 1 pixel")]
    EmptyFixedView,
    /// An output scale beside a fixed view, which has a size of its own.
    #[error("`output.scale` has to be 1 with `Smoothing::FixedView`, which has a size of its own")]
    ScaleWithFixedView,
    /// A setting whose job is done on the surfaces of solid objects, in a frame without them.
    #[error(
        "`{setting}` needs the surfaces of solid objects, and `surface` is `Surface::None`: \
         choose `{without}`, or another surface"
    )]
    NeedsSurface {
        /// The field of [`RenderConfig`](super::RenderConfig).
        setting: &'static str,
        /// The version of it that a frame without a surface can have.
        without: &'static str,
    },
}
