//! The values a thumbnail is described with: its picture, its state and its errors.

use std::time::SystemTime;

use thiserror::Error;

/// Errors that can occur during thumbnail operations.
#[derive(Debug, Error)]
pub enum ThumbnailError {
    /// I/O error while reading or writing files.
    #[error("I/O error: {0}")]
    IoError(#[from] std::io::Error),

    /// Image decoding or encoding failed.
    #[error("Image error: {0}")]
    ImageError(#[from] image::ImageError),

    /// Unsupported asset type for thumbnail generation.
    #[error("Unsupported asset type: {0}")]
    UnsupportedType(String),

    /// Failed to compute file hash.
    #[error("Failed to compute file hash")]
    HashError,

    /// Cache directory could not be created or accessed.
    #[error("Cache directory error: {0}")]
    CacheDirectoryError(String),
}

/// Result type for thumbnail operations.
pub type ThumbnailResult<T> = Result<T, ThumbnailError>;

/// Represents the status of a thumbnail request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbnailStatus {
    /// Thumbnail is not yet loaded or generated.
    NotLoaded,
    /// Thumbnail generation is in progress.
    Loading,
    /// Thumbnail is ready and cached.
    Ready,
    /// Thumbnail generation failed.
    Failed,
}

/// A cached thumbnail entry containing pixel data and metadata.
#[derive(Debug, Clone)]
pub struct ThumbnailEntry {
    /// RGBA pixel data (4 bytes per pixel).
    pub texture_data: Vec<u8>,
    /// Width of the thumbnail in pixels.
    pub width: u32,
    /// Height of the thumbnail in pixels.
    pub height: u32,
    /// Last modification time of the source file.
    pub last_modified: SystemTime,
    /// Current status of the thumbnail.
    pub status: ThumbnailStatus,
}

impl ThumbnailEntry {
    /// Creates a new thumbnail entry with the given data.
    #[must_use]
    pub fn new(texture_data: Vec<u8>, width: u32, height: u32, last_modified: SystemTime) -> Self {
        Self {
            texture_data,
            width,
            height,
            last_modified,
            status: ThumbnailStatus::Ready,
        }
    }

    /// Creates a placeholder entry indicating the thumbnail is loading.
    #[must_use]
    pub fn loading() -> Self {
        Self {
            texture_data: Vec::new(),
            width: 0,
            height: 0,
            last_modified: SystemTime::UNIX_EPOCH,
            status: ThumbnailStatus::Loading,
        }
    }

    /// Creates a placeholder entry indicating the thumbnail failed to load.
    #[must_use]
    pub fn failed() -> Self {
        Self {
            texture_data: Vec::new(),
            width: 0,
            height: 0,
            last_modified: SystemTime::UNIX_EPOCH,
            status: ThumbnailStatus::Failed,
        }
    }
}
