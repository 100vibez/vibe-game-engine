//! Play runs the program of the game on the open scene, and the program writes the
//! component types (REQ-EDITOR-078 to REQ-EDITOR-081, ADR-0033). How the program is built
//! and started is in `game_start.rs`.
//!
//! The program runs while the editor goes on: [`EditorSession::update_game`], called once
//! a frame, moves its output to the notices and goes on when it has ended.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::diagnostics::DiagnosticJoiner;
use crate::game_process::{GameLine, GameProcess, GameStream};
use crate::project_build::take_cargo_messages;

use super::activity::{Outcome, Seen};
use super::build::BuildStep;
use super::game_start::{Compile, WriteTypes};
use super::work::{FileWork, Work};

use super::game_notices::{error_entry_notice, game_line_notice};
use super::{EditorSession, NoticeLevel};

/// The folder in the project's `.vibe/` folder into which Play writes the open scene.
pub const PLAY_FOLDER: &str = "Play";

/// The name of the file of a scene that has none yet, in [`PLAY_FOLDER`].
const UNTITLED_FILE: &str = "Untitled.vscene";

/// What a run of the program of the game is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Purpose {
    /// Cargo builds the package of the game, for Play or for the component types.
    Compile(Box<Compile>),
    /// The program writes the component types; then Play plays its scene.
    Types(Box<WriteTypes>),
    /// Playing the scene that Play wrote.
    Play,
    /// A step of a build of the project (ADR-0034).
    Build(Box<BuildStep>),
    /// Running the game of the build.
    RunBuild,
}

/// A program of the game that the session started.
pub(super) struct GameRun {
    work: Work,
    purpose: Purpose,
    /// Joins the lines of each diagnostic of its error output into one notice.
    diagnostics: DiagnosticJoiner,
}

impl EditorSession {
    /// Whether a program of the game runs: for Play, or to write the component types.
    #[must_use]
    pub fn game_running(&self) -> bool {
        self.game.is_some()
    }

    /// The id of the process of the program of the game that runs, if one does.
    #[must_use]
    pub fn game_process_id(&self) -> Option<u32> {
        self.game.as_ref().and_then(|run| run.work.id())
    }

    /// The file into which Play writes the active scene: in [`PLAY_FOLDER`] of the
    /// project's `.vibe/` folder, with the name of the scene's file, or `Untitled.vscene`
    /// for a scene that has none. It is absolute, because the game runs in another folder.
    /// `None` without a project or an active scene.
    #[must_use]
    pub fn play_scene_file(&self) -> Option<PathBuf> {
        let project = self.project.as_ref()?;
        let scene = self.scenes.active_scene()?;
        let name = scene.path().and_then(Path::file_name);
        let name = name.map_or_else(|| UNTITLED_FILE.into(), ToOwned::to_owned);
        let file = project.paths.vibe_dir.join(PLAY_FOLDER).join(name);
        Some(std::path::absolute(&file).unwrap_or(file))
    }

    /// Moves what the program of the game wrote to the notices, and, when it has ended,
    /// reports how and goes on: after the component types, it reads them and starts the
    /// game for Play; after the game, it leaves play mode. Then follows the build in the
    /// background, which starts when the sources changed and no program of the game runs
    /// (REQ-EDITOR-257). Never waits for a program.
    pub fn update_game(&mut self) {
        self.update_game_run();
        self.update_background_build();
    }

    /// The part of [`EditorSession::update_game`] for the program of the game.
    fn update_game_run(&mut self) {
        self.update_viewport_game();
        let Some(mut run) = self.game.take() else {
            return;
        };
        let lines = run.work.take_lines();
        let ended = run.work.ended();
        // A diagnostic whose lines stopped coming is complete for now.
        let quiet = lines.is_empty();
        self.show_lines(&mut run, lines);
        let Some(result) = ended else {
            if quiet {
                self.flush_diagnostic(&mut run);
            }
            self.game = Some(run);
            return;
        };
        // What arrived after the wait for the output, when the program left it open.
        let last = run.work.take_lines();
        self.show_lines(&mut run, last);
        self.flush_diagnostic(&mut run);
        self.finish_run(run.purpose, result.err());
    }

    /// Reads the lines of a program for the task that runs, and moves those that a
    /// terminal keeps to the notices, apart from the messages of Cargo in a build. The
    /// lines of a diagnostic on the error output become one notice (REQ-EDITOR-089).
    pub(super) fn show_lines(&mut self, run: &mut GameRun, lines: Vec<GameLine>) {
        let mut kept = Vec::with_capacity(lines.len());
        for line in lines {
            match self.read_task_line(&line) {
                Seen::Console => kept.push(line),
                Seen::Hidden => {}
                Seen::GameShown => self.game_shown(),
            }
        }
        match &mut run.purpose {
            Purpose::Build(step) => kept = step.take_messages(kept),
            Purpose::Compile(compile) => kept = take_cargo_messages(&mut compile.built, kept),
            _ => {}
        }
        for line in kept {
            if line.stream == GameStream::Output {
                self.notices.push(game_line_notice(&line));
                continue;
            }
            let entries = run.diagnostics.push(&line.text);
            let notices = entries.into_iter().map(error_entry_notice);
            self.notices.extend(notices);
        }
    }

    /// Moves the diagnostic that is not yet complete to the notices.
    fn flush_diagnostic(&mut self, run: &mut GameRun) {
        if let Some(text) = run.diagnostics.flush() {
            self.notices.push(error_entry_notice(text));
        }
    }

    /// Ends the program of the game, if one runs, and the programs that it started, and
    /// reports it.
    pub(super) fn stop_game(&mut self) {
        let Some(mut run) = self.game.take() else {
            return;
        };
        let lines = run.work.take_lines();
        self.show_lines(&mut run, lines);
        self.flush_diagnostic(&mut run);
        self.end_task(Outcome::Cancelled);
        let stopped = run.work.stop();
        let what = match &run.purpose {
            Purpose::Build(step) => {
                step.abandon();
                "Stopped the build"
            }
            _ => "Stopped the game",
        };
        match stopped {
            Ok(()) => self.notify(NoticeLevel::Info, what),
            Err(error) => {
                let message = format!("Cannot stop the game: {error}");
                self.notify(NoticeLevel::Error, message);
            }
        }
    }

    /// Writes the active scene, as it is, into [`EditorSession::play_scene_file`], and
    /// gives that file.
    pub(super) fn write_play_scene(&mut self) -> Option<PathBuf> {
        let (Some(file), Some(scene)) = (self.play_scene_file(), self.active_document()) else {
            return None;
        };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .map_err(|error| error.to_string())
            .and_then(|()| scene.save(&file).map_err(|error| error.to_string()));
        if let Err(error) = written {
            let message = format!(
                "Cannot write the scene for Play to {}: {error}",
                file.display()
            );
            self.notify(NoticeLevel::Error, message);
            return None;
        }
        Some(file)
    }

    /// Starts `command` for `purpose`, with a notice that says what it does. A build in the
    /// background stops first (REQ-EDITOR-258).
    pub(super) fn start_run(&mut self, command: Command, purpose: Purpose, doing: &str) -> bool {
        self.yield_background_build(matches!(purpose, Purpose::Compile(_)));
        let program = command.get_program().to_string_lossy().into_owned();
        match GameProcess::start(command) {
            Ok(process) => {
                self.notify(NoticeLevel::Info, format!("{doing}: {program}"));
                let work = Work::Program(process);
                self.game = Some(GameRun {
                    work,
                    purpose,
                    diagnostics: DiagnosticJoiner::default(),
                });
                true
            }
            Err(error) => {
                let message = format!("Cannot start the program of the game {program}: {error}");
                self.notify(NoticeLevel::Error, message.clone());
                self.fail_task(message);
                false
            }
        }
    }

    /// Goes on with `process`, the build in the background, for `purpose`, as if the session
    /// had started it: the lines that it wrote so far are read first, so that the progress
    /// and the Console are as for a build of its own (REQ-EDITOR-258).
    pub(super) fn adopt_run(
        &mut self,
        process: GameProcess,
        lines: Vec<GameLine>,
        purpose: Purpose,
    ) {
        let message = "Play waits for the build in the background";
        self.notify(NoticeLevel::Info, message);
        let mut run = GameRun {
            work: Work::Program(process),
            purpose,
            diagnostics: DiagnosticJoiner::default(),
        };
        self.show_lines(&mut run, lines);
        self.game = Some(run);
    }

    /// Runs `work` on files on a thread of its own for `purpose`, as a program of the game
    /// runs: [`EditorSession::update_game`] goes on when it is done. Returns whether the
    /// thread started; when it did not, the notice says why.
    pub(super) fn start_files(
        &mut self,
        work: impl FnOnce() -> Result<(), String> + Send + 'static,
        purpose: Purpose,
    ) -> bool {
        self.yield_background_build(false);
        match FileWork::start("build files", work) {
            Ok(files) => {
                let work = Work::Files(files);
                self.game = Some(GameRun {
                    work,
                    purpose,
                    diagnostics: DiagnosticJoiner::default(),
                });
                true
            }
            Err(error) => {
                let message = format!("Cannot start the work on files: {error}");
                self.notify(NoticeLevel::Error, message);
                false
            }
        }
    }

    /// Reports the end of a run, and goes on with what comes after it.
    fn finish_run(&mut self, purpose: Purpose, failure: Option<String>) {
        match purpose {
            Purpose::Compile(compile) => self.finish_compile(*compile, failure),
            Purpose::Types(types) => self.finish_types(*types, failure),
            Purpose::Play => self.finish_play(failure),
            Purpose::Build(step) => self.finish_build_step(*step, failure),
            Purpose::RunBuild => self.finish_run_of_build(failure),
        }
    }

    /// After the run of Play: reports how the game ended, and leaves play mode.
    fn finish_play(&mut self, failure: Option<String>) {
        self.end_start_of_game(failure.as_deref());
        match failure {
            None => self.notify(NoticeLevel::Info, "The game ended"),
            Some(failure) => {
                let message = format!("The game ended with {failure}");
                self.notify(NoticeLevel::Error, message);
            }
        }
        self.stop();
    }

    /// Ends Play, or Run Build, whose game ended before its window showed a picture, with
    /// `failure` when it did not end well.
    pub(super) fn end_start_of_game(&mut self, failure: Option<&str>) {
        if !self.game_starting() {
            return;
        }
        match failure {
            Some(failure) => {
                let reason = format!("The game ended with {failure} before its window opened");
                self.fail_task(reason);
            }
            None => {
                let done = "The game ended before its window opened".to_owned();
                self.end_task(Outcome::Done(done));
            }
        }
    }
}
