//! Pictures of image and model files for the tiles of the grid.
//!
//! Images are decoded and shrunk on a background thread by [`ThumbnailCache`], which also
//! keeps them on disk in the project's cache folder. This module turns the results into egui
//! textures. Models are read on a background thread too, but their pictures are drawn with
//! the GPU, which the shell does not have: the window lends it once per frame
//! ([`Thumbnails::render_models`]). Without a window a model has a picture only when one is
//! in the cache folder.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::mesh_thumbnails::MeshThumbnailRenderer;
use crate::thumbnails::{ThumbnailCache, ThumbnailStatus, LARGE_THUMBNAIL_SIZE};

/// The most thumbnails asked for in one frame. A request may read the disk cache on the
/// interface thread, so a folder of many images is spread over a few frames.
const MAX_REQUESTS_PER_FRAME: usize = 8;
/// The most pictures of models drawn in one frame: each one holds up the frame.
const MAX_MODELS_PER_FRAME: usize = 1;
/// How soon to look again for pictures decoded in the background.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// The pictures of the image and model files, and the loader that prepares them.
pub(super) struct Thumbnails {
    cache: ThumbnailCache,
    textures: HashMap<PathBuf, egui::TextureHandle>,
    /// The models that had no picture in the cache folder while no GPU was lent. They are
    /// not looked up again in every frame.
    models_not_cached: HashSet<PathBuf>,
    requests_this_frame: usize,
}

impl Thumbnails {
    /// A loader that keeps its files in `cache_dir`.
    pub(super) fn new(cache_dir: PathBuf) -> Self {
        let mut cache = ThumbnailCache::with_cache_dir(cache_dir);
        cache.set_thumbnail_size(LARGE_THUMBNAIL_SIZE);
        Self {
            cache,
            textures: HashMap::new(),
            models_not_cached: HashSet::new(),
            requests_this_frame: 0,
        }
    }

    /// Collects what the background thread finished. Call once per frame, before
    /// [`Self::texture`].
    pub(super) fn begin_frame(&mut self, ctx: &egui::Context) {
        self.cache.poll();
        self.requests_this_frame = 0;
        if self.cache.pending_count() + self.cache.mesh_queue_count() > 0 {
            ctx.request_repaint_after(POLL_INTERVAL);
        }
    }

    /// Draws the pictures of the models that were read since the last call. The window
    /// calls it once per frame with its GPU.
    pub(super) fn render_models(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.cache.has_mesh_renderer() {
            self.cache
                .set_mesh_renderer(MeshThumbnailRenderer::new(device));
            self.models_not_cached.clear();
        }
        self.cache
            .generate_pending_mesh_thumbnails(device, queue, MAX_MODELS_PER_FRAME);
    }

    /// The picture of the model at `path`, once it is ready. Asks for it otherwise.
    pub(super) fn model_texture(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<&egui::TextureHandle> {
        if !self.textures.contains_key(path) && !self.models_not_cached.contains(path) {
            self.cache.request_mesh_thumbnail(path);
            self.upload(ctx, path);
            let asked = self.cache.has_mesh_renderer() || self.textures.contains_key(path);
            if !asked {
                self.models_not_cached.insert(path.to_path_buf());
            }
        }
        self.textures.get(path)
    }

    /// The picture of the image at `path`, once it is ready. Asks for it otherwise.
    pub(super) fn texture(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<&egui::TextureHandle> {
        if !self.textures.contains_key(path) {
            self.load(ctx, path);
        }
        self.textures.get(path)
    }

    /// Forgets every picture, so that they are read again from the files.
    pub(super) fn clear(&mut self) {
        self.cache.clear();
        self.textures.clear();
        self.models_not_cached.clear();
    }

    fn load(&mut self, ctx: &egui::Context, path: &Path) {
        if self.cache.status(path) == ThumbnailStatus::NotLoaded {
            if self.requests_this_frame >= MAX_REQUESTS_PER_FRAME {
                ctx.request_repaint();
                return;
            }
            self.requests_this_frame += 1;
            self.cache.request_thumbnail(path);
        }
        self.upload(ctx, path);
    }

    /// Makes an egui texture of the picture of `path` when the cache has it.
    fn upload(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(entry) = self.cache.get_cached(path) else {
            return;
        };
        let size = [entry.width as usize, entry.height as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &entry.texture_data);
        let name = format!("thumbnail:{}", path.display());
        let texture = ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
        self.textures.insert(path.to_path_buf(), texture);
    }
}
