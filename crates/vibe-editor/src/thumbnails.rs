//! Thumbnail generation and caching for the asset browser.
//!
//! This module provides functionality for generating, caching, and managing
//! thumbnails for various asset types in the editor. Thumbnails are stored
//! both in memory and on disk for faster loading across sessions.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::SystemTime;

use crate::mesh_thumbnails::MeshThumbnailRenderer;
use crate::model_loader::ModelLoader;
use vibe_assets::gltf_loader::GltfScene;

use image::{DynamicImage, GenericImageView};
use thiserror::Error;

/// Default thumbnail size (width and height in pixels).
pub const DEFAULT_THUMBNAIL_SIZE: u32 = 64;

/// Large thumbnail size for detailed previews.
pub const LARGE_THUMBNAIL_SIZE: u32 = 128;

/// Cache subdirectory name within the editor config directory.
const CACHE_DIR_NAME: &str = "thumbnails";

/// File extension for cached thumbnails.
const CACHE_EXTENSION: &str = "thumb";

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
    pending: HashMap<PathBuf, SystemTime>,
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
    /// Mesh files waiting for their picture: being read, or read and not drawn yet.
    mesh_queue: VecDeque<PathBuf>,
    /// The background thread that reads mesh files; started with the first request.
    mesh_loader: Option<ModelLoader>,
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
            pending: HashMap::new(),
            cache_dir,
            thumbnail_size: DEFAULT_THUMBNAIL_SIZE,
            request_sender: Some(request_sender),
            result_receiver: Some(result_receiver),
            mesh_renderer: None,
            mesh_queue: VecDeque::new(),
            mesh_loader: None,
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

    /// Sets the mesh thumbnail renderer.
    ///
    /// This must be called with a renderer created from the wgpu device
    /// before mesh thumbnails can be generated.
    pub fn set_mesh_renderer(&mut self, renderer: MeshThumbnailRenderer) {
        self.mesh_renderer = Some(renderer);
    }

    /// Returns true if mesh thumbnail rendering is available.
    #[must_use]
    pub fn has_mesh_renderer(&self) -> bool {
        self.mesh_renderer.is_some()
    }

    /// Requests a mesh thumbnail for the given path.
    ///
    /// A picture in the disk cache is taken at once. Otherwise, and only when a mesh
    /// renderer is set, the file is read on a background thread and its picture is drawn
    /// during `generate_pending_mesh_thumbnails()` calls. A path that has an answer, also a
    /// failed one, is not asked for again until [`Self::clear`] or [`Self::invalidate`].
    pub fn request_mesh_thumbnail(&mut self, path: &Path) {
        if !Self::is_supported_mesh(path) || self.textures.contains_key(path) {
            return;
        }
        if self.mesh_queue.iter().any(|p| p == path) {
            return;
        }

        // Try to load from disk cache first
        if let Ok(modified) = fs::metadata(path).and_then(|m| m.modified()) {
            if let Some(entry) = self.load_from_disk_cache(path, modified) {
                self.textures.insert(path.to_path_buf(), entry);
                return;
            }
        }
        if self.mesh_renderer.is_none() {
            return;
        }

        log::debug!("Reading the model for a thumbnail: {path:?}");
        self.mesh_queue.push_back(path.to_path_buf());
        self.mesh_loader
            .get_or_insert_with(ModelLoader::new)
            .request(path);
    }

    /// Gets all cached mesh thumbnails that the browser hasn't received yet.
    /// Call this to get thumbnails that were loaded from disk cache.
    #[must_use]
    pub fn get_ready_mesh_thumbnails(&self) -> Vec<(PathBuf, ThumbnailEntry)> {
        self.textures
            .iter()
            .filter(|(path, entry)| {
                entry.status == ThumbnailStatus::Ready && Self::is_supported_mesh(path)
            })
            .map(|(path, entry)| (path.clone(), entry.clone()))
            .collect()
    }

    /// Draws the pictures of models that the background thread has read, using the GPU.
    ///
    /// This should be called from the main thread each frame.
    /// Generates up to `max_per_frame` thumbnails to avoid blocking.
    ///
    /// Returns the paths and entries of newly generated thumbnails.
    pub fn generate_pending_mesh_thumbnails(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        max_per_frame: usize,
    ) -> Vec<(PathBuf, ThumbnailEntry)> {
        let mut completed = Vec::new();
        for _ in 0..max_per_frame {
            let Some((path, scene)) = self.mesh_loader.as_ref().and_then(ModelLoader::try_take)
            else {
                break;
            };
            // A model that is no longer waited for was asked for before `clear`.
            let Some(waiting) = self.mesh_queue.iter().position(|p| *p == path) else {
                continue;
            };
            self.mesh_queue.remove(waiting);
            let entry = scene
                .and_then(|scene| self.render_model(device, queue, &path, &scene))
                .unwrap_or_else(ThumbnailEntry::failed);
            if entry.status == ThumbnailStatus::Ready {
                completed.push((path.clone(), entry.clone()));
            }
            self.textures.insert(path, entry);
        }
        completed
    }

    /// Draws the picture of one model and saves it to the disk cache.
    fn render_model(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        path: &Path,
        scene: &GltfScene,
    ) -> Option<ThumbnailEntry> {
        let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
        let pixels = self
            .mesh_renderer
            .as_ref()?
            .render_scene(device, queue, scene);
        let Some(pixels) = pixels else {
            log::warn!("Failed to render mesh thumbnail for {path:?}");
            return None;
        };
        let size = crate::mesh_thumbnails::MESH_THUMBNAIL_SIZE;
        if let Err(e) = Self::save_to_disk_cache(path, &pixels, size, size, &self.cache_dir) {
            log::warn!("Failed to save mesh thumbnail to disk: {e}");
        }
        Some(ThumbnailEntry::new(pixels, size, size, modified))
    }

    /// Returns the number of pending mesh thumbnails.
    #[must_use]
    pub fn mesh_queue_count(&self) -> usize {
        self.mesh_queue.len()
    }

    /// Checks if a file is a supported mesh format for thumbnails.
    #[must_use]
    pub fn is_supported_mesh(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext.to_lowercase().as_str(), "gltf" | "glb"))
    }

    /// Polls for completed thumbnail generations from the background thread.
    ///
    /// Call this periodically (e.g., each frame) to receive completed thumbnails.
    /// Returns a list of newly ready thumbnails (path, entry) for transfer to UI.
    pub fn poll(&mut self) -> Vec<(PathBuf, ThumbnailEntry)> {
        let mut ready = Vec::new();

        if let Some(ref receiver) = self.result_receiver {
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
        let needs_request = {
            // Check if already in cache and valid
            if let Some(entry) = self.textures.get(path) {
                if Self::is_cache_valid(path, entry) {
                    false // No request needed, cache is valid
                } else {
                    true // Cache is stale, need to regenerate
                }
            } else if self.pending.contains_key(path) {
                false // Already pending, don't request again
            } else {
                true // Not in cache, need to request
            }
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
        } else if self.pending.contains_key(path) {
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

        // Get file modification time
        let modified = match fs::metadata(path).and_then(|m| m.modified()) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("Failed to get file metadata for {:?}: {}", path, e);
                return;
            }
        };

        // Check if already pending
        if self.pending.contains_key(path) {
            return;
        }

        // Try to load from disk cache first
        if let Some(entry) = self.load_from_disk_cache(path, modified) {
            self.textures.insert(path.to_path_buf(), entry);
            return;
        }

        // Mark as pending and request generation
        self.pending.insert(path.to_path_buf(), modified);

        if let Some(ref sender) = self.request_sender {
            let request = ThumbnailRequest {
                path: path.to_path_buf(),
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
            Ok(modified) => entry.last_modified >= modified,
            Err(_) => false,
        }
    }

    /// Attempts to load a thumbnail from the disk cache.
    fn load_from_disk_cache(
        &self,
        path: &Path,
        source_modified: SystemTime,
    ) -> Option<ThumbnailEntry> {
        let cache_path = self.cache_path_for(path)?;

        if !cache_path.exists() {
            return None;
        }

        // Check if cache file is newer than source
        let cache_modified = fs::metadata(&cache_path).and_then(|m| m.modified()).ok()?;

        if cache_modified < source_modified {
            // Cache is stale
            return None;
        }

        // Load cached thumbnail
        let mut file = fs::File::open(&cache_path).ok()?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer).ok()?;

        // Parse cached data: [width:4][height:4][rgba_data:...]
        if buffer.len() < 8 {
            return None;
        }

        let width = u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]);
        let height = u32::from_le_bytes([buffer[4], buffer[5], buffer[6], buffer[7]]);
        let expected_size = (width * height * 4) as usize + 8;

        if buffer.len() != expected_size {
            return None;
        }

        let texture_data = buffer[8..].to_vec();

        Some(ThumbnailEntry::new(
            texture_data,
            width,
            height,
            source_modified,
        ))
    }

    /// Returns the cache file path for a given source file.
    fn cache_path_for(&self, path: &Path) -> Option<PathBuf> {
        let hash = Self::compute_path_hash(path)?;
        Some(self.cache_dir.join(format!("{hash}.{CACHE_EXTENSION}")))
    }

    /// Computes a hash string for the given path (used as cache filename).
    fn compute_path_hash(path: &Path) -> Option<String> {
        // Use a simple hash of the canonical path
        let canonical = path.canonicalize().ok()?;
        let path_str = canonical.to_string_lossy();

        // Simple FNV-1a hash
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in path_str.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }

        Some(format!("{:016x}", hash))
    }

    /// Background worker thread for thumbnail generation.
    fn background_worker(receiver: Receiver<ThumbnailRequest>, sender: Sender<ThumbnailMessage>) {
        while let Ok(request) = receiver.recv() {
            let result = Self::generate_thumbnail(&request.path, request.size, &request.cache_dir);

            let message = match result {
                Ok(entry) => ThumbnailMessage::Ready {
                    path: request.path,
                    entry,
                },
                Err(e) => {
                    log::warn!("Thumbnail generation error for {:?}: {}", request.path, e);
                    ThumbnailMessage::Failed { path: request.path }
                }
            };

            if sender.send(message).is_err() {
                // Main thread has shut down
                break;
            }
        }
    }

    /// Generates a thumbnail for the given image file.
    fn generate_thumbnail(
        path: &Path,
        size: u32,
        cache_dir: &Path,
    ) -> ThumbnailResult<ThumbnailEntry> {
        // Load the source image
        let img = image::open(path)?;

        // Get source modification time
        let last_modified = fs::metadata(path)?.modified()?;

        // Resize to thumbnail size (maintaining aspect ratio)
        let thumbnail = Self::resize_image(&img, size);
        let (width, height) = thumbnail.dimensions();

        // Convert to RGBA8
        let rgba = thumbnail.to_rgba8();
        let texture_data = rgba.into_raw();

        // Save to disk cache
        if let Err(e) = Self::save_to_disk_cache(path, &texture_data, width, height, cache_dir) {
            log::warn!("Failed to save thumbnail to disk cache: {}", e);
        }

        Ok(ThumbnailEntry::new(
            texture_data,
            width,
            height,
            last_modified,
        ))
    }

    /// Resizes an image to fit within the given size while maintaining aspect ratio.
    fn resize_image(img: &DynamicImage, max_size: u32) -> DynamicImage {
        let (orig_width, orig_height) = img.dimensions();

        // Calculate new dimensions maintaining aspect ratio
        let (new_width, new_height) = if orig_width > orig_height {
            let ratio = max_size as f32 / orig_width as f32;
            (max_size, (orig_height as f32 * ratio).round() as u32)
        } else {
            let ratio = max_size as f32 / orig_height as f32;
            ((orig_width as f32 * ratio).round() as u32, max_size)
        };

        // Ensure minimum size of 1
        let new_width = new_width.max(1);
        let new_height = new_height.max(1);

        img.resize(new_width, new_height, image::imageops::FilterType::Triangle)
    }

    /// Saves a thumbnail to the disk cache.
    fn save_to_disk_cache(
        source_path: &Path,
        texture_data: &[u8],
        width: u32,
        height: u32,
        cache_dir: &Path,
    ) -> ThumbnailResult<()> {
        let hash = Self::compute_path_hash(source_path).ok_or_else(|| ThumbnailError::HashError)?;

        let cache_path = cache_dir.join(format!("{hash}.{CACHE_EXTENSION}"));

        // Ensure cache directory exists
        fs::create_dir_all(cache_dir)?;

        // Write format: [width:4][height:4][rgba_data:...]
        let mut file = fs::File::create(&cache_path)?;
        file.write_all(&width.to_le_bytes())?;
        file.write_all(&height.to_le_bytes())?;
        file.write_all(texture_data)?;

        Ok(())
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
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    // =========================================================================
    // ThumbnailEntry tests
    // =========================================================================

    #[test]
    fn test_thumbnail_entry_new() {
        let data = vec![255, 0, 0, 255]; // Single red pixel
        let now = SystemTime::now();
        let entry = ThumbnailEntry::new(data.clone(), 1, 1, now);

        assert_eq!(entry.texture_data, data);
        assert_eq!(entry.width, 1);
        assert_eq!(entry.height, 1);
        assert_eq!(entry.status, ThumbnailStatus::Ready);
    }

    #[test]
    fn test_thumbnail_entry_loading() {
        let entry = ThumbnailEntry::loading();
        assert!(entry.texture_data.is_empty());
        assert_eq!(entry.status, ThumbnailStatus::Loading);
    }

    #[test]
    fn test_thumbnail_entry_failed() {
        let entry = ThumbnailEntry::failed();
        assert!(entry.texture_data.is_empty());
        assert_eq!(entry.status, ThumbnailStatus::Failed);
    }

    // =========================================================================
    // ThumbnailCache tests
    // =========================================================================

    #[test]
    fn test_thumbnail_cache_new() {
        let cache = ThumbnailCache::new();
        assert_eq!(cache.cached_count(), 0);
        assert_eq!(cache.pending_count(), 0);
        assert_eq!(cache.thumbnail_size(), DEFAULT_THUMBNAIL_SIZE);
    }

    #[test]
    fn test_thumbnail_cache_with_custom_dir() {
        let temp_dir = TempDir::new().unwrap();
        let cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());
        assert_eq!(cache.cache_dir, temp_dir.path());
    }

    #[test]
    fn test_thumbnail_cache_set_size() {
        let mut cache = ThumbnailCache::new();
        cache.set_thumbnail_size(128);
        assert_eq!(cache.thumbnail_size(), 128);
    }

    #[test]
    fn test_is_supported_image() {
        assert!(ThumbnailCache::is_supported_image(Path::new("test.png")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.PNG")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.jpg")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.jpeg")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.webp")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.bmp")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.gif")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.tiff")));
        assert!(ThumbnailCache::is_supported_image(Path::new("test.tif")));

        assert!(!ThumbnailCache::is_supported_image(Path::new("test.txt")));
        assert!(!ThumbnailCache::is_supported_image(Path::new("test.gltf")));
        assert!(!ThumbnailCache::is_supported_image(Path::new("test")));
    }

    #[test]
    fn test_thumbnail_cache_clear() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

        // Manually insert a dummy entry
        let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
        cache.textures.insert(PathBuf::from("test.png"), entry);

        assert_eq!(cache.cached_count(), 1);
        cache.clear();
        assert_eq!(cache.cached_count(), 0);
    }

    #[test]
    fn test_thumbnail_cache_invalidate() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

        let path = PathBuf::from("test.png");
        let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
        cache.textures.insert(path.clone(), entry);

        assert!(cache.textures.contains_key(&path));
        cache.invalidate(&path);
        assert!(!cache.textures.contains_key(&path));
    }

    #[test]
    fn test_thumbnail_cache_status() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

        let path = PathBuf::from("test.png");

        // Not loaded
        assert_eq!(cache.status(&path), ThumbnailStatus::NotLoaded);

        // Ready
        let entry = ThumbnailEntry::new(vec![0; 4], 1, 1, SystemTime::now());
        cache.textures.insert(path.clone(), entry);
        assert_eq!(cache.status(&path), ThumbnailStatus::Ready);

        // Failed
        cache
            .textures
            .insert(path.clone(), ThumbnailEntry::failed());
        assert_eq!(cache.status(&path), ThumbnailStatus::Failed);
    }

    #[test]
    fn test_compute_path_hash() {
        // Same path should produce same hash
        let hash1 = ThumbnailCache::compute_path_hash(Path::new("/tmp/test.png"));
        let hash2 = ThumbnailCache::compute_path_hash(Path::new("/tmp/test.png"));
        assert_eq!(hash1, hash2);

        // Different paths should produce different hashes (with high probability)
        let _hash3 = ThumbnailCache::compute_path_hash(Path::new("/tmp/other.png"));
        // Note: We can't assert hash1 != hash3 because hash1/hash3 might be None
        // if canonicalize fails (paths don't exist)
    }

    #[test]
    fn test_get_cached_returns_none_for_missing() {
        let temp_dir = TempDir::new().unwrap();
        let cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

        assert!(cache.get_cached(Path::new("nonexistent.png")).is_none());
    }

    #[test]
    fn test_get_cached_returns_entry() {
        let temp_dir = TempDir::new().unwrap();
        let mut cache = ThumbnailCache::with_cache_dir(temp_dir.path().to_path_buf());

        let path = PathBuf::from("test.png");
        let entry = ThumbnailEntry::new(vec![255, 0, 0, 255], 1, 1, SystemTime::now());
        cache.textures.insert(path.clone(), entry);

        let cached = cache.get_cached(&path);
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().width, 1);
    }

    // =========================================================================
    // Thumbnail generation tests
    // =========================================================================

    #[test]
    fn test_generate_thumbnail_sync_unsupported() {
        let result = generate_thumbnail_sync(Path::new("test.txt"), 64);
        assert!(result.is_err());
        match result {
            Err(ThumbnailError::UnsupportedType(ext)) => {
                assert_eq!(ext, "txt");
            }
            _ => panic!("Expected UnsupportedType error"),
        }
    }

    #[test]
    fn test_generate_thumbnail_sync_nonexistent() {
        let result = generate_thumbnail_sync(Path::new("nonexistent.png"), 64);
        assert!(result.is_err());
    }

    #[test]
    fn test_generate_thumbnail_sync_with_real_image() {
        let temp_dir = TempDir::new().unwrap();
        let image_path = temp_dir.path().join("test.png");

        // Create a simple 10x10 red PNG
        let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
        img.save(&image_path).unwrap();

        let result = generate_thumbnail_sync(&image_path, 64);
        assert!(result.is_ok());

        let entry = result.unwrap();
        assert_eq!(entry.status, ThumbnailStatus::Ready);
        assert!(entry.width <= 64);
        assert!(entry.height <= 64);
        assert!(!entry.texture_data.is_empty());
    }

    #[test]
    fn test_resize_maintains_aspect_ratio() {
        // Create a wide image (100x50)
        let img = image::RgbaImage::from_fn(100, 50, |_, _| image::Rgba([255, 255, 255, 255]));
        let dynamic_img = DynamicImage::ImageRgba8(img);

        let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
        let (width, height) = resized.dimensions();

        // Width should be 64, height should be 32 (maintaining 2:1 ratio)
        assert_eq!(width, 64);
        assert_eq!(height, 32);
    }

    #[test]
    fn test_resize_maintains_aspect_ratio_tall() {
        // Create a tall image (50x100)
        let img = image::RgbaImage::from_fn(50, 100, |_, _| image::Rgba([255, 255, 255, 255]));
        let dynamic_img = DynamicImage::ImageRgba8(img);

        let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
        let (width, height) = resized.dimensions();

        // Height should be 64, width should be 32 (maintaining 1:2 ratio)
        assert_eq!(width, 32);
        assert_eq!(height, 64);
    }

    #[test]
    fn test_resize_square_image() {
        // Create a square image (100x100)
        let img = image::RgbaImage::from_fn(100, 100, |_, _| image::Rgba([255, 255, 255, 255]));
        let dynamic_img = DynamicImage::ImageRgba8(img);

        let resized = ThumbnailCache::resize_image(&dynamic_img, 64);
        let (width, height) = resized.dimensions();

        assert_eq!(width, 64);
        assert_eq!(height, 64);
    }

    // =========================================================================
    // Placeholder thumbnail tests
    // =========================================================================

    #[test]
    fn test_placeholder_thumbnail() {
        let color = [128, 128, 128, 255]; // Gray
        let placeholder = placeholder_thumbnail(8, color);

        assert_eq!(placeholder.width, 8);
        assert_eq!(placeholder.height, 8);
        assert_eq!(placeholder.status, ThumbnailStatus::Ready);
        assert_eq!(placeholder.texture_data.len(), 8 * 8 * 4);

        // Check that all pixels have the correct color
        for chunk in placeholder.texture_data.chunks(4) {
            assert_eq!(chunk, &color);
        }
    }

    // =========================================================================
    // Disk cache tests
    // =========================================================================

    #[test]
    fn test_disk_cache_save_and_load() {
        let temp_dir = TempDir::new().unwrap();
        let cache_dir = temp_dir.path().join("cache");
        let image_path = temp_dir.path().join("test.png");

        // Create a test image
        let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
        img.save(&image_path).unwrap();

        // Save to disk cache - 2x2 red RGBA pixels = 16 bytes
        let texture_data = vec![
            255, 0, 0, 255, // pixel 1
            255, 0, 0, 255, // pixel 2
            255, 0, 0, 255, // pixel 3
            255, 0, 0, 255, // pixel 4
        ];
        ThumbnailCache::save_to_disk_cache(&image_path, &texture_data, 2, 2, &cache_dir).unwrap();

        // Create a cache and try to load
        let cache = ThumbnailCache::with_cache_dir(cache_dir);
        let modified = fs::metadata(&image_path).unwrap().modified().unwrap();
        let loaded = cache.load_from_disk_cache(&image_path, modified);

        assert!(loaded.is_some());
        let entry = loaded.unwrap();
        assert_eq!(entry.width, 2);
        assert_eq!(entry.height, 2);
        assert_eq!(entry.texture_data.len(), 16);
    }

    #[test]
    fn test_disk_cache_stale_detection() {
        let temp_dir = TempDir::new().unwrap();
        let cache_dir = temp_dir.path().join("cache");
        let image_path = temp_dir.path().join("test.png");

        // Create a test image
        let img = image::RgbaImage::from_fn(10, 10, |_, _| image::Rgba([255, 0, 0, 255]));
        img.save(&image_path).unwrap();

        // Save to disk cache - 2x2 red RGBA pixels = 16 bytes
        let texture_data = vec![
            255, 0, 0, 255, // pixel 1
            255, 0, 0, 255, // pixel 2
            255, 0, 0, 255, // pixel 3
            255, 0, 0, 255, // pixel 4
        ];
        ThumbnailCache::save_to_disk_cache(&image_path, &texture_data, 2, 2, &cache_dir).unwrap();

        // Wait a bit and modify the source file
        std::thread::sleep(std::time::Duration::from_millis(100));
        let mut file = fs::File::create(&image_path).unwrap();
        file.write_all(b"modified").unwrap();

        // Cache should be detected as stale
        let cache = ThumbnailCache::with_cache_dir(cache_dir);
        let modified = fs::metadata(&image_path).unwrap().modified().unwrap();
        let loaded = cache.load_from_disk_cache(&image_path, modified);

        assert!(loaded.is_none());
    }

    #[test]
    fn test_clear_disk_cache() {
        let temp_dir = TempDir::new().unwrap();
        let cache_dir = temp_dir.path().join("cache");

        // Create some cache files
        fs::create_dir_all(&cache_dir).unwrap();
        let cache_file = cache_dir.join("test.thumb");
        fs::write(&cache_file, b"test data").unwrap();

        assert!(cache_file.exists());

        // Clear disk cache
        let mut cache = ThumbnailCache::with_cache_dir(cache_dir.clone());
        cache.clear_disk_cache().unwrap();

        assert!(!cache_file.exists());
        assert!(cache_dir.exists()); // Directory should still exist
    }

    // =========================================================================
    // Error handling tests
    // =========================================================================

    #[test]
    fn test_thumbnail_error_display() {
        let io_err =
            ThumbnailError::IoError(std::io::Error::new(std::io::ErrorKind::NotFound, "test"));
        assert!(io_err.to_string().contains("I/O error"));

        let unsupported = ThumbnailError::UnsupportedType("xyz".to_string());
        assert!(unsupported.to_string().contains("xyz"));

        let hash_err = ThumbnailError::HashError;
        assert!(hash_err.to_string().contains("hash"));

        let cache_err = ThumbnailError::CacheDirectoryError("test".to_string());
        assert!(cache_err.to_string().contains("test"));
    }
}
