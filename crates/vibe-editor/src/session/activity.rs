//! What Play, Build and the other runs of the program of the game are doing until the game
//! runs or the work is done, and how the last of them ended, for the interface to show
//! (REQ-EDITOR-084 to REQ-EDITOR-087, ADR-0042). The task is the first of the list of the
//! status bar (`tasks.rs`), and its end is a toast (`task_toasts.rs`, ADR-0070).
//!
//! A task is what the user started: Play, Build, Run Build or Write Component Types. It
//! goes through stages, each the run of a program or work on files (`game.rs`, `build.rs`),
//! and reads the lines of the programs as they arrive: Cargo's progress line, its status
//! lines, the first error, and the line with which a game says that its window shows a
//! picture ([`SHOWN_LINE`]).

use std::time::{Duration, Instant};

use vibe_engine::SHOWN_LINE;

use crate::cargo_output::{
    cargo_progress, compiling_package, runs_program, waits_for_lock, ErrorWatch, FirstError,
};
use crate::game_process::{GameLine, GameStream, LineEnd};

use super::tasks::TaskId;
use super::{EditorSession, NoticeLevel};

/// What the user started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Play: the game is built and started on the open scene.
    Play,
    /// File > Write Component Types.
    ComponentTypes,
    /// File > Build.
    Build,
    /// File > Run Build.
    RunBuild,
}

impl Task {
    /// The name of the task, as its menu item or button says it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::ComponentTypes => "Write Component Types",
            Self::Build => "Build",
            Self::RunBuild => "Run Build",
        }
    }

    /// Whether the task ends when the window of the game shows its first picture.
    #[must_use]
    pub fn starts_a_game(self) -> bool {
        matches!(self, Self::Play | Self::RunBuild)
    }
}

/// A stage of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The folder of a build is made empty.
    Preparing,
    /// Cargo compiles the program of the game.
    Compiling,
    /// The program of the game writes its component types.
    WritingTypes,
    /// The program of the game starts and opens its window.
    Starting,
    /// The program is copied into the build.
    Copying,
    /// The program of the build writes the packs.
    WritingPacks,
    /// The project file of the build is written and the build is put in place.
    Finishing,
}

impl Stage {
    /// What the stage does, as a sentence without a full stop.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Preparing => "Preparing the build folder",
            Self::Compiling => "Compiling the game",
            Self::WritingTypes => "Writing the component types",
            Self::Starting => "Starting the game",
            Self::Copying => "Copying the program",
            Self::WritingPacks => "Writing the packs",
            Self::Finishing => "Writing the project file",
        }
    }
}

/// The units of a build that Cargo has done, of those that it planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Units {
    /// The units that are done.
    pub done: u32,
    /// The units of the build, done or not.
    pub planned: u32,
}

impl Units {
    /// The part that is done, from 0 to 1.
    #[must_use]
    pub fn fraction(self) -> f32 {
        if self.planned == 0 {
            return 0.0;
        }
        (self.done as f32 / self.planned as f32).clamp(0.0, 1.0)
    }
}

/// What a task that runs is doing now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// What the user started.
    pub task: Task,
    /// What it does now.
    pub stage: Stage,
    /// The time since the user started it.
    pub elapsed: Duration,
    /// The units of Cargo's progress line in this stage, once Cargo has written one.
    pub units: Option<Units>,
    /// What Cargo compiles now, as it names the units.
    pub compiling: Vec<String>,
    /// Whether Cargo waits for another Cargo that holds a lock.
    pub waiting: bool,
}

/// How a task ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The window of the game shows its first picture.
    Running,
    /// The work is done, or the game ended by itself before it showed a picture; the
    /// sentence says which.
    Done(String),
    /// The task failed: why, and the first error that the programs wrote, if any.
    Failed {
        /// Why, as a sentence.
        reason: String,
        /// The first error of the compiler, of Cargo or of the game.
        error: Option<FirstError>,
    },
    /// The user stopped it.
    Cancelled,
}

/// The end of the last task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskEnd {
    /// What the user had started.
    pub task: Task,
    /// How it ended.
    pub outcome: Outcome,
    /// How long it ran.
    pub elapsed: Duration,
    /// When it ended.
    pub at: Instant,
}

/// What a line of a program is to the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// A line for the Console.
    Console,
    /// A line that is read and not shown: Cargo's progress line, or text that a terminal
    /// would write over.
    Hidden,
    /// The game says that its window shows its first picture.
    GameShown,
}

/// A task that runs.
pub(super) struct Activity {
    /// Its id in the list of the status bar.
    pub(super) id: TaskId,
    task: Task,
    stage: Stage,
    started: Instant,
    units: Option<Units>,
    compiling: Vec<String>,
    waiting: bool,
    /// The stage that follows when Cargo says that it runs the program it built.
    after_cargo: Option<Stage>,
    errors: ErrorWatch,
}

impl Activity {
    fn new(id: TaskId, task: Task, stage: Stage) -> Self {
        Self {
            id,
            task,
            stage,
            started: Instant::now(),
            units: None,
            compiling: Vec::new(),
            waiting: false,
            after_cargo: None,
            errors: ErrorWatch::default(),
        }
    }

    /// Goes on with `stage`; Cargo's counts of the stage before are dropped.
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.units = None;
        self.compiling.clear();
        self.waiting = false;
        self.after_cargo = None;
    }

    /// Reads a line of the program that runs for the task, and says what it is.
    pub(super) fn read(&mut self, line: &GameLine) -> Seen {
        let kept = line.end == LineEnd::Newline;
        if line.stream == GameStream::Output {
            if kept && line.text.trim() == SHOWN_LINE {
                return Seen::GameShown;
            }
            // The game writes the line on a line of its own, after an end of line.
            if kept && line.text.trim().is_empty() && self.task.starts_a_game() {
                return Seen::Hidden;
            }
            return if kept { Seen::Console } else { Seen::Hidden };
        }
        if let Some(progress) = cargo_progress(&line.text) {
            self.units = Some(Units {
                done: progress.done,
                planned: progress.planned,
            });
            self.compiling = progress.compiling;
            self.waiting = false;
            return Seen::Hidden;
        }
        if !kept {
            return Seen::Hidden;
        }
        self.read_status(&line.text);
        self.errors.read(&line.text);
        Seen::Console
    }

    /// Reads a status line of Cargo.
    fn read_status(&mut self, text: &str) {
        if waits_for_lock(text) {
            self.waiting = true;
        } else if let Some(package) = compiling_package(text) {
            self.waiting = false;
            if self.units.is_none() {
                self.compiling = vec![package.to_owned()];
            }
        } else if runs_program(text) {
            if let Some(next) = self.after_cargo.take() {
                self.enter(next);
            }
        }
    }

    pub(super) fn progress(&self, now: Instant) -> Progress {
        Progress {
            task: self.task,
            stage: self.stage,
            elapsed: now.saturating_duration_since(self.started),
            units: self.units,
            compiling: self.compiling.clone(),
            waiting: self.waiting,
        }
    }

    fn end(self, outcome: Outcome) -> TaskEnd {
        let at = Instant::now();
        TaskEnd {
            task: self.task,
            outcome,
            elapsed: at.saturating_duration_since(self.started),
            at,
        }
    }
}

impl EditorSession {
    /// What the task that runs is doing now: Play until the window of the game shows a
    /// picture, Build until the build is in place, and so on. `None` when none runs.
    #[must_use]
    pub fn task_progress(&self) -> Option<Progress> {
        let task = self.task.as_ref()?;
        Some(task.progress(Instant::now()))
    }

    /// How the last task ended, until the start of the next task.
    #[must_use]
    pub fn task_end(&self) -> Option<&TaskEnd> {
        self.task_end.as_ref()
    }

    /// Whether Play, or Run Build, waits for the window of the game.
    #[must_use]
    pub fn game_starting(&self) -> bool {
        self.task
            .as_ref()
            .is_some_and(|task| task.task.starts_a_game())
    }

    /// Cancels the task that runs: ends its program and the programs that it started, as
    /// [`EditorSession::stop`] does. Returns whether a task ran.
    pub fn cancel_task(&mut self) -> bool {
        if self.task.is_none() {
            return false;
        }
        self.stop();
        true
    }

    /// Starts `task` at `stage`; the end of the task before is forgotten.
    pub(super) fn begin_task(&mut self, task: Task, stage: Stage) {
        self.task_end = None;
        let id = self.task_list.next_id();
        self.task = Some(Activity::new(id, task, stage));
    }

    /// Goes on with `stage` in the task that runs.
    pub(super) fn enter_stage(&mut self, stage: Stage) {
        if let Some(task) = self.task.as_mut() {
            task.enter(stage);
        }
    }

    /// Goes on with `stage` in the task that runs; once Cargo says that it runs the program
    /// that it built, the task goes on with `after_cargo`.
    pub(super) fn enter_cargo_stage(&mut self, stage: Stage, after_cargo: Stage) {
        if let Some(task) = self.task.as_mut() {
            task.enter(stage);
            task.after_cargo = Some(after_cargo);
        }
    }

    /// The stage of the task that runs.
    pub(super) fn task_stage(&self) -> Option<Stage> {
        self.task.as_ref().map(|task| task.stage)
    }

    /// Ends the task that runs, if one does, with `outcome`.
    pub(super) fn end_task(&mut self, outcome: Outcome) {
        if let Some(task) = self.task.take() {
            let end = task.end(outcome);
            self.post_task_end_toast(&end);
            self.task_end = Some(end);
        }
    }

    /// Ends the task that runs, if one does, as failed for `reason`, with the first error
    /// that its programs wrote.
    pub(super) fn fail_task(&mut self, reason: impl Into<String>) {
        let error = self
            .task
            .as_ref()
            .and_then(|task| task.errors.first().cloned());
        let reason = reason.into();
        self.end_task(Outcome::Failed { reason, error });
    }

    /// Reads a line of a program for the task that runs, and says what it is. Without a
    /// task, the lines that a terminal keeps are for the Console.
    pub(super) fn read_task_line(&mut self, line: &GameLine) -> Seen {
        match self.task.as_mut() {
            Some(task) => task.read(line),
            None if line.end == LineEnd::Newline => Seen::Console,
            None => Seen::Hidden,
        }
    }

    /// The game said that its window shows its first picture: Play, or Run Build, is done.
    pub(super) fn game_shown(&mut self) {
        if !self.game_starting() {
            return;
        }
        self.end_task(Outcome::Running);
        self.notify(NoticeLevel::Info, "The game runs in its own window");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error_line(text: &str, end: LineEnd) -> GameLine {
        GameLine {
            stream: GameStream::Error,
            text: text.to_owned(),
            end,
        }
    }

    #[test]
    fn req_editor_085_the_units_come_from_cargo_progress_line() {
        let mut activity = Activity::new(TaskId::TEST, Task::Play, Stage::Compiling);
        activity.after_cargo = Some(Stage::WritingTypes);
        let compiling = error_line("   Compiling vibe-core v0.1.0", LineEnd::Newline);
        assert_eq!(activity.read(&compiling), Seen::Console);
        assert_eq!(activity.compiling, ["vibe-core"]);
        assert_eq!(activity.units, None);

        let line = "    Building [==>    ] 40/392: vibe-core, naga  ";
        assert_eq!(
            activity.read(&error_line(line, LineEnd::Open)),
            Seen::Hidden
        );
        assert_eq!(
            activity.read(&error_line(line, LineEnd::Return)),
            Seen::Hidden
        );
        let units = activity.units.expect("units");
        assert_eq!((units.done, units.planned), (40, 392));
        assert!((units.fraction() - 40.0 / 392.0).abs() < 1e-6);
        assert_eq!(activity.compiling, ["vibe-core", "naga"]);

        let running = error_line("     Running `target/debug/game`", LineEnd::Newline);
        assert_eq!(activity.read(&running), Seen::Console);
        assert_eq!(activity.stage, Stage::WritingTypes);
        assert_eq!(
            activity.units, None,
            "the counts belong to the stage before"
        );
    }

    #[test]
    fn req_editor_086_the_game_says_that_it_shows_a_picture() {
        let mut activity = Activity::new(TaskId::TEST, Task::Play, Stage::Starting);
        let shown = GameLine::new(GameStream::Output, SHOWN_LINE);
        assert_eq!(activity.read(&shown), Seen::GameShown);
        let other = GameLine::new(GameStream::Output, "hello");
        assert_eq!(activity.read(&other), Seen::Console);
        let open = GameLine {
            end: LineEnd::Open,
            ..other
        };
        assert_eq!(activity.read(&open), Seen::Hidden);
    }

    #[test]
    fn req_editor_085_a_lock_held_by_another_cargo_is_seen() {
        let mut activity = Activity::new(TaskId::TEST, Task::Build, Stage::Compiling);
        let line = "    Blocking waiting for file lock on build directory";
        activity.read(&error_line(line, LineEnd::Newline));
        assert!(activity.progress(Instant::now()).waiting);
        activity.read(&error_line("Building [> ] 1/9: a", LineEnd::Return));
        assert!(!activity.progress(Instant::now()).waiting);
    }

    #[test]
    fn req_editor_084_units_never_go_past_the_whole() {
        assert_eq!(
            Units {
                done: 12,
                planned: 10
            }
            .fraction(),
            1.0
        );
        assert_eq!(
            Units {
                done: 0,
                planned: 0
            }
            .fraction(),
            0.0
        );
    }
}
