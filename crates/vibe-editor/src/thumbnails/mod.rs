//! Thumbnail generation and caching for the asset browser.
//!
//! This module provides functionality for generating, caching, and managing
//! thumbnails for various asset types in the editor. Thumbnails are stored
//! both in memory and on disk for faster loading across sessions.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::SystemTime;

use crate::mesh_thumbnails::MeshThumbnailRenderer;
use crate::model_loader::ModelLoader;

use image::GenericImageView;

mod disk_cache;
mod mesh;
mod types;
mod version;
mod worker;

use version::SourceVersion;

pub use types::{ThumbnailEntry, ThumbnailError, ThumbnailResult, ThumbnailStatus};

/// Default thumbnail size (width and height in pixels).
pub const DEFAULT_THUMBNAIL_SIZE: u32 = 64;

/// Large thumbnail size for detailed previews.
pub const LARGE_THUMBNAIL_SIZE: u32 = 128;

/// Cache subdirectory name within the editor config directory.
const CACHE_DIR_NAME: &str = "thumbnails";

/// Message sent from the background thread to the main thread.
#[derive(Debug)]
enum ThumbnailMessage {
    /// Thumbnail generation completed successfully.
    Ready {
        path: PathBuf,
        entry: ThumbnailEntry,
    },
    /// Thumbnail generation failed.
    Failed { path: PathBuf },
}

/// Request sent to the background thread.
#[derive(Debug)]
struct ThumbnailRequest {
    /// Path to the source asset file.
    path: PathBuf,
    /// The file when the picture was asked for.
    version: SourceVersion,
    /// Desired thumbnail size.
    size: u32,
    /// Path to the cache directory.
    cache_dir: PathBuf,
}

/// Manages thumbnail generation, caching, and retrieval for assets.
///
/// The `ThumbnailCache` handles:
/// - In-memory caching of thumbnails for fast access
/// - Disk caching for persistence across sessions
/// - Background generation of thumbnails to avoid blocking the main thread
/// - Cache invalidation based on file modification times
/// - 3D mesh thumbnail rendering (GPU-based, main thread)
pub struct ThumbnailCache {
    /// In-memory cache of thumbnails, keyed by file path.
    textures: HashMap<PathBuf, ThumbnailEntry>,
    /// Paths that are currently being generated (pending).
    pending: HashSet<PathBuf>,
    /// Directory for storing cached thumbnails on disk.
    cache_dir: PathBuf,
    /// Default thumbnail size.
    thumbnail_size: u32,
    /// Sender for thumbnail requests to the background thread.
    request_sender: Option<Sender<ThumbnailRequest>>,
    /// Receiver for completed thumbnails from the background thread.
    result_receiver: Option<Receiver<ThumbnailMessage>>,
    /// Mesh thumbnail renderer (GPU-based, requires wgpu device).
    mesh_renderer: Option<MeshThumbnailRenderer>,
    /// Mesh files waiting for their picture: being read, or read and not drawn yet. With the
    /// file when it was asked for, unless it could not be found.
    mesh_queue: VecDeque<(PathBuf, Option<SourceVersion>)>,
    /// The background thread that reads mesh files; started with the first request.
    mesh_loader: Option<ModelLoader>,
    rejected_models: HashSet<PathBuf>,
}

impl ThumbnailCache {
    /// Creates a new thumbnail cache with the default cache directory.
    ///
    /// The cache directory is located at `~/.vibe-editor/thumbnails/`.
    /// If the directory cannot be created, thumbnails will only be cached in memory.
    #[must_use]
    pub fn new() -> Self {
        let cache_dir = Self::default_cache_dir();
        Self::with_cache_dir(cache_dir)
    }

    /// Creates a new thumbnail cache with a custom cache directory.
    #[must_use]
    pub fn with_cache_dir(cache_dir: PathBuf) -> Self {
        // Ensure cache directory exists
        if let Err(e) = fs::create_dir_all(&cache_dir) {
            log::warn!("Failed to create thumbnail cache directory: {e}");
        }

        // Set up background thread for thumbnail generation
        let (request_sender, request_receiver) = channel::<ThumbnailRequest>();
        let (result_sender, result_receiver) = channel::<ThumbnailMessage>();

        // Spawn background thread
        thread::spawn(move || {
            Self::background_worker(request_receiver, result_sender);
        });

        Self {
            textures: HashMap::new(),
            pending: HashSet::new(),
            cache_dir,
            thumbnail_size: DEFAULT_THUMBNAIL_SIZE,
            request_sender: Some(request_sender),
            result_receiver: Some(result_receiver),
            mesh_renderer: None,
            mesh_queue: VecDeque::new(),
            mesh_loader: None,
            rejected_models: HashSet::new(),
        }
    }

    /// Returns the default cache directory path.
    ///
    /// Uses the platform-specific config directory (e.g., `~/.vibe-editor/thumbnails/`).
    #[must_use]
    pub fn default_cache_dir() -> PathBuf {
        dirs_next::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("vibe-editor")
            .join(CACHE_DIR_NAME)
    }

    /// Sets the default thumbnail size.
    pub fn set_thumbnail_size(&mut self, size: u32) {
        self.thumbnail_size = size;
    }

    /// Returns the current thumbnail size.
    #[must_use]
    pub fn thumbnail_size(&self) -> u32 {
        self.thumbnail_size
    }

    /// Polls for completed thumbnail generations from the background thread.
    ///
    /// Call this periodically (e.g., each frame) to receive completed thumbnails.
    /// Returns a list of newly ready thumbnails (path, entry) for transfer to UI.
    pub fn poll(&mut self) -> Vec<(PathBuf, ThumbnailEntry)> {
        let mut ready = Vec::new();

        let Some(ref receiver) = self.result_receiver else {
            return ready;
        };

        // Process all available messages
        while let Ok(message) = receiver.try_recv() {
            match message {
                ThumbnailMessage::Ready { path, entry } => {
                    log::debug!("Thumbnail ready for: {path:?}");
                    self.pending.remove(&path);
                    ready.push((path.clone(), entry.clone()));
                    self.textures.insert(path, entry);
                }
                ThumbnailMessage::Failed { path } => {
                    log::warn!("Thumbnail generation failed for: {path:?}");
                    self.pending.remove(&path);
                    self.textures.insert(path.clone(), ThumbnailEntry::failed());
                }
            }
        }

        ready
    }

    /// Gets a thumbnail for the given asset path.
    ///
    /// Returns `Some(entry)` if the thumbnail is cached and ready,
    /// `None` if the thumbnail is not yet loaded or being generated.
    ///
    /// If the thumbnail is not cached, this will trigger asynchronous generation.
    pub fn get(&mut self, path: &Path) -> Option<&ThumbnailEntry> {
        // First check if we need to request generation
        let needs_request = match self.textures.get(path) {
            // In the cache: a request is needed only when the entry is stale
            Some(entry) => !Self::is_cache_valid(path, entry),
            // Not in the cache: a request is needed unless one is already pending
            None => !self.pending.contains(path),
        };

        // Request generation if needed (mutable borrow)
        if needs_request {
            self.request_thumbnail(path);
            return None;
        }

        // Return cached entry if valid (immutable borrow)
        self.textures
            .get(path)
            .filter(|e| e.status == ThumbnailStatus::Ready)
    }

    /// Gets a thumbnail if it's already cached, without triggering generation.
    #[must_use]
    pub fn get_cached(&self, path: &Path) -> Option<&ThumbnailEntry> {
        self.textures
            .get(path)
            .filter(|e| e.status == ThumbnailStatus::Ready)
    }

    /// Returns the status of a thumbnail for the given path.
    #[must_use]
    pub fn status(&self, path: &Path) -> ThumbnailStatus {
        if let Some(entry) = self.textures.get(path) {
            entry.status
        } else if self.pending.contains(path) {
            ThumbnailStatus::Loading
        } else {
            ThumbnailStatus::NotLoaded
        }
    }

    /// Requests thumbnail generation for the given path.
    ///
    /// This is called automatically by `get()` when a thumbnail is not cached.
    pub fn request_thumbnail(&mut self, path: &Path) {
        if !Self::is_supported_image(path) {
            log::debug!("Unsupported image type for thumbnail: {path:?}");
            return;
        }

        let version = match SourceVersion::of(path) {
            Ok(version) => version,
            Err(e) => {
                log::warn!("Failed to get file metadata for {:?}: {}", path, e);
                return;
            }
        };

        // Check if already pending
        if self.pending.contains(path) {
            return;
        }

        // Try to load from disk cache first
        if let Some(entry) = self.load_from_disk_cache(path, version) {
            self.textures.insert(path.to_path_buf(), entry);
            return;
        }

        // Mark as pending and request generation
        self.pending.insert(path.to_path_buf());

        if let Some(ref sender) = self.request_sender {
            let request = ThumbnailRequest {
                path: path.to_path_buf(),
                version,
                size: self.thumbnail_size,
                cache_dir: self.cache_dir.clone(),
            };

            if let Err(e) = sender.send(request) {
                log::error!("Failed to send thumbnail request: {}", e);
                self.pending.remove(path);
            }
        }
    }

    /// Invalidates the cache for a specific path.
    pub fn invalidate(&mut self, path: &Path) {
        self.textures.remove(path);
        self.pending.remove(path);
    }

    /// Clears all cached thumbnails (both memory and pending).
    pub fn clear(&mut self) {
        self.textures.clear();
        self.pending.clear();
        self.mesh_queue.clear();
        self.mesh_loader = None;
        self.rejected_models.clear();
    }

    /// Clears the disk cache directory.
    pub fn clear_disk_cache(&mut self) -> ThumbnailResult<()> {
        if self.cache_dir.exists() {
            fs::remove_dir_all(&self.cache_dir)?;
            fs::create_dir_all(&self.cache_dir)?;
        }
        Ok(())
    }

    /// Returns the number of cached thumbnails.
    #[must_use]
    pub fn cached_count(&self) -> usize {
        self.textures.len()
    }

    /// Returns the number of pending thumbnail requests.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Checks if a file extension is supported for thumbnail generation.
    #[must_use]
    pub fn is_supported_image(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tiff" | "tif"
                )
            })
    }

    /// Checks if the cached entry is still valid based on file modification time.
    fn is_cache_valid(path: &Path, entry: &ThumbnailEntry) -> bool {
        if entry.status != ThumbnailStatus::Ready {
            return false;
        }

        match fs::metadata(path).and_then(|m| m.modified()) {
            Ok(modified) => entry.last_modified == modified,
            Err(_) => false,
        }
    }
}

impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ThumbnailCache {
    fn drop(&mut self) {
        // Drop the sender to signal the background thread to stop
        self.request_sender.take();
    }
}

/// Synchronously generates a thumbnail for an image file.
///
/// This is useful for one-off thumbnail generation without using the cache.
/// For repeated access, use `ThumbnailCache` instead.
pub fn generate_thumbnail_sync(path: &Path, size: u32) -> ThumbnailResult<ThumbnailEntry> {
    if !ThumbnailCache::is_supported_image(path) {
        return Err(ThumbnailError::UnsupportedType(
            path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("unknown")
                .to_string(),
        ));
    }

    let img = image::open(path)?;
    let last_modified = fs::metadata(path)?.modified()?;

    let thumbnail = ThumbnailCache::resize_image(&img, size);
    let (width, height) = thumbnail.dimensions();
    let rgba = thumbnail.to_rgba8();
    let texture_data = rgba.into_raw();

    Ok(ThumbnailEntry::new(
        texture_data,
        width,
        height,
        last_modified,
    ))
}

/// Returns a placeholder thumbnail of the given size with a solid color.
///
/// Useful for displaying while the actual thumbnail is loading.
#[must_use]
pub fn placeholder_thumbnail(size: u32, color: [u8; 4]) -> ThumbnailEntry {
    let pixel_count = (size * size) as usize;
    let mut texture_data = Vec::with_capacity(pixel_count * 4);

    for _ in 0..pixel_count {
        texture_data.extend_from_slice(&color);
    }

    ThumbnailEntry {
        texture_data,
        width: size,
        height: size,
        last_modified: SystemTime::UNIX_EPOCH,
        status: ThumbnailStatus::Ready,
    }
}

#[cfg(test)]
mod tests;
