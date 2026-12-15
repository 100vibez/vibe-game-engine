//! Writes the frames that the GPU read back into the file, on a thread of its own, so that
//! the game goes on with its next frame meanwhile.

use std::fs::File;
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use super::write_at;

/// A frame that the GPU read back, to be written into the file.
pub(super) struct Job {
    /// The slot of the frame.
    pub(super) slot: u32,
    /// The buffer that the frame was read back into.
    pub(super) buffer: wgpu::Buffer,
    /// Where the slot is in the file.
    pub(super) offset: u64,
    /// Whether the GPU could map the buffer.
    pub(super) mapped: Result<(), wgpu::BufferAsyncError>,
}

/// What the thread is given: a frame to write, or the end.
pub(super) enum Work {
    /// Writes a frame.
    Write(Job),
    /// Ends the thread. A buffer whose mapping the GPU never finished keeps a sender of the
    /// work alive in its callback, so the thread does not wait for every sender to be gone.
    Stop,
}

/// The thread that writes, and what it wrote: the slot, or why it could not.
pub(super) struct Writer {
    jobs: mpsc::Sender<Work>,
    written: Mutex<mpsc::Receiver<Result<u32, String>>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// Starts the thread that writes into `file`.
    pub(super) fn start(file: File) -> std::io::Result<Self> {
        let (jobs, todo) = mpsc::channel::<Work>();
        let (done, written) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("frames for the editor".to_owned())
            .spawn(move || write_until_stopped(&file, &todo, &done))?;
        Ok(Self {
            jobs,
            written: Mutex::new(written),
            thread: Some(thread),
        })
    }

    /// Where the GPU's callback hands a mapped buffer over.
    pub(super) fn jobs(&self) -> mpsc::Sender<Work> {
        self.jobs.clone()
    }

    /// The frames written since the last call, waiting up to `wait` for the first.
    pub(super) fn written(&self, wait: Duration) -> Result<Vec<u32>, String> {
        let written = self
            .written
            .lock()
            .map_err(|_| "the writer of the frames is broken".to_owned())?;
        let first = if wait.is_zero() {
            written.try_recv().ok()
        } else {
            written.recv_timeout(wait).ok()
        };
        first
            .into_iter()
            .chain(written.try_iter())
            .collect::<Result<Vec<u32>, String>>()
    }
}

impl Drop for Writer {
    /// Ends the thread once it has written what it was given.
    fn drop(&mut self) {
        let _ = self.jobs.send(Work::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The loop of the thread: writes each frame that it is given into `file` and says so, until
/// it is told to stop or nobody reads what it wrote.
fn write_until_stopped(
    file: &File,
    todo: &mpsc::Receiver<Work>,
    done: &mpsc::Sender<Result<u32, String>>,
) {
    while let Ok(Work::Write(job)) = todo.recv() {
        if done.send(write(file, &job)).is_err() {
            return;
        }
    }
}

/// Writes the frame of `job` into `file`, and gives the buffer back to the GPU.
fn write(file: &File, job: &Job) -> Result<u32, String> {
    job.mapped
        .clone()
        .map_err(|error| format!("the frame was not read back: {error}"))?;
    let written = job
        .buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|error| error.to_string())
        .and_then(|bytes| write_at(file, &bytes, job.offset).map_err(|e| e.to_string()));
    job.buffer.unmap();
    written.map(|()| job.slot)
}
