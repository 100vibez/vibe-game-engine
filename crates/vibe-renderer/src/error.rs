//! Error types for the renderer.

use thiserror::Error;

use crate::backends::SUPPORTED_BACKENDS_NOTE;

/// Errors that can occur during rendering operations.
#[derive(Error, Debug)]
pub enum RenderError {
    /// The computer has no graphics adapter of an API that the engine draws with.
    #[error(
        "No graphics adapter that the engine can draw with was found. {note} Reason: {0}",
        note = SUPPORTED_BACKENDS_NOTE
    )]
    RequestAdapterError(#[from] wgpu::RequestAdapterError),

    /// The variable `WGPU_BACKEND` names no graphics API that the engine draws with.
    #[error(
        "WGPU_BACKEND={asked} names no graphics API that the engine draws with. {note}",
        note = SUPPORTED_BACKENDS_NOTE
    )]
    UnsupportedBackend {
        /// The value of the variable.
        asked: String,
    },

    /// Failed to request a graphics device.
    #[error("Failed to request graphics device: {0}")]
    RequestDeviceError(#[from] wgpu::RequestDeviceError),

    /// Ray backend selection failed.
    #[error(transparent)]
    Ray(#[from] crate::rays::RayError),

    /// Surface error occurred.
    #[error("Surface error: {0}")]
    SurfaceError(#[from] SurfaceError),

    /// Native handles can be temporarily unavailable during window startup.
    #[error("Failed to obtain window or display handle: {0}")]
    WindowHandle(#[from] wgpu::rwh::HandleError),

    /// Failed to create surface.
    #[error("Failed to create surface: {0}")]
    CreateSurfaceError(#[from] wgpu::CreateSurfaceError),
}

/// Why the next frame's surface texture could not be acquired.
#[derive(Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceError {
    /// Acquiring the texture timed out; skip the frame.
    #[error("timed out acquiring the surface texture")]
    Timeout,
    /// The window is occluded or minimized; skip the frame.
    #[error("the surface is occluded")]
    Occluded,
    /// The surface configuration is outdated; reconfigure and retry.
    #[error("the surface configuration is outdated")]
    Outdated,
    /// The surface was lost, or there is none; recreate or reconfigure it.
    #[error("the surface was lost")]
    Lost,
    /// A validation error was raised while acquiring the texture.
    #[error("validation error acquiring the surface texture")]
    Validation,
}
