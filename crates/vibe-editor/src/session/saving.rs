//! The writing of the files of a save on a thread of its own (REQ-EDITOR-191, ADR-0073).
//!
//! The session makes the text of each file on the interface thread, where the scenes are,
//! and a thread writes them. The session waits for the thread for [`QUIET_TIME`]: a save
//! that is done by then ends as it always did, before the next frame. A longer one goes on
//! as the task "Save" of the status bar, and ends when its thread is done.
//!
//! Each file is written beside its place under a hidden name and then renamed onto it, so
//! that a save that fails, on a full or read-only disk, leaves the file as it was.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::jobs::{io_reason, Job, Outcome};
use super::tasks::QUIET_TIME;
use super::toasts::{Toast, ToastLevel, ToastLink};
use super::EditorSession;

/// The stage of a save.
const WRITING: &str = "Writing the files";

/// Writes a file to the path it is given.
type Writer = Box<dyn FnOnce(&Path) -> io::Result<()> + Send>;

/// A file of a save: where it goes, and what writes it.
pub(super) struct FileWrite {
    path: PathBuf,
    write: Writer,
}

impl FileWrite {
    /// The file `path` with `text`.
    pub(super) fn text(path: PathBuf, text: String) -> Self {
        let write = Box::new(move |to: &Path| fs::write(to, text));
        Self { path, write }
    }

    /// The file `path`, written by `write` to the path it is given.
    pub(super) fn with(path: PathBuf, write: Writer) -> Self {
        Self { path, write }
    }
}

/// What the thread of a save did: for each file, in the order of the writes, whether it
/// was written or why not. Shorter than the writes when the thread stopped before the end.
pub(super) struct Written(pub(super) Vec<Result<(), String>>);

impl Outcome for Written {
    fn stopped() -> Self {
        Self(Vec::new())
    }
}

impl Written {
    /// Why the write `index` was not done, or `None` when it was.
    pub(super) fn failure(&self, index: usize) -> Option<String> {
        match self.0.get(index) {
            Some(Ok(())) => None,
            Some(Err(reason)) => Some(reason.clone()),
            None => Some("The save stopped before it was done".to_owned()),
        }
    }
}

/// A save whose files are written, and the paths of its files.
pub(super) struct Writing {
    job: Job<Written>,
    paths: Vec<PathBuf>,
}

impl Writing {
    /// The paths of the files, in the order of the writes.
    pub(super) fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

impl EditorSession {
    /// Starts writing `writes` on a thread as the task `name` and waits for it for
    /// [`QUIET_TIME`]. Gives what was written when it is done by then, or the save that
    /// goes on.
    pub(super) fn write_files(
        &mut self,
        name: &str,
        writes: Vec<FileWrite>,
    ) -> Result<(Written, Vec<PathBuf>), Writing> {
        let paths: Vec<PathBuf> = writes.iter().map(|write| write.path.clone()).collect();
        let work = move |reporter: &_| write_all(writes, reporter);
        let job = Job::start(&mut self.task_list, (name, WRITING), false, work);
        let mut job = match job {
            Ok(job) => job,
            // Without a thread nothing is written; the save says that it stopped.
            Err(_) => return Ok((Written::stopped(), paths)),
        };
        let deadline = Instant::now() + QUIET_TIME;
        match job.wait_until(&mut self.task_list, Some(deadline)) {
            Some(written) => Ok((written, paths)),
            None => Err(Writing { job, paths }),
        }
    }

    /// Waits for every save that goes on, however long it takes, and ends it.
    pub fn wait_for_saves(&mut self) {
        for mut save in std::mem::take(&mut self.saves) {
            let written = save.writing.job.wait_until(&mut self.task_list, None);
            let written = written.unwrap_or_else(Written::stopped);
            self.finish_save_run(save, &written);
        }
    }

    /// Ends the saves whose files are written. Called by
    /// [`EditorSession::update_background_work`].
    pub(super) fn update_saves(&mut self) {
        for mut save in std::mem::take(&mut self.saves) {
            match save.writing.job.poll(&mut self.task_list) {
                Some(written) => self.finish_save_run(save, &written),
                None => self.saves.push(save),
            }
        }
    }

    /// Posts the toast "Save failed" with the first of `failures`, and writes a line for
    /// each of them to the Console.
    pub(super) fn save_failed(&mut self, failures: &[SaveFailure]) {
        let Some(first) = failures.first() else {
            return;
        };
        for failure in failures {
            let message = format!("Failed to save {}: {}", failure.what, failure.reason);
            self.notify(super::NoticeLevel::Error, message);
        }
        let reveal = format!("Failed to save {}", first.what);
        let line = format!("{}: {}", first.file, first.reason);
        let link = ToastLink::Console(Some(reveal));
        let toast = Toast::new(ToastLevel::Error, "Save failed", line).with_link(link);
        self.push_toast(toast);
    }
}

/// A file of a save that was not written.
pub(super) struct SaveFailure {
    /// What it holds, for the Console: "scene Courtyard", "project settings".
    pub(super) what: String,
    /// The name of its file.
    pub(super) file: String,
    /// Why it was not written.
    pub(super) reason: String,
}

impl SaveFailure {
    /// The failure of `what`, written to `path`, for `reason`.
    pub(super) fn new(what: String, path: &Path, reason: String) -> Self {
        let file = path.file_name().unwrap_or_default();
        let file = file.to_string_lossy().into_owned();
        Self { what, file, reason }
    }
}

/// Writes each of `writes`, reporting how many are done.
fn write_all(writes: Vec<FileWrite>, reporter: &super::jobs::Reporter<Written>) -> Written {
    let planned = writes.len();
    let mut results = Vec::with_capacity(planned);
    for (done, write) in writes.into_iter().enumerate() {
        let name = write.path.file_name().unwrap_or_default();
        reporter.detail(name.to_string_lossy().into_owned());
        reporter.units(done, planned);
        let result = replace(&write.path, write.write).map_err(|error| io_reason(&error));
        results.push(result);
    }
    Written(results)
}

/// Writes `text` as the file `path`, whole or not at all.
pub(crate) fn replace_text(path: &Path, text: String) -> io::Result<()> {
    replace(path, Box::new(move |to: &Path| fs::write(to, text)))
}

/// Writes the file `path` with `write`: first beside it under a hidden name, then renamed
/// onto it, so that a write that fails leaves the file as it was. A file that is read-only
/// is not replaced.
pub(super) fn replace(path: &Path, write: Writer) -> io::Result<()> {
    let refuse = |reason: &str| Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    if fs::metadata(path).is_ok_and(|meta| meta.permissions().readonly()) {
        return refuse("The file is read-only");
    }
    if path
        .parent()
        .is_some_and(|folder| !folder.as_os_str().is_empty() && !folder.is_dir())
    {
        return refuse("Its folder does not exist");
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let beside = path.with_file_name(format!(".{name}.saving"));
    let written = write(&beside).and_then(|()| fs::rename(&beside, path));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_191_a_file_that_cannot_be_written_stays_as_it_was() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let file = dir.path().join("Courtyard.vscene");
        fs::write(&file, "before").expect("file");
        let failing: Writer = Box::new(|to: &Path| {
            fs::write(to, "half")?;
            Err(io::Error::from(io::ErrorKind::StorageFull))
        });
        let error = replace(&file, failing).expect_err("it fails");
        assert_eq!(io_reason(&error), "The disk is full");
        assert_eq!(fs::read_to_string(&file).expect("file"), "before");
        let names: Vec<_> = fs::read_dir(dir.path()).expect("folder").collect();
        assert_eq!(names.len(), 1, "no hidden copy is left");
        let text: Writer = Box::new(|to: &Path| fs::write(to, "after"));
        replace(&file, text).expect("written");
        assert_eq!(fs::read_to_string(&file).expect("file"), "after");
    }

    #[test]
    fn req_editor_191_a_read_only_file_is_not_replaced() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let file = dir.path().join("Room.vscene");
        fs::write(&file, "before").expect("file");
        let mut permissions = fs::metadata(&file).expect("file").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions).expect("read-only");
        let text: Writer = Box::new(|to: &Path| fs::write(to, "after"));
        let error = replace(&file, text).expect_err("refused");
        assert_eq!(io_reason(&error), "The file is read-only");
        assert_eq!(fs::read_to_string(&file).expect("file"), "before");
    }
}
