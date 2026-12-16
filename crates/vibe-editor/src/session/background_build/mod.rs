//! The build in the background (REQ-EDITOR-257 to REQ-EDITOR-260, ADR-0076 decision 4.3,
//! ADR-0114): the editor watches the sources of the game and runs Play's `cargo build` a
//! second after it starts to watch them (REQ-EDITOR-274) and a second after the last change,
//! at a low priority, so that Play finds the program built.
//!
//! A thread looks at the sources (`watch.rs`); the session starts and stops the build, from
//! [`EditorSession::update_game`]. The build is listed in the status bar, says nothing when
//! it went well and posts one toast when it failed. Play takes a build that runs over
//! instead of starting a second Cargo; Play and Build stop it when they start a program of
//! their own, and it waits while a program of the game runs.

mod finish;
mod run;
mod sources;
mod watch;

// The watch of the project's content looks at files as the watch of the sources does.
pub(super) use sources::{changed_files, Snapshot};
pub(super) use watch::LOOK_INTERVAL;

use std::sync::Arc;
use std::time::{Duration, Instant};

use vibe_assets::project::GameProgram;
use vibe_engine::REPORT_SHOWN;
use vibe_scene::COMPONENT_TYPES_FILE;

use crate::game_process::{GameLine, GameProcess};
use crate::project_build::{build_folder, cargo_build_command, Profile};

use super::tasks::QUIET_TIME;
use super::toasts::ToastId;
use super::{EditorSession, NoticeLevel};

use run::{low_priority, BackgroundRun, RunKind};
use watch::{SourceWatch, WatchEvent, WatchedGame};

/// How long the sources must stay as they are before the build starts.
pub const BUILD_QUIET_TIME: Duration = Duration::from_secs(1);

/// The name of the build in the status bar.
pub const BACKGROUND_BUILD: &str = "Background Build";

/// How often the interface looks at the build while it runs or is about to start.
const RUN_WATCH: Duration = Duration::from_millis(100);

/// Wakes the editor's window from another thread, so that it draws a frame.
pub type BuildWaker = Arc<dyn Fn() + Send + Sync>;

/// The state of the build in the background.
#[derive(Default)]
pub(super) struct BackgroundBuild {
    /// Wakes the window when the watch saw a change.
    waker: Option<BuildWaker>,
    /// What is watched, and the thread that watches it.
    watch: Option<(WatchedGame, SourceWatch)>,
    /// How many files the watch looks at, once it has looked.
    files: Option<usize>,
    /// When the build is due: a second after the watch first looked, or after the last
    /// change that no build has taken yet.
    due: Option<Instant>,
    run: Option<BackgroundRun>,
    /// The toast of the last build that failed, while it is the newest word on the build.
    failure_toast: Option<ToastId>,
    /// The reason why Cargo could not describe the sources, once it was said.
    told: Option<String>,
    /// The watch started again only to take the waker: its first look makes no build due,
    /// as the watch before it did.
    rewatched: bool,
}

impl EditorSession {
    /// Whether the editor builds the game in the background when its sources change
    /// (REQ-EDITOR-260). On by default.
    #[must_use]
    pub fn builds_in_background(&self) -> bool {
        self.preferences.play.build_in_background
    }

    /// Turns the build in the background on or off, and saves the preferences. Off stops a
    /// build that runs and the watch of the sources.
    pub fn set_build_in_background(&mut self, on: bool) {
        self.preferences.play.build_in_background = on;
        if let Err(error) = self.save_preferences() {
            log::warn!("The preferences are not saved: {error}");
        }
        self.follow_watched_game();
    }

    /// Gives the build in the background a way to wake the window when the watch saw a
    /// change, so that an editor in which nothing happens draws no frames. Without it, a
    /// change is taken up with the next frame that something else asks for.
    pub fn set_background_build_waker(&mut self, waker: BuildWaker) {
        let build = &mut self.background_build;
        build.waker = Some(waker);
        // A watch that started without it starts again with it, and builds nothing more
        // than the watch before it did.
        let looked = build.files.is_some();
        // A build that runs is stopped with the watch, and is due again.
        let due = build.due.or(build.run.as_ref().map(|_| Instant::now()));
        build.watch = None;
        self.follow_watched_game();
        if looked {
            self.background_build.rewatched = true;
            self.background_build.due = due;
        }
    }

    /// How many files of the game the build in the background watches, once it has looked
    /// at them; `None` while it does not watch.
    #[must_use]
    pub fn background_build_watches(&self) -> Option<usize> {
        self.background_build.watch.as_ref()?;
        self.background_build.files
    }

    /// Whether a build in the background runs.
    #[must_use]
    pub fn background_build_runs(&self) -> bool {
        self.background_build.run.is_some()
    }

    /// When the interface should look at the build in the background again: soon while a
    /// build runs, to show its progress, and when a build is due and may start. `None`
    /// while nothing happens: the watch wakes the window when it sees a change
    /// ([`EditorSession::set_background_build_waker`]).
    #[must_use]
    pub fn background_build_wake(&self) -> Option<Duration> {
        let build = &self.background_build;
        build.watch.as_ref()?;
        if build.run.is_some() {
            return Some(RUN_WATCH);
        }
        if self.game.is_some() || !self.play_state.is_editing() {
            // The build waits for the program of the game, whose end is a frame anyway.
            return None;
        }
        let wait = build.due?.saturating_duration_since(Instant::now());
        Some(wait.clamp(Duration::from_millis(10), BUILD_QUIET_TIME))
    }

    /// Follows the sources and the build in the background: starts or ends the watch when
    /// the project or the setting changed, takes what the watch saw, reads the build, and
    /// starts it when it is due and no program of the game runs.
    pub(super) fn update_background_build(&mut self) {
        self.follow_watched_game();
        self.take_watch_events();
        self.read_background_run();
        let due = self.background_build.due;
        let free = self.game.is_none() && self.play_state.is_editing();
        if free && self.background_build.run.is_none() && due.is_some_and(|d| d <= Instant::now()) {
            self.background_build.due = None;
            self.start_background_run();
        }
    }

    /// The game that should be watched: the Cargo package of the open project, while the
    /// setting is on.
    fn game_to_watch(&self) -> Option<WatchedGame> {
        if !self.builds_in_background() {
            return None;
        }
        let project = self.project.as_ref()?;
        let root = std::path::absolute(&project.root).unwrap_or_else(|_| project.root.clone());
        let game = project.descriptor.game.as_ref()?;
        let Ok(GameProgram::Cargo {
            package,
            bin,
            manifest,
        }) = game.program_in(&root)
        else {
            return None;
        };
        let paths = &project.paths;
        let mut left_out = paths.content_dirs.clone();
        left_out.extend([paths.config_dir.clone(), paths.vibe_dir.clone()]);
        left_out.extend([build_folder(&root), root.join(COMPONENT_TYPES_FILE)]);
        left_out.push(project.file.clone());
        Some(WatchedGame {
            root,
            package,
            bin,
            manifest,
            arguments: game.arguments.clone(),
            left_out,
        })
    }

    /// Starts, changes or ends the watch, so that it watches [`Self::game_to_watch`]. A
    /// build that runs for another game, or with the setting off, is stopped.
    fn follow_watched_game(&mut self) {
        let wanted = self.game_to_watch();
        let current = self.background_build.watch.as_ref().map(|(game, _)| game);
        if current == wanted.as_ref() {
            return;
        }
        self.stop_background_run();
        let build = &mut self.background_build;
        build.watch = None;
        build.files = None;
        build.due = None;
        build.told = None;
        build.rewatched = false;
        let Some(game) = wanted else {
            return;
        };
        match SourceWatch::start(game.clone(), build.waker.clone()) {
            Ok(watch) => build.watch = Some((game, watch)),
            Err(error) => log::warn!("Cannot watch the sources of the game: {error}"),
        }
    }

    /// Takes what the watch saw: a change makes the build due a second later, and stops a
    /// build that runs, whose sources are no longer the newest.
    fn take_watch_events(&mut self) {
        let Some((_, watch)) = &self.background_build.watch else {
            return;
        };
        for event in watch.take() {
            match event {
                WatchEvent::Watching(files) => self.watch_looked(files),
                WatchEvent::Changed(at) => self.sources_changed(at),
                WatchEvent::Failed(reason) => self.tell_watch_failure(reason),
            }
        }
    }

    /// The watch looked at the `files` of the sources for the first time, as the project
    /// opened or the setting was turned on: the build is due a second later, so that a
    /// program that is missing or older than its sources is built before Play
    /// (REQ-EDITOR-274).
    fn watch_looked(&mut self, files: usize) {
        let build = &mut self.background_build;
        build.files = Some(files);
        build.told = None;
        if !std::mem::take(&mut build.rewatched) {
            build.due.get_or_insert(Instant::now() + BUILD_QUIET_TIME);
        }
    }

    /// The sources changed at `at`: the build is due a second later, and a build that runs
    /// is ended, as its sources are no longer the newest.
    fn sources_changed(&mut self, at: Instant) {
        self.background_build.due = Some(at + BUILD_QUIET_TIME);
        if self.background_build.run.is_some() {
            log::info!("The sources changed again: the build starts again");
            self.stop_background_run();
        }
    }

    /// Says once in the Console why the sources cannot be watched.
    fn tell_watch_failure(&mut self, reason: String) {
        if self.background_build.told.as_ref() == Some(&reason) {
            return;
        }
        let message = format!("The build in the background does not watch the game: {reason}");
        self.notify(NoticeLevel::Warn, message);
        self.background_build.told = Some(reason);
    }

    /// Starts Play's `cargo build` at a low priority, listed in the status bar.
    fn start_background_run(&mut self) {
        let Some((game, _)) = &self.background_build.watch else {
            return;
        };
        let mut command = cargo_build_command(
            &game.root,
            &game.package,
            game.bin.as_deref(),
            game.manifest.as_deref(),
            Profile::Dev,
        );
        command.env_remove(REPORT_SHOWN);
        log::info!("Building the game in the background");
        self.start_background_program(command, RunKind::Compile);
    }

    /// Starts `command` at a low priority for `kind`, listed in the status bar.
    fn start_background_program(&mut self, command: std::process::Command, kind: RunKind) {
        match GameProcess::start(low_priority(command)) {
            Ok(process) => {
                let stage = stage_text(&kind, false);
                let task = self
                    .task_list
                    .start(BACKGROUND_BUILD, stage, true, QUIET_TIME);
                if kind == RunKind::Compile {
                    // Shown once Cargo compiles a unit: a program that is up to date is only
                    // looked at (REQ-EDITOR-274).
                    self.task_list.hold(task);
                }
                self.background_build.run = Some(BackgroundRun::new(process, kind, task));
            }
            Err(error) => {
                let message = format!("Cannot build the game in the background: {error}");
                self.notify(NoticeLevel::Warn, message);
            }
        }
    }

    /// Reads the build that runs, shows its progress, and ends it when Cargo has ended or
    /// the user cancelled it.
    fn read_background_run(&mut self) {
        let Some(run) = self.background_build.run.as_mut() else {
            return;
        };
        if !self.task_list.contains(run.task) {
            // Cancelled in the status bar: the build waits for the next change.
            self.stop_background_run();
            return;
        }
        let reading = run.read().clone();
        let stage = stage_text(&run.kind, reading.waiting);
        let detail = compiling_text(&reading.compiling);
        let task = run.task;
        self.task_list
            .report(task, Some(stage), detail.as_deref(), reading.units);
        if reading.compiled {
            self.task_list.show(task);
        }
        let ended = match run.process.ended() {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => None,
            Ok(Some(status)) => Some(status.to_string()),
            Err(error) => Some(error.to_string()),
        };
        if let Some(mut run) = self.background_build.run.take() {
            run.read();
            self.task_list.remove(run.task);
            self.finish_background_run(run, ended);
        }
    }

    /// Ends the build that runs, if one does, and takes it out of the status bar.
    fn stop_background_run(&mut self) {
        let Some(mut run) = self.background_build.run.take() else {
            return;
        };
        self.task_list.remove(run.task);
        if let Err(error) = run.process.stop() {
            log::warn!("Cannot stop the build in the background: {error}");
        }
    }

    /// Hands the Cargo that runs to Play or to Update Game Components, which wait for it
    /// instead of starting a second Cargo: the program, and every line that it wrote so far.
    /// `None` when none runs, when the sources changed since it started, or when the build
    /// writes the component types, which Play then does itself.
    pub(super) fn take_background_build(&mut self) -> Option<(GameProcess, Vec<GameLine>)> {
        self.take_watch_events();
        let build = &mut self.background_build;
        let compiles = build
            .run
            .as_ref()
            .is_some_and(|r| r.kind == RunKind::Compile);
        if build.due.is_some() || !compiles {
            return None;
        }
        let run = build.run.take()?;
        self.task_list.remove(run.task);
        Some(run.into_parts())
    }

    /// Makes way for a program of the game that the session starts: a build that runs is
    /// stopped. `covers` says that the program is Play's own `cargo build`, which builds the
    /// sources as they are, so that no build is due afterwards; otherwise a build that was
    /// stopped is due again once the program ends.
    pub(super) fn yield_background_build(&mut self, covers: bool) {
        self.take_watch_events();
        let ran = self.background_build.run.is_some();
        self.stop_background_run();
        if covers {
            self.background_build.due = None;
        } else if ran {
            let due = self.background_build.due.unwrap_or_else(Instant::now);
            self.background_build.due = Some(due);
        }
    }
}

/// What a program of the build does, for the status bar.
fn stage_text(kind: &RunKind, waiting: bool) -> &'static str {
    match kind {
        RunKind::Compile if waiting => "Waiting for another build to finish",
        RunKind::Compile => "Compiling the game in the background",
        RunKind::Types { .. } => "Writing the component types in the background",
    }
}

/// What compiles, for the status bar: the first two units, with the number of the others.
fn compiling_text(names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let mut text = names.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 2 {
        text.push_str(&format!(" and {} more", names.len() - 2));
    }
    Some(text)
}
