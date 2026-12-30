//! Makes the shaders of a scene that nobody sees yet, on other threads (ADR-0172).
//!
//! While a scene is prepared behind another picture (ADR-0166), its frame is put together and
//! asked what its passes still have to make. As long as something is missing the passes do not
//! run, threads make it, and the frame goes on with the copies and the menus. In a frame that
//! is seen the passes make what they need themselves, and the log says for what.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use vibe_renderer::graph::{GraphExecuteError, GraphImports, PassTime};
use vibe_renderer::pass::PassResources;
use vibe_renderer::{PassGpu, Unmade};

use super::RenderState;

/// More threads than this do not make the shaders of a scene sooner: most wait for the one
/// with the longest shader. A browser has none.
const MOST_THREADS: usize = if cfg!(target_arch = "wasm32") { 0 } else { 4 };

/// Seconds of play after which every shader that a frame has to wait for is told to the author:
/// before that, a scene that was not prepared unseen makes what it needs.
const START_OF_PLAY: f32 = 1.0;

/// What is still to be made; the threads take from it.
type Queue = Arc<Mutex<VecDeque<Unmade>>>;

/// The threads at work, and what the last frame lacked.
pub(super) struct ShaderMaking {
    queue: Queue,
    most_threads: usize,
    threads: Vec<JoinHandle<()>>,
    /// The names of what the last frame did not have.
    lacks: Vec<String>,
    /// The names of what a frame that is seen does not have before its passes run. They make
    /// what they draw with, and leave what the scene may need another time.
    missing: Vec<String>,
    /// A thread ended without making its part. The frame then makes it, so that the failure
    /// is reported as that of any other frame.
    failed: bool,
    /// Whether a scene was prepared, so that what is made later was not foreseen.
    prepared: bool,
    /// The names of all that was made so far. A new size of the window makes it again.
    known: HashSet<String>,
    /// The names that the log has told of.
    told: HashSet<String>,
    /// How many seconds the scene has been seen without a break.
    played: f32,
    /// The size of the last frame.
    size: (u32, u32),
}

impl Default for ShaderMaking {
    fn default() -> Self {
        Self {
            queue: Queue::default(),
            most_threads: MOST_THREADS,
            threads: Vec::new(),
            lacks: Vec::new(),
            missing: Vec::new(),
            failed: false,
            prepared: false,
            known: HashSet::new(),
            told: HashSet::new(),
            played: 0.0,
            size: (0, 0),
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

    /// Notes what a frame that nobody sees makes.
    fn note(&mut self, unmade: &[Unmade]) {
        self.played = 0.0;
        self.known.extend(names_of(unmade));
    }

    /// Notes what a frame of `size` that is seen has made, `seconds` after the last one.
    /// Returns the names to tell the author of, each once.
    ///
    /// They are those that a scene did not have when it was prepared, and in the midst of play
    /// also those that it had with another shader: a pass is made again when what it draws
    /// asks for one. A new size of the window makes them all again, and that is no news.
    fn note_seen(&mut self, made: Vec<String>, size: (u32, u32), seconds: f32) -> Vec<String> {
        self.played += seconds;
        let resized = std::mem::replace(&mut self.size, size) != size;
        let in_play = self.played > START_OF_PLAY && !resized;
        made.into_iter()
            .filter(|name| {
                let is_new = self.known.insert(name.clone()) && self.prepared;
                (is_new || in_play) && self.told.insert(name.clone())
            })
            .collect()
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

fn names_of(parts: &[Unmade]) -> Vec<String> {
    parts.iter().map(|part| part.name().to_owned()).collect()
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

    /// Runs the passes, if they draw this frame, and tells the author of the game which shaders
    /// a frame that is seen had to wait for.
    pub(super) fn run_passes_when_made(
        &mut self,
        resources: &PassResources,
        imports: &GraphImports<'_>,
        measure: bool,
    ) -> Result<Vec<PassTime>, GraphExecuteError> {
        if !self.passes_can_run(resources) {
            return Ok(Vec::new());
        }
        let times = self.run_passes(imports, measure);
        if !self.kept_picture.covers() {
            self.tell_what_was_made(resources);
        }
        times
    }

    /// Tells of what was missing before the passes ran and is there now.
    fn tell_what_was_made(&mut self, resources: &PassResources) {
        let mut made = std::mem::take(&mut self.making.missing);
        if !made.is_empty() {
            let left = self.graph_pipeline.makers.unmade(resources);
            made.retain(|name| left.iter().all(|part| part.name() != name));
        }
        let size = self.dimensions();
        for name in self.making.note_seen(made, size, resources.delta_time) {
            log::warn!(
                "The shaders for '{name}' were made in a frame that is seen, which may take \
                 long: the scene did not have it, or had it in another form, when it was loaded"
            );
        }
    }

    /// Whether the passes draw this frame: not while the scene is prepared unseen and
    /// something for them is being made.
    fn passes_can_run(&mut self, resources: &PassResources) -> bool {
        let unseen = self.kept_picture.covers();
        // Before the question: what a thread finishes in between is not made twice.
        let busy = unseen && self.making.is_busy();
        let mut unmade = self.graph_pipeline.makers.unmade(resources);
        if unseen {
            let format = self.context.surface_format();
            unmade.extend(self.kept_picture.unmade(format));
        }
        if !unseen {
            self.making.missing = names_of(&unmade);
            self.making.lacks.clear();
            self.making.failed = false;
            return true;
        }
        self.making.note(&unmade);
        if unmade.is_empty() || self.making.failed {
            self.making.lacks.clear();
            self.making.prepared = true;
            return true;
        }
        self.making.lacks = names_of(&unmade);
        if !busy {
            let gpu = (&self.context.device, &self.context.queue);
            self.making.start(gpu, unmade);
        }
        false
    }
}

#[cfg(test)]
mod tests;
