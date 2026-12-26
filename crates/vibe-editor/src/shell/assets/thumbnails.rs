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

use vibe_assets::AssetRoot;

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
    dir: PathBuf,
    root: AssetRoot,
    pub(super) scenes: super::scenes::Scenes,
    textures: HashMap<PathBuf, egui::TextureHandle>,
    /// The models that had no picture in the cache folder while no GPU was lent. They are
    /// not looked up again in every frame.
    models_not_cached: HashSet<PathBuf>,
    requests_this_frame: usize,
    /// The frame that `requests_this_frame` counts for. egui may run more than one pass in a
    /// frame, and each pass calls [`Self::begin_frame`].
    frame: Option<u64>,
}

impl Thumbnails {
    /// A loader that keeps its files in `cache_dir`.
    pub(super) fn new(cache_dir: PathBuf, root: &AssetRoot) -> Self {
        let mut cache = ThumbnailCache::with_cache_dir(cache_dir.clone());
        cache.set_thumbnail_size(LARGE_THUMBNAIL_SIZE);
        Self {
            cache,
            scenes: super::scenes::Scenes::new(cache_dir.clone(), root.clone()),
            dir: cache_dir,
            root: root.clone(),
            textures: HashMap::new(),
            models_not_cached: HashSet::new(),
            requests_this_frame: 0,
            frame: None,
        }
    }

    /// Collects what the background thread finished. Call in each pass of a frame, before
    /// [`Self::texture`]. The requests are counted per frame, not per pass.
    pub(super) fn begin_frame(&mut self, ctx: &egui::Context) {
        self.scenes.begin_frame(ctx);
        self.cache.poll();
        let frame = ctx.cumulative_frame_nr();
        if self.frame != Some(frame) {
            self.frame = Some(frame);
            self.requests_this_frame = 0;
        }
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

    /// How many pictures are being made in the background: images being read and models
    /// being read or waiting for the GPU. Collects what is finished first.
    pub(super) fn in_work(&mut self) -> usize {
        self.cache.poll();
        self.cache.pending_count() + self.cache.mesh_queue_count() + self.scenes.pending()
    }

    /// Forgets every picture, so that they are read again from the files.
    pub(super) fn clear(&mut self) {
        *self = Self::new(self.dir.clone(), &self.root);
    }

    pub(super) fn saved(&mut self) {
        self.scenes = super::scenes::Scenes::new(self.dir.clone(), self.root.clone());
    }

    pub(super) fn check_model(&mut self, path: &Path, revision: u64) {
        if !self.cache.check_model(path, revision) {
            self.models_not_cached.remove(path);
            self.textures.remove(path);
        }
    }

    pub(super) fn model_status(&self, path: &Path) -> &'static str {
        if !self.cache.has_mesh_renderer() {
            "No GPU available and no current cached preview"
        } else if self.cache.status(path) == ThumbnailStatus::Failed {
            "The model preview could not be drawn"
        } else {
            "Loading preview…"
        }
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::{Thumbnails, MAX_REQUESTS_PER_FRAME};
    use crate::thumbnails::ThumbnailStatus;

    /// Twelve images of 4 by 4 pixels in `dir`.
    fn images(dir: &TempDir) -> Vec<PathBuf> {
        (0..12)
            .map(|n| {
                let path = dir.path().join(format!("image{n:02}.png"));
                image::RgbaImage::new(4, 4).save(&path).expect("image");
                path
            })
            .collect()
    }

    /// REQ-EDITOR-019, criterion 2: egui may run a frame in two passes, and each pass asks
    /// for the pictures of the tiles it draws. The limit holds for the frame.
    #[test]
    fn req_editor_019_at_most_eight_pictures_are_asked_for_in_a_frame_of_two_passes() {
        let dir = TempDir::new().expect("temp dir");
        let paths = images(&dir);
        let mut thumbnails = Thumbnails::new(
            dir.path().join("cache"),
            &vibe_assets::AssetRoot::new(dir.path()),
        );
        let ctx = egui::Context::default();
        let mut passes = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            passes += 1;
            thumbnails.begin_frame(ui.ctx());
            for path in &paths {
                thumbnails.texture(ui.ctx(), path);
            }
            if ui.ctx().current_pass_index() == 0 {
                ui.ctx()
                    .request_discard("a second pass, as egui runs after a layout change");
            }
        });
        // egui's fonts are a texture that no renderer takes here.
        output.textures_delta.clear();
        assert_eq!(passes, 2);
        let asked = paths
            .iter()
            .filter(|path| thumbnails.cache.status(path) != ThumbnailStatus::NotLoaded)
            .count();
        assert_eq!(asked, MAX_REQUESTS_PER_FRAME);

        // The next frame asks for the rest.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            thumbnails.begin_frame(ui.ctx());
            for path in &paths {
                thumbnails.texture(ui.ctx(), path);
            }
        });
        output.textures_delta.clear();
        let asked = paths
            .iter()
            .filter(|path| thumbnails.cache.status(path) != ThumbnailStatus::NotLoaded)
            .count();
        assert_eq!(asked, paths.len());
    }
}
