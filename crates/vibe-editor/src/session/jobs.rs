//! Work on files that the session runs on a thread of its own and lists as a task of the
//! status bar (REQ-EDITOR-190 to REQ-EDITOR-192, ADR-0073): an import, a save, the opening
//! of a project. The thread reports its stage, what it works on and its units; the session
//! moves those to the task each frame and takes the result once the work is done.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use super::activity::Units;
use super::tasks::{Share, TaskId, TaskList, QUIET_TIME};

/// The result of a job.
pub(super) trait Outcome: Send + 'static {
    /// The result of work whose thread ended without one: it panicked.
    fn stopped() -> Self;
}

/// What the thread of a job says.
enum Report<T> {
    /// The stage it is at now.
    Stage(&'static str),
    /// What it works on now: a file.
    Detail(String),
    /// The units done of those planned.
    Units(Units),
    /// The share done apart from the units: bytes (REQ-EDITOR-284).
    Share(Share),
    /// It is done, with its result.
    Done(T),
}

/// What the thread of a job uses to say how far it is and to learn whether to go on.
pub(super) struct Reporter<T> {
    send: Sender<Report<T>>,
    cancel: Arc<AtomicBool>,
}

impl<T> Reporter<T> {
    /// Says that the work is at `stage`.
    pub(super) fn stage(&self, stage: &'static str) {
        // Nobody listens once the job was dropped; the work then ends at the next check.
        let _ = self.send.send(Report::Stage(stage));
    }

    /// Says what the work is on now.
    pub(super) fn detail(&self, detail: String) {
        let _ = self.send.send(Report::Detail(detail));
    }

    /// Says how many units are done of those planned.
    pub(super) fn units(&self, done: usize, planned: usize) {
        let units = Units {
            done: u32::try_from(done).unwrap_or(u32::MAX),
            planned: u32::try_from(planned).unwrap_or(u32::MAX),
        };
        let _ = self.send.send(Report::Units(units));
    }

    /// Says how much is done of the whole apart from the units: the bytes of an import.
    pub(super) fn share(&self, done: u64, planned: u64) {
        let _ = self.send.send(Report::Share(Share { done, planned }));
    }

    /// Whether the work was cancelled, or the session that waits for it is gone.
    pub(super) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Work on a thread, listed as the task `task` until it is done.
pub(super) struct Job<T> {
    /// The task of the list that shows it.
    pub(super) task: TaskId,
    reports: Receiver<Report<T>>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl<T: Outcome> Job<T> {
    /// Starts `work` on a thread, listed in `tasks` as `name` at `stage`. The status bar
    /// shows it once it has run for [`QUIET_TIME`].
    ///
    /// # Errors
    ///
    /// When the thread cannot be started; nothing is listed then.
    pub(super) fn start(
        tasks: &mut TaskList,
        (name, stage): (&str, &'static str),
        cancellable: bool,
        work: impl FnOnce(&Reporter<T>) -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (send, reports) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let reporter = Reporter {
            send,
            cancel: Arc::clone(&cancel),
        };
        let thread = std::thread::Builder::new()
            .name(format!("vibe-editor {name}"))
            .spawn(move || {
                let result = work(&reporter);
                let _ = reporter.send.send(Report::Done(result));
            })?;
        let task = tasks.start(name, stage, cancellable, QUIET_TIME);
        Ok(Self {
            task,
            reports,
            cancel,
            thread: Some(thread),
        })
    }
}

impl<T: Outcome> Job<T> {
    /// Moves what the thread said to the task, and gives the result once the work is done;
    /// the task then leaves the list. When the task was cancelled, the thread is told to
    /// stop. Never waits.
    pub(super) fn poll(&mut self, tasks: &mut TaskList) -> Option<T> {
        self.notice_cancel(tasks);
        loop {
            let report = match self.reports.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Report::Done(T::stopped()),
            };
            if let Some(result) = self.apply(report, tasks) {
                return Some(result);
            }
        }
    }

    /// Waits for the work until `deadline`, or however long it takes without one, moving
    /// what the thread says to the task. Gives the result when the work is done by then.
    pub(super) fn wait_until(
        &mut self,
        tasks: &mut TaskList,
        deadline: Option<Instant>,
    ) -> Option<T> {
        loop {
            let received = match deadline {
                Some(deadline) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    self.reports.recv_timeout(left)
                }
                None => self
                    .reports
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            let report = match received {
                Ok(report) => report,
                Err(RecvTimeoutError::Timeout) => return None,
                Err(RecvTimeoutError::Disconnected) => Report::Done(T::stopped()),
            };
            if let Some(result) = self.apply(report, tasks) {
                return Some(result);
            }
        }
    }
}

impl<T> Job<T> {
    /// Whether the task of the job was cancelled: it was listed, and is not any more.
    pub(super) fn was_cancelled(&self, tasks: &TaskList) -> bool {
        !tasks.contains(self.task)
    }

    fn notice_cancel(&self, tasks: &TaskList) {
        if self.was_cancelled(tasks) {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn apply(&mut self, report: Report<T>, tasks: &mut TaskList) -> Option<T> {
        match report {
            Report::Stage(stage) => tasks.report(self.task, Some(stage), None, None),
            Report::Detail(detail) => tasks.report(self.task, None, Some(&detail), None),
            Report::Units(units) => tasks.report(self.task, None, None, Some(units)),
            Report::Share(share) => tasks.share(self.task, share),
            Report::Done(result) => {
                tasks.remove(self.task);
                self.join();
                return Some(result);
            }
        }
        None
    }

    /// Tells the thread to stop at its next check, and waits for it to end.
    pub(super) fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.join();
    }

    fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                log::error!("The thread of a job panicked");
            }
        }
    }
}

impl<T> Drop for Job<T> {
    /// A job that nobody waits for any more, for example when the editor closes, stops at
    /// its next check; the drop waits for it, so that its thread leaves nothing half done.
    fn drop(&mut self) {
        self.stop();
    }
}

/// Why work on a file failed, as a sentence for a toast: the common reasons in words, and
/// the others as the system says them.
pub(super) fn io_reason(error: &io::Error) -> String {
    if error.raw_os_error().is_none() && error.get_ref().is_some() {
        // A reason of the editor's own.
        return capitalised(&error.to_string());
    }
    let words = match error.kind() {
        io::ErrorKind::PermissionDenied => "Access is denied",
        io::ErrorKind::ReadOnlyFilesystem => "The disk is read-only",
        io::ErrorKind::StorageFull => "The disk is full",
        io::ErrorKind::NotFound => "It does not exist",
        _ => return capitalised(&error.to_string()),
    };
    words.to_owned()
}

/// `text` with a capital first letter.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Outcome for u32 {
        fn stopped() -> Self {
            0
        }
    }

    impl Outcome for bool {
        fn stopped() -> Self {
            false
        }
    }

    #[test]
    fn req_editor_190_a_job_reports_into_its_task_and_ends_with_its_result() {
        let mut tasks = TaskList::default();
        let mut job = Job::start(&mut tasks, ("Import", "Counting"), true, |reporter| {
            reporter.stage("Copying the files");
            reporter.detail("rock.png".into());
            reporter.units(1, 2);
            7_u32
        })
        .expect("thread");
        assert!(tasks.contains(job.task));
        assert_eq!(job.wait_until(&mut tasks, None), Some(7));
        assert!(!tasks.contains(job.task), "the task leaves the list");
    }

    #[test]
    fn req_editor_190_a_cancelled_job_is_told_to_stop() {
        let mut tasks = TaskList::default();
        let (go, wait) = mpsc::channel::<()>();
        let mut job = Job::start(&mut tasks, ("Import", "Copying"), true, move |reporter| {
            let _ = wait.recv();
            reporter.cancelled()
        })
        .expect("thread");
        tasks.remove(job.task);
        assert_eq!(job.poll(&mut tasks), None, "it still runs");
        go.send(()).expect("the thread waits");
        let saw = job.wait_until(&mut tasks, None);
        assert_eq!(saw, Some(true), "the thread saw the cancel");
    }
}
