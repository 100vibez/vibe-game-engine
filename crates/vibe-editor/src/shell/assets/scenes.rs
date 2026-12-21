//! Saved scene thumbnails (REQ-EDITOR-293). The loader belongs to one generation of
//! the project. Replacing it drops both queues and detaches workers without waiting.

mod draw;
mod saved;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use image::RgbaImage;
use vibe_assets::AssetRoot;

use saved::Saved;

const SIDE: u32 = 160;

enum Entry {
    Pending,
    NeedsGpu,
    Failed(String),
    Ready(egui::TextureHandle),
}

/// One read and one draw at most in flight. All disk access, including cache hits
/// and GPU-dependent material decoding, happens in these jobs.
pub(super) struct Scenes {
    cache: PathBuf,
    root: AssetRoot,
    entries: HashMap<PathBuf, Entry>,
    reads: VecDeque<PathBuf>,
    draws: VecDeque<(PathBuf, Saved)>,
    reading: Option<Job<saved::Lookup>>,
    drawing: Option<Job<RgbaImage>>,
    has_gpu: bool,
}

struct Job<T> {
    path: PathBuf,
    handle: JoinHandle<Result<T, String>>,
}

impl<T> Job<T> {
    fn finished(slot: &mut Option<Self>) -> Option<(PathBuf, Result<T, String>)> {
        if !slot.as_ref()?.handle.is_finished() {
            return None;
        }
        let job = slot.take()?;
        let result = job
            .handle
            .join()
            .unwrap_or_else(|_| Err("Scene thumbnail failed".into()));
        Some((job.path, result))
    }
}

impl Scenes {
    /// Start a new generation for a project, refresh, import, move or save.
    pub(super) fn new(cache_dir: PathBuf, project_root: PathBuf) -> Self {
        Self {
            cache: cache_dir,
            root: AssetRoot::new(project_root),
            entries: HashMap::new(),
            reads: VecDeque::new(),
            draws: VecDeque::new(),
            reading: None,
            drawing: None,
            has_gpu: false,
        }
    }

    /// Take completed work without waiting for any file or GPU.
    pub(super) fn begin_frame(&mut self, ctx: &egui::Context) {
        if let Some((path, result)) = Job::finished(&mut self.reading) {
            match result {
                Ok(saved::Lookup::Miss(saved)) => {
                    self.entries.insert(path.clone(), Entry::NeedsGpu);
                    self.draws.push_back((path, saved));
                }
                Ok(saved::Lookup::Hit(image)) => self.finish(ctx, path, Ok(image)),
                Err(error) => self.finish(ctx, path, Err(error)),
            }
        }
        if let Some((path, result)) = Job::finished(&mut self.drawing) {
            self.finish(ctx, path, result);
        }
        self.read_next();
        if self.pending() > 0 {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }

    /// Ask once per path, then return the last saved view once ready.
    pub(super) fn picture(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<&egui::TextureHandle> {
        if !self.entries.contains_key(path) {
            self.entries.insert(path.to_owned(), Entry::Pending);
            self.reads.push_back(path.to_owned());
            self.read_next();
            ctx.request_repaint();
        }
        match self.entries.get(path)? {
            Entry::Ready(texture) => Some(texture),
            _ => None,
        }
    }

    /// Why the file currently has only an icon, if known.
    pub(super) fn reason(&self, path: &Path) -> Option<&str> {
        match self.entries.get(path)? {
            Entry::Failed(error) => Some(error),
            Entry::NeedsGpu if !self.has_gpu => {
                Some("No GPU available and no current cached scene thumbnail")
            }
            _ => None,
        }
    }

    /// Consume the shared frame allowance only when starting a draw.
    pub(super) fn render_one(
        &mut self,
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> bool {
        self.has_gpu = true;
        if self.drawing.is_some() {
            return false;
        }
        let Some((path, saved)) = self.draws.pop_front() else {
            return false;
        };
        let gpu = (
            instance.clone(),
            adapter.clone(),
            device.clone(),
            queue.clone(),
        );
        let root = self.root.clone();
        let handle = thread::spawn(move || {
            let image = draw::render(gpu, &root, &saved.scene)?;
            saved.store(&root, &image)?;
            Ok(image)
        });
        self.drawing = Some(Job { path, handle });
        true
    }

    /// Count work that can still progress in this window.
    pub(super) fn pending(&self) -> usize {
        self.reads.len()
            + usize::from(self.reading.is_some())
            + usize::from(self.drawing.is_some())
            + if self.has_gpu { self.draws.len() } else { 0 }
    }

    fn read_next(&mut self) {
        if self.reading.is_some() {
            return;
        }
        let Some(path) = self.reads.pop_front() else {
            return;
        };
        let root = self.root.clone();
        let cache = self.cache.clone();
        let file = path.clone();
        let handle = thread::spawn(move || saved::lookup(&root, &file, &cache));
        self.reading = Some(Job { path, handle });
    }

    fn finish(&mut self, ctx: &egui::Context, path: PathBuf, result: Result<RgbaImage, String>) {
        let entry = match result {
            Err(error) => Entry::Failed(error),
            Ok(image) => {
                let pixels = egui::ColorImage::from_rgba_unmultiplied([SIDE as usize; 2], &image);
                let name = format!("scene thumbnail:{}", path.display());
                Entry::Ready(ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR))
            }
        };
        self.entries.insert(path, entry);
    }
}
