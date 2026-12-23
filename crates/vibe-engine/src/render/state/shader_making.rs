//! Makes the shaders of a scene that nobody sees yet, on other threads (ADR-0172).
//!
//! While a scene is prepared behind another picture (ADR-0166), its frame is put together and
//! asked what its passes still have to make. As long as something is missing the passes do not
//! run, threads make it, and the frame goes on with the copies and the menus. In a frame that
//! is seen the passes make what they need themselves, and the log says for what.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use vibe_renderer::pass::PassResources;
use vibe_renderer::{PassGpu, Unmade};

use super::RenderState;

/// More threads than this do not make the shaders of a scene sooner: most wait for the one
/// with the longest shader. A browser has none.
const MOST_THREADS: usize = if cfg!(target_arch = "wasm32") { 0 } else { 4 };

/// What is still to be made; the threads take from it.
type Queue = Arc<Mutex<VecDeque<Unmade>>>;

/// The threads at work, and what the last frame lacked.
pub(super) struct ShaderMaking {
    queue: Queue,
    most_threads: usize,
    threads: Vec<JoinHandle<()>>,
    /// The names of what the last frame did not have.
    lacks: Vec<String>,
    /// A thread ended without making its part. The frame then makes it, so that the failure
    /// is reported as that of any other frame.
    failed: bool,
    /// Whether a scene was prepared, so that what is made later was not foreseen.
    prepared: bool,
    /// The names of all that was made so far. A new size of the window makes it again.
    known: HashSet<String>,
}

impl Default for ShaderMaking {
    fn default() -> Self {
        Self {
            queue: Queue::default(),
            most_threads: MOST_THREADS,
            threads: Vec::new(),
            lacks: Vec::new(),
            failed: false,
            prepared: false,
            known: HashSet::new(),
        }
    }
}

impl ShaderMaking {
    /// The names of what the last frame did not have.
    pub fn lacks(&self) -> &[String] {
        &self.lacks
    }

    /// Whether threads are at work. Takes those that have ended.
    fn is_busy(&mut self) -> bool {
        if self.threads.iter().any(|thread| !thread.is_finished()) {
            return true;
        }
        for thread in self.threads.drain(..) {
            self.failed |= thread.join().is_err();
        }
        false
    }

    /// Starts threads for `unmade`. Where there are none, as in a browser, one part is made
    /// here, and the next in the next frame.
    fn start(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), unmade: Vec<Unmade>) {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = (cores / 2).max(1).min(self.most_threads).min(unmade.len());
        lock(&self.queue).extend(unmade);
        for _ in 0..threads {
            let (queue, device, uploads) = (Arc::clone(&self.queue), gpu.0.clone(), gpu.1.clone());
            let thread = std::thread::Builder::new().name("vibe-shaders".into());
            let run = move || make_all(&queue, &device, &uploads);
            match thread.spawn(run) {
                Ok(thread) => self.threads.push(thread),
                Err(error) => log::debug!("No thread for shaders: {error}"),
            }
        }
        if self.threads.is_empty() {
            let first = lock(&self.queue).pop_front();
            lock(&self.queue).clear();
            if let Some(first) = first {
                first.make(PassGpu {
                    device: gpu.0,
                    queue: gpu.1,
                });
            }
        }
    }

    /// Notes what is made. Returns the names that are new after a scene was prepared: those
    /// that a frame that is seen has to wait for.
    fn note(&mut self, unmade: &[Unmade]) -> Vec<String> {
        let names = unmade.iter().map(|part| part.name().to_owned());
        let new = names.filter(|name| self.known.insert(name.clone()));
        let new: Vec<String> = new.collect();
        if self.prepared {
            new
        } else {
            Vec::new()
        }
    }
}

impl Drop for ShaderMaking {
    /// The device must not go while a driver works for it.
    fn drop(&mut self) {
        lock(&self.queue).clear();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn lock(queue: &Queue) -> std::sync::MutexGuard<'_, VecDeque<Unmade>> {
    queue.lock().expect("shader queue lock poisoned")
}

/// Makes what is in the queue until it is empty.
fn make_all(queue: &Queue, device: &wgpu::Device, uploads: &wgpu::Queue) {
    loop {
        // On a line of its own, so that the lock is not held while a shader is made.
        let next = lock(queue).pop_front();
        let Some(next) = next else {
            return;
        };
        next.make(PassGpu {
            device,
            queue: uploads,
        });
    }
}

impl RenderState {
    /// Whether the last frame ran no passes, because something for them is being made.
    pub(crate) fn waits_for_shaders(&self) -> bool {
        !self.making.lacks().is_empty()
    }

    /// Whether the passes draw this frame: not while the scene is prepared unseen and
    /// something for them is being made.
    pub(super) fn passes_can_run(&mut self, resources: &PassResources) -> bool {
        let unseen = self.kept_picture.covers();
        if !unseen && !self.making.prepared {
            // Nothing was foreseen, so there is nothing to tell of.
            return true;
        }
        // Before the question: what a thread finishes in between is not made twice.
        let busy = unseen && self.making.is_busy();
        let mut unmade = self.graph_pipeline.makers.unmade(resources);
        if unseen {
            let format = self.context.surface_format();
            unmade.extend(self.kept_picture.unmade(format));
        }
        let new = self.making.note(&unmade);
        if !unseen {
            // Once for each name, for the author of the game.
            for name in new {
                log::warn!(
                    "The shaders for '{name}' are made in a frame that is seen, which may take \
                     long: the scene did not have it when it was loaded"
                );
            }
            self.making.lacks.clear();
            self.making.failed = false;
            return true;
        }
        if unmade.is_empty() || self.making.failed {
            self.making.lacks.clear();
            self.making.prepared = true;
            return true;
        }
        self.making.lacks = unmade.iter().map(|part| part.name().to_owned()).collect();
        if !busy {
            let gpu = (&self.context.device, &self.context.queue);
            self.making.start(gpu, unmade);
        }
        false
    }
}

#[cfg(test)]
mod tests;
