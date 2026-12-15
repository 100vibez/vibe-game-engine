//! The opening of a project on a thread of its own (REQ-EDITOR-192, ADR-0073): its file is
//! read and its content scanned there. The session waits for it for [`QUIET_TIME`], so that
//! a project that opens at once opens as it always did; a slower one goes on as the task
//! "Open Project" of the status bar, which can be cancelled, and the project is taken in
//! the frame in which the thread is done. A failure is a toast.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::project::{ProjectError, ProjectState};

use super::jobs::{Job, Outcome};
use super::project::{LoadedProject, ProjectTemplate};
use super::tasks::QUIET_TIME;
use super::toasts::{Toast, ToastLevel, ToastLink};
use super::{EditorSession, NoticeLevel};

/// The name of the task.
const NAME: &str = "Open Project";

/// The stage while the project file is read.
const READING: &str = "Reading the project";

/// The stage while the content is scanned.
const SCANNING: &str = "Scanning the assets";

/// What the thread gives.
type Loading = Result<LoadedProject, ProjectError>;

impl Outcome for Loading {
    fn stopped() -> Self {
        Err(ProjectError::LoadError("the opening stopped".to_owned()))
    }
}

/// A project that opens in the background.
pub(super) struct OpenRun {
    job: Job<Loading>,
    path: PathBuf,
    /// Whether it takes the place of the open scenes ([`EditorSession::switch_project`]).
    replace: bool,
}

impl EditorSession {
    /// Reads the project in `path` on a thread, and makes it the open project once it is
    /// read; waits for it for the quiet time. See [`EditorSession::open_project`].
    pub(super) fn open_in_background(
        &mut self,
        path: &Path,
        replace: bool,
    ) -> Result<(), ProjectError> {
        // An opening that runs is given up for the newer one.
        self.opening = None;
        let folder = path.to_path_buf();
        let work = move |reporter: &super::jobs::Reporter<Loading>| {
            let project = ProjectState::load(&folder)?;
            reporter.stage(SCANNING);
            Ok(LoadedProject::scan(project))
        };
        let mut job = Job::start(&mut self.task_list, (NAME, READING), true, work)?;
        let deadline = Instant::now() + QUIET_TIME;
        match job.wait_until(&mut self.task_list, Some(deadline)) {
            Some(loading) => self.finish_open(path, replace, loading),
            None => {
                let path = path.to_path_buf();
                self.opening = Some(OpenRun { job, path, replace });
                Ok(())
            }
        }
    }

    /// Whether a project opens in the background.
    #[must_use]
    pub fn opening_project(&self) -> bool {
        self.opening.is_some()
    }

    /// The project that failed to open in the background since the last call, with why.
    pub fn take_failed_open(&mut self) -> Option<(PathBuf, ProjectError)> {
        self.failed_open.take()
    }

    /// Takes the project that opened in the background, once it is read. Called by
    /// [`EditorSession::update_background_work`].
    pub(super) fn update_opening(&mut self) {
        let Some(run) = &mut self.opening else {
            return;
        };
        let cancelled = run.job.was_cancelled(&self.task_list);
        let Some(loading) = run.job.poll(&mut self.task_list) else {
            return;
        };
        let Some(run) = self.opening.take() else {
            return;
        };
        if cancelled {
            let message = format!("Opening {} cancelled", run.path.display());
            self.notify(NoticeLevel::Info, message);
            return;
        }
        // Play may have started while the project was read.
        let loading = self.editing_for_project().and(loading);
        if let Err(error) = self.finish_open(&run.path, run.replace, loading) {
            self.failed_open = Some((run.path, error));
        }
    }

    /// Makes the project read from `path` the open project, or says why it failed.
    fn finish_open(
        &mut self,
        path: &Path,
        replace: bool,
        loading: Loading,
    ) -> Result<(), ProjectError> {
        let loaded = loading.inspect_err(|error| self.open_failed(path, error))?;
        if replace {
            self.replace_scenes_with(loaded, path, ProjectTemplate::SunAndSky);
        } else {
            self.adopt_project(loaded, path);
        }
        Ok(())
    }

    /// Says in the Console and in a toast that the project in `path` did not open.
    fn open_failed(&mut self, path: &Path, error: &ProjectError) {
        let message = format!("Failed to open project: {error}");
        self.notify(NoticeLevel::Error, message.clone());
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("Opening {name} failed");
        let link = ToastLink::Console(Some(message));
        let toast = Toast::new(ToastLevel::Error, title, error.to_string()).with_link(link);
        self.push_toast(toast);
    }
}
