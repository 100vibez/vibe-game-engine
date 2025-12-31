//! Error types for the renderer.

use thiserror::Error;

/// Errors that can occur during rendering operations.
#[derive(Error, Debug)]
pub enum RenderError {
    /// Failed to request a graphics adapter.
    #[error("Failed to request graphics adapter")]
    RequestAdapterError,

    /// Failed to request a graphics device.
    #[error("Failed to request graphics device: {0}")]
    RequestDeviceError(#[from] wgpu::RequestDeviceError),

    /// Surface error occurred.
    #[error("Surface error: {0}")]
    SurfaceError(#[from] wgpu::SurfaceError),

    /// Failed to create surface.
    #[error("Failed to create surface")]
    CreateSurfaceError,
}
