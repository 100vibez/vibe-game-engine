//! Thumbnails of 3D models: read on a background thread, drawn with the GPU.

use std::path::{Path, PathBuf};

use vibe_assets::gltf_loader::InspectedModel;

use super::{SourceVersion, ThumbnailCache, ThumbnailEntry, ThumbnailStatus};
use crate::mesh_thumbnails::MeshThumbnailRenderer;
use crate::model_loader::ModelLoader;

/// The folder, inside the cache folder, of the pictures of models. Its name changes when the
/// pictures are drawn otherwise, so that pictures drawn the old way are not shown: version 2
/// draws every part of a model where the file places it, at 256 pixels; version 3 lights it
/// with a studio light on a mid-grey background (REQ-EDITOR-222); version 4 has the finest level
/// of detail alone (REQ-RND-155).
const MODEL_PICTURES_DIR: &str = "models-4";

impl ThumbnailCache {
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
        if self.mesh_queue.iter().any(|(p, _)| p == path) {
            return;
        }

        // Try to load from disk cache first
        let version = SourceVersion::of(path).ok();
        let dir = self.cache_dir.join(MODEL_PICTURES_DIR);
        if let Some(entry) = version
            .filter(|_| !self.rejected_models.contains(path))
            .and_then(|version| Self::load_from_dir(&dir, path, version))
        {
            self.textures.insert(path.to_path_buf(), entry);
            return;
        }
        if self.mesh_renderer.is_none() {
            return;
        }

        log::debug!("Reading the model for a thumbnail: {path:?}");
        self.mesh_queue.push_back((path.to_path_buf(), version));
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
            let Some(waiting) = self.mesh_queue.iter().position(|(p, _)| *p == path) else {
                continue;
            };
            let version = self
                .mesh_queue
                .remove(waiting)
                .and_then(|(_, version)| version);
            let entry = version
                .zip(scene)
                .and_then(|(version, scene)| {
                    self.render_model(device, queue, (&path, version), &scene)
                })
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
        (path, version): (&Path, SourceVersion),
        model: &InspectedModel,
    ) -> Option<ThumbnailEntry> {
        let pixels = self
            .mesh_renderer
            .as_ref()?
            .render_scene(device, queue, &model.scene);
        let Some(pixels) = pixels else {
            log::warn!("Failed to render mesh thumbnail for {path:?}");
            return None;
        };
        let size = crate::mesh_thumbnails::MESH_THUMBNAIL_SIZE;
        let entry = ThumbnailEntry::new(pixels, size, size, version.modified);
        let dir = self.cache_dir.join(MODEL_PICTURES_DIR);
        if let Err(e) = Self::save_to_disk_cache(path, version, &entry, &dir) {
            log::warn!("Failed to save mesh thumbnail to disk: {e}");
        } else if let Some(stamp) = self.stamp(path) {
            if let Err(e) = std::fs::write(stamp, model.revision.to_le_bytes()) {
                log::warn!("Failed to record model preview revision: {e}");
            }
        }
        Some(entry)
    }

    fn stamp(&self, path: &Path) -> Option<PathBuf> {
        let hash = Self::compute_path_hash(path)?;
        Some(self.cache_dir.join(format!("{hash}.model-version")))
    }

    /// The tile can use the source timestamp. Explicit inspection has also read
    /// the external files, so reject a picture that predates those bytes.
    pub(crate) fn check_model(&mut self, path: &Path, revision: u64) -> bool {
        let Some(stamp) = self.stamp(path) else {
            return true;
        };
        match std::fs::read(&stamp) {
            Ok(bytes) if bytes == revision.to_le_bytes() => return true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Old studio pictures have only the source version. Keep that
                // check and remember the dependencies from this inspection.
                self.request_mesh_thumbnail(path);
                if self.status(path) == ThumbnailStatus::Ready {
                    let _ = std::fs::write(stamp, revision.to_le_bytes());
                }
                return true;
            }
            _ => {}
        }
        self.invalidate(path);
        self.rejected_models.insert(path.to_owned());
        false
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
}
