//! Reads model files on a background thread, for the pictures of the Assets pane.
//!
//! Reading a large model takes seconds, which the interface thread must not spend. The
//! thread hands over one model at a time: it reads the next file only when the last one was
//! taken, so that models do not pile up in memory while the GPU draws their pictures.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::thread;

use vibe_assets::gltf_loader::{GltfLoader, InspectedModel};

/// A model file that was read, or `None` when it could not be.
pub(crate) type LoadedModel = (PathBuf, Option<InspectedModel>);

/// The background thread and the two ends of its queues. Dropping it ends the thread.
pub(crate) struct ModelLoader {
    requests: Sender<PathBuf>,
    loaded: Receiver<LoadedModel>,
}

impl ModelLoader {
    /// Starts the thread.
    pub(crate) fn new() -> Self {
        let (requests, to_read) = channel::<PathBuf>();
        let (done, loaded) = sync_channel::<LoadedModel>(0);
        thread::spawn(move || read_models(to_read, &done));
        Self { requests, loaded }
    }

    /// Asks for the model at `path`.
    pub(crate) fn request(&self, path: &Path) {
        if self.requests.send(path.to_path_buf()).is_err() {
            log::warn!("The model loader has stopped; no picture of {path:?}");
        }
    }

    /// The next model that was read, if one is waiting.
    pub(crate) fn try_take(&self) -> Option<LoadedModel> {
        self.loaded.try_recv().ok()
    }
}

/// The work of the thread: reads each requested model, until either queue is closed.
fn read_models(to_read: Receiver<PathBuf>, done: &SyncSender<LoadedModel>) {
    for path in to_read {
        let scene = read(&path);
        if done.send((path, scene)).is_err() {
            break;
        }
    }
}

fn read(path: &Path) -> Option<InspectedModel> {
    match GltfLoader::inspect_file(path) {
        Ok(scene) => Some(scene),
        Err(error) => {
            log::warn!("Cannot read the model {}: {error}", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn a_file_that_is_no_model_comes_back_without_a_scene() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("broken.glb");
        std::fs::write(&path, b"not a model").expect("file");
        let loader = ModelLoader::new();
        loader.request(&path);

        let start = Instant::now();
        let (loaded, scene) = loop {
            if let Some(result) = loader.try_take() {
                break result;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "no answer");
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(loaded, path);
        assert!(scene.is_none());
    }
}
