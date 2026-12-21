//! A round of autosave, written on a thread of its own (REQ-EDITOR-285).
//!
//! The session makes the text of each copy on the interface thread, as the scene is when
//! the round starts, and a thread writes the copies one after the other. Each copy is
//! written beside its place under a hidden name and then renamed onto it, so that a write
//! that fails leaves the earlier copy whole. A round shows no task and posts no toast.
//!
//! A save or a closing that happens while a round writes marks the copy of its scene as
//! void. The thread checks the mark and renames under one lock, and the session marks under
//! the same lock before it removes the copy, so that no round leaves a copy of a scene that
//! was saved or closed since it started, whenever it ends.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::jobs::io_reason;

/// Where autosave writes its copies: the disk, or a stand-in with which a test holds a
/// write back or makes it fail ([`super::EditorSession::set_autosave_disk`]).
pub trait AutosaveDisk: Send + Sync {
    /// Writes `text` to the file `path`, which is made, or emptied first.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    fn write(&self, path: &Path, text: &str) -> io::Result<()>;

    /// Renames the file `from` onto `to`.
    ///
    /// # Errors
    ///
    /// When it cannot be renamed.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// The disk itself.
pub(super) struct Disk;

impl AutosaveDisk for Disk {
    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        fs::write(path, text)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
}

/// The hidden file beside the copy `copy` that a round writes and then renames onto it:
/// `.level.vscene.autosave.writing`. It is never offered as a copy.
#[must_use]
pub fn autosave_writing_path(copy: &Path) -> PathBuf {
    let name = copy.file_name().unwrap_or_default().to_string_lossy();
    copy.with_file_name(format!("{name}.writing"))
}

/// A copy for a round to write.
pub(super) struct CopyWrite {
    /// The name of its scene, for the Console.
    pub(super) name: String,
    /// The path of the copy.
    pub(super) copy: PathBuf,
    /// Its content, the scene as it was when the round started.
    pub(super) text: String,
}

/// How the write of a copy ended.
pub(super) enum CopyEnd {
    /// The copy is in place.
    Written,
    /// It was not written, for this reason; the earlier copy is as it was.
    Failed(String),
    /// It was not put in place: its scene was saved or closed, or the editor exits.
    Dropped,
}

/// A copy whose write ended: the name of its scene, its path and how it ended.
pub(super) type Ended = (String, PathBuf, CopyEnd);

/// What the session and the thread of a round share.
#[derive(Default)]
struct Shared {
    /// The copies that the round must not leave: their scene was saved or closed since the
    /// round started.
    void: Mutex<HashSet<PathBuf>>,
    /// The round stops before its next write or rename: the editor exits.
    stop: AtomicBool,
}

impl Shared {
    fn void(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.void.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A round that writes its copies.
pub(super) struct Round {
    shared: Arc<Shared>,
    ends: Receiver<Ended>,
    thread: Option<JoinHandle<()>>,
}

impl Round {
    /// Starts writing `writes` on a thread, with `disk`.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started; nothing is written then.
    pub(super) fn start(writes: Vec<CopyWrite>, disk: Arc<dyn AutosaveDisk>) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let (send, ends) = mpsc::channel();
        let on_thread = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("vibe-editor Autosave".to_owned())
            .spawn(move || write_all(writes, &*disk, &on_thread, &send))?;
        Ok(Self {
            shared,
            ends,
            thread: Some(thread),
        })
    }

    /// Marks the copy `copy` as one that this round must not leave.
    pub(super) fn void(&self, copy: &Path) {
        self.shared.void().insert(copy.to_path_buf());
    }

    /// The copies whose write ended since the last call, and whether the round is over.
    /// Never waits.
    pub(super) fn take_ends(&mut self) -> (Vec<Ended>, bool) {
        let mut ends = Vec::new();
        loop {
            match self.ends.try_recv() {
                Ok(end) => ends.push(end),
                Err(TryRecvError::Empty) => return (ends, false),
                Err(TryRecvError::Disconnected) => {
                    self.join();
                    return (ends, true);
                }
            }
        }
    }

    /// Waits for the round to end, and gives the copies whose write ended since the last
    /// [`Round::take_ends`].
    pub(super) fn wait(&mut self) -> Vec<Ended> {
        let ends = self.ends.iter().collect();
        self.join();
        ends
    }

    fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                log::error!("The thread of autosave panicked");
            }
        }
    }
}

impl Drop for Round {
    /// A round that the editor leaves, as when it exits, stops before its next write or
    /// rename, and the drop waits for it: it leaves no hidden file (REQ-EDITOR-285,
    /// criterion 8).
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.join();
    }
}

/// Writes each of `writes` in turn, and says how each ended, until the round stops.
fn write_all(
    writes: Vec<CopyWrite>,
    disk: &dyn AutosaveDisk,
    shared: &Shared,
    send: &mpsc::Sender<Ended>,
) {
    for write in writes {
        if shared.stop.load(Ordering::Relaxed) {
            return;
        }
        let end = write_copy(disk, shared, &write);
        // Nobody listens once the round was left; the thread then ends.
        let _ = send.send((write.name, write.copy, end));
    }
}

/// Writes `write` beside its copy under the hidden name, then renames it onto the copy,
/// unless its copy is void or the round stops. Leaves no hidden file when it fails.
fn write_copy(disk: &dyn AutosaveDisk, shared: &Shared, write: &CopyWrite) -> CopyEnd {
    let hidden = autosave_writing_path(&write.copy);
    if let Err(error) = disk.write(&hidden, &write.text) {
        remove_hidden(&hidden);
        return CopyEnd::Failed(io_reason(&error));
    }
    let void = shared.void();
    if void.contains(&write.copy) || shared.stop.load(Ordering::Relaxed) {
        drop(void);
        remove_hidden(&hidden);
        return CopyEnd::Dropped;
    }
    let renamed = disk.rename(&hidden, &write.copy);
    drop(void);
    match renamed {
        Ok(()) => CopyEnd::Written,
        Err(error) => {
            remove_hidden(&hidden);
            CopyEnd::Failed(io_reason(&error))
        }
    }
}

/// Removes the hidden file `hidden`, when there is one.
pub(super) fn remove_hidden(hidden: &Path) {
    match fs::remove_file(hidden) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            log::warn!("Cannot remove {}: {error}", hidden.display());
        }
        _ => {}
    }
}
