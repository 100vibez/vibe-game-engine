//! The long work that runs, as the status bar lists it (REQ-EDITOR-150, REQ-EDITOR-151,
//! ADR-0070): the task of the program of the game (Play, Build, Run Build, Write Component
//! Types, `activity.rs`) and work that other parts of the editor do in the background, such
//! as the pictures of the assets. Each has a name, a stage in words, the units done of the
//! planned when they are known, the time since it started, and whether it can be cancelled.

use std::time::{Duration, Instant};

use super::activity::{Progress, Units};
use super::toasts::{Toast, ToastLevel};
use super::EditorSession;

/// The id of a task of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(u64);

#[cfg(test)]
impl TaskId {
    /// An id for the tests of a task on its own.
    pub(super) const TEST: Self = Self(0);
}

/// What the status bar shows of a task that runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskStatus {
    /// Its id, for [`EditorSession::cancel`].
    pub id: TaskId,
    /// What runs, as a menu item or a button names it: "Play", "Build".
    pub name: String,
    /// What it does now, as a sentence without a full stop: "Compiling the game".
    pub stage: String,
    /// What the stage works on, when it is known: the units that Cargo compiles now.
    pub detail: Option<String>,
    /// The units done of those planned, once they are known.
    pub units: Option<Units>,
    /// The share of the task that is done, when it is not that of its units: the bytes that
    /// an import copied (REQ-EDITOR-284).
    pub share: Option<Share>,
    /// The time since it started.
    pub elapsed: Duration,
    /// Whether it can be cancelled.
    pub cancellable: bool,
}

impl TaskStatus {
    /// The part of the task that is done, from 0 to 1, once it is known: its share, or else
    /// that of its units.
    #[must_use]
    pub fn fraction(&self) -> Option<f32> {
        self.share
            .map(Share::fraction)
            .or_else(|| self.units.map(Units::fraction))
    }
}

/// The share of a task that is done, apart from its units: the bytes copied of the bytes
/// planned (REQ-EDITOR-284). Counted in 64 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    /// What is done.
    pub done: u64,
    /// The whole.
    pub planned: u64,
}

impl Share {
    /// The part that is done, from 0 to 1; 0 when the whole is 0.
    #[must_use]
    pub fn fraction(self) -> f32 {
        if self.planned == 0 {
            return 0.0;
        }
        // In 64 bits, so that the share of more than 4 GiB stays right.
        (self.done as f64 / self.planned as f64).clamp(0.0, 1.0) as f32
    }
}

/// The words of the task of the game, for the status bar and the buttons of the top bar.
impl Progress {
    /// What the task does now, in a few words: the stage, or that Cargo waits for a lock.
    #[must_use]
    pub fn stage_text(&self) -> &'static str {
        if self.waiting {
            "Waiting for another build to finish"
        } else {
            self.stage.text()
        }
    }

    /// What the stage works on, when it is known: the units that Cargo compiles now, the
    /// first two with the number of the others.
    #[must_use]
    pub fn detail_text(&self) -> Option<String> {
        if self.compiling.is_empty() {
            return None;
        }
        let names = &self.compiling;
        let shown = names.iter().take(2).map(String::as_str);
        let mut text = shown.collect::<Vec<_>>().join(", ");
        if names.len() > 2 {
            text.push_str(&format!(" and {} more", names.len() - 2));
        }
        Some(text)
    }
}

/// Work in the background that a part of the editor reports.
#[derive(Debug, Clone)]
struct BackgroundTask {
    id: TaskId,
    name: String,
    stage: String,
    detail: Option<String>,
    units: Option<Units>,
    share: Option<Share>,
    started: Instant,
    /// From when the status bar shows it: work of the session's own that ends within
    /// [`QUIET_TIME`] is never shown, so that it does not make the status bar flicker.
    shown_from: Instant,
    /// Kept out of the status bar until [`TaskList::show`], whatever `shown_from` says.
    held: bool,
    cancellable: bool,
}

impl BackgroundTask {
    fn status(&self, now: Instant) -> TaskStatus {
        TaskStatus {
            id: self.id,
            name: self.name.clone(),
            stage: self.stage.clone(),
            detail: self.detail.clone(),
            units: self.units,
            share: self.share,
            elapsed: now.saturating_duration_since(self.started),
            cancellable: self.cancellable,
        }
    }
}

/// How long the session's own work in the background (an import, a save, the opening of a
/// project) runs before the status bar shows it (REQ-EDITOR-190 to REQ-EDITOR-192).
pub const QUIET_TIME: Duration = Duration::from_millis(500);

/// The tasks in the background, and the ids given so far.
#[derive(Debug, Default)]
pub(super) struct TaskList {
    background: Vec<BackgroundTask>,
    next_id: u64,
}

impl TaskList {
    /// A new id, never given before in this session.
    pub(super) fn next_id(&mut self) -> TaskId {
        self.next_id += 1;
        TaskId(self.next_id)
    }

    /// Lists work named `name` at `stage`, which the status bar shows from `quiet` after
    /// now. Its id is given at once, so that it can be cancelled before it is shown.
    pub(super) fn start(
        &mut self,
        name: &str,
        stage: &str,
        cancellable: bool,
        quiet: Duration,
    ) -> TaskId {
        let id = self.next_id();
        let started = Instant::now();
        self.background.push(BackgroundTask {
            id,
            name: name.to_owned(),
            stage: stage.to_owned(),
            detail: None,
            units: None,
            share: None,
            started,
            shown_from: started + quiet,
            held: false,
            cancellable,
        });
        id
    }

    /// Keeps the task `id` out of the status bar until [`TaskList::show`]: work that may
    /// turn out to have nothing to do (REQ-EDITOR-274).
    pub(super) fn hold(&mut self, id: TaskId) {
        if let Some(task) = self.background.iter_mut().find(|task| task.id == id) {
            task.held = true;
        }
    }

    /// Lets the status bar show the task `id` that [`TaskList::hold`] kept out, from the
    /// time that it was started with.
    pub(super) fn show(&mut self, id: TaskId) {
        if let Some(task) = self.background.iter_mut().find(|task| task.id == id) {
            task.held = false;
        }
    }

    /// Changes the stage, what it works on and the units of the task `id`; `None` keeps
    /// what it had.
    pub(super) fn report(
        &mut self,
        id: TaskId,
        stage: Option<&str>,
        detail: Option<&str>,
        units: Option<Units>,
    ) {
        let Some(task) = self.get_mut(id) else {
            return;
        };
        if let Some(stage) = stage {
            stage.clone_into(&mut task.stage);
        }
        if let Some(detail) = detail {
            task.detail = Some(detail.to_owned());
        }
        if units.is_some() {
            task.units = units;
        }
    }

    /// Sets the share of the task `id` apart from its units.
    pub(super) fn share(&mut self, id: TaskId, share: Share) {
        if let Some(task) = self.get_mut(id) {
            task.share = Some(share);
        }
    }

    /// Whether the task `id` is in the list.
    pub(super) fn contains(&self, id: TaskId) -> bool {
        self.background.iter().any(|task| task.id == id)
    }

    fn get_mut(&mut self, id: TaskId) -> Option<&mut BackgroundTask> {
        self.background.iter_mut().find(|task| task.id == id)
    }

    /// Takes the task `id` out of the list.
    pub(super) fn remove(&mut self, id: TaskId) {
        self.take(id);
    }

    fn take(&mut self, id: TaskId) -> Option<BackgroundTask> {
        let index = self.background.iter().position(|task| task.id == id)?;
        Some(self.background.remove(index))
    }
}

impl EditorSession {
    /// The tasks that run: the task of the program of the game first, when one runs, then
    /// the work in the background in the order in which it started.
    #[must_use]
    pub fn tasks(&self) -> Vec<TaskStatus> {
        let now = Instant::now();
        let game = self.task.as_ref().map(|task| {
            let progress = task.progress(now);
            TaskStatus {
                id: task.id,
                name: progress.task.name().to_owned(),
                stage: progress.stage_text().to_owned(),
                detail: progress.detail_text(),
                units: progress.units,
                share: None,
                elapsed: progress.elapsed,
                cancellable: true,
            }
        });
        let background = self.task_list.background.iter();
        let shown = background.filter(|task| !task.held && task.shown_from <= now);
        game.into_iter()
            .chain(shown.map(|task| task.status(now)))
            .collect()
    }

    /// Starts reporting work in the background named `name` ("Thumbnails"), at `stage`
    /// ("Drawing the pictures of the assets"). It is in [`EditorSession::tasks`] until
    /// [`EditorSession::end_background_task`] or [`EditorSession::cancel`]; the part that
    /// does the work asks [`EditorSession::task_runs`] whether to go on.
    pub fn start_background_task(
        &mut self,
        name: impl Into<String>,
        stage: impl Into<String>,
        cancellable: bool,
    ) -> TaskId {
        let (name, stage) = (name.into(), stage.into());
        self.task_list
            .start(&name, &stage, cancellable, Duration::ZERO)
    }

    /// Says how far the work in the background `id` is: its stage, when it changed, and its
    /// units. Does nothing for a task that does not run.
    pub fn update_background_task(
        &mut self,
        id: TaskId,
        stage: Option<&str>,
        units: Option<Units>,
    ) {
        let Some(task) = self.task_list.get_mut(id) else {
            return;
        };
        if let Some(stage) = stage {
            stage.clone_into(&mut task.stage);
        }
        task.units = units;
    }

    /// Says what the work in the background `id` works on now, or that it works on nothing
    /// that it names (REQ-EDITOR-284), and its share apart from its units, when it has one.
    /// Does nothing for a task that does not run.
    pub fn report_background_detail(
        &mut self,
        id: TaskId,
        detail: Option<&str>,
        share: Option<Share>,
    ) {
        let Some(task) = self.task_list.get_mut(id) else {
            return;
        };
        task.detail = detail.map(str::to_owned);
        task.share = share;
    }

    /// Ends the work in the background `id`: it leaves the list.
    pub fn end_background_task(&mut self, id: TaskId) {
        self.task_list.remove(id);
    }

    /// Whether the task `id` runs: it was started and has neither ended nor been cancelled.
    #[must_use]
    pub fn task_runs(&self, id: TaskId) -> bool {
        self.task.as_ref().is_some_and(|task| task.id == id) || self.task_list.contains(id)
    }

    /// Cancels the task `id`, when it runs and can be cancelled: the task of the program of
    /// the game as [`EditorSession::cancel_task`] does; work in the background leaves the
    /// list, and a toast says that it was cancelled. Returns whether it was cancelled.
    pub fn cancel(&mut self, id: TaskId) -> bool {
        if self.task.as_ref().is_some_and(|task| task.id == id) {
            return self.cancel_task();
        }
        let cancellable = self
            .task_list
            .get_mut(id)
            .is_some_and(|task| task.cancellable);
        if !cancellable {
            return false;
        }
        let Some(task) = self.task_list.take(id) else {
            return false;
        };
        let elapsed = task.started.elapsed();
        let line = format!("Stopped after {}", clock(elapsed));
        let title = format!("{} cancelled", task.name);
        self.post_toast(Toast::new(ToastLevel::Info, title, line));
        true
    }
}

/// A time as a clock shows it: `0:07`, `12:40`, `1:02:03`.
#[must_use]
pub(crate) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Stage, Task};

    #[test]
    fn req_editor_085_the_stage_and_what_compiles_read_as_text() {
        let mut progress = Progress {
            task: Task::Play,
            stage: Stage::Compiling,
            elapsed: Duration::ZERO,
            units: None,
            compiling: ["a", "b", "c", "d"].map(str::to_owned).to_vec(),
            waiting: false,
        };
        assert_eq!(progress.detail_text().as_deref(), Some("a, b and 2 more"));
        assert_eq!(progress.stage_text(), "Compiling the game");
        progress.waiting = true;
        assert_eq!(progress.stage_text(), "Waiting for another build to finish");
        progress.compiling.clear();
        assert_eq!(progress.detail_text(), None);
    }

    #[test]
    fn req_editor_084_the_time_reads_as_a_clock() {
        assert_eq!(clock(Duration::from_millis(7_400)), "0:07");
        assert_eq!(clock(Duration::from_secs(12 * 60 + 40)), "12:40");
        assert_eq!(clock(Duration::from_secs(3723)), "1:02:03");
    }

    fn session() -> EditorSession {
        let dir = std::env::temp_dir().join("vibe-editor-tasks-test-preferences.json");
        EditorSession::with_preferences_path(dir)
    }

    #[test]
    fn req_editor_150_background_work_is_listed_until_it_ends() {
        let mut session = session();
        assert!(session.tasks().is_empty());
        let first = session.start_background_task("Thumbnails", "Drawing pictures", false);
        let second = session.start_background_task("Import", "Copying files", true);
        assert_ne!(first, second);
        let units = Units {
            done: 3,
            planned: 8,
        };
        session.update_background_task(first, None, Some(units));
        let tasks = session.tasks();
        let names: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
        assert_eq!(names, ["Thumbnails", "Import"], "in the order they started");
        assert_eq!(tasks[0].units, Some(units));
        assert_eq!(tasks[0].stage, "Drawing pictures");
        assert!(!tasks[0].cancellable && tasks[1].cancellable);

        session.end_background_task(first);
        assert!(!session.task_runs(first));
        assert_eq!(session.tasks().len(), 1);
    }

    #[test]
    fn req_editor_151_cancel_stops_only_work_that_can_be_cancelled() {
        let mut session = session();
        let fixed = session.start_background_task("Thumbnails", "Drawing pictures", false);
        let open = session.start_background_task("Import", "Copying files", true);
        assert!(!session.cancel(fixed), "it cannot be cancelled");
        assert!(session.task_runs(fixed));
        assert!(session.cancel(open));
        assert!(
            !session.task_runs(open),
            "the owner sees that it should stop"
        );
        let toast = session.toasts().last().expect("a toast");
        assert_eq!(toast.toast.title, "Import cancelled");
        assert_eq!(toast.toast.level, ToastLevel::Info);
    }

    #[test]
    fn req_editor_190_the_sessions_own_work_shows_after_the_quiet_time() {
        let mut session = session();
        let id = session
            .task_list
            .start("Import", "Counting the files", true, QUIET_TIME);
        session
            .task_list
            .report(id, Some("Copying the files"), Some("rock.png"), None);
        assert!(session.tasks().is_empty(), "not shown at once");
        assert!(session.task_runs(id));
        session.task_list.background[0].shown_from = Instant::now();
        let tasks = session.tasks();
        assert_eq!(tasks[0].stage, "Copying the files");
        assert_eq!(tasks[0].detail.as_deref(), Some("rock.png"));
        assert!(
            session.cancel(id),
            "it can be cancelled once shown or before"
        );
    }
}
