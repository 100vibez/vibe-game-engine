//! Pictures of image files for the tiles of the grid.
//!
//! Images are decoded and shrunk on a background thread by [`ThumbnailCache`], which also
//! keeps them on disk in the project's cache folder. This module turns the results into egui
//! textures. Models get no picture: their thumbnails are rendered with the GPU, which the
//! shell does not have.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::thumbnails::{ThumbnailCache, ThumbnailStatus, LARGE_THUMBNAIL_SIZE};

/// The most thumbnails asked for in one frame. A request may read the disk cache on the
/// interface thread, so a folder of many images is spread over a few frames.
const MAX_REQUESTS_PER_FRAME: usize = 8;
/// How soon to look again for pictures decoded in the background.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// The pictures of the image files, and the loader that prepares them.
pub(super) struct Thumbnails {
    cache: ThumbnailCache,
    textures: HashMap<PathBuf, egui::TextureHandle>,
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
            requests_this_frame: 0,
        }
    }

    /// Collects what the background thread finished. Call once per frame, before
    /// [`Self::texture`].
    pub(super) fn begin_frame(&mut self, ctx: &egui::Context) {
        self.cache.poll();
        self.requests_this_frame = 0;
        if self.cache.pending_count() > 0 {
            ctx.request_repaint_after(POLL_INTERVAL);
        }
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
