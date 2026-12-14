//! Play runs the program of the game on the open scene, and the program writes the
//! component types (REQ-EDITOR-078 to REQ-EDITOR-081, ADR-0033).
//!
//! The program runs while the editor goes on: [`EditorSession::update_game`], called once
//! a frame, moves its output to the notices and goes on when it has ended.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use vibe_assets::project::GameProgram;
use vibe_engine::{BUILD_PACKS, REPORT_SHOWN, START_SCENE, WRITE_COMPONENT_TYPES};
use vibe_scene::COMPONENT_TYPES_FILE;

use crate::game_process::{game_command, GameLine, GameProcess};

use super::activity::{Outcome, Seen, Stage, Task};
use super::build::BuildStep;
use super::work::{FileWork, Work};
use super::{EditorSession, Notice, NoticeLevel};

/// The folder in the project's `.vibe/` folder into which Play writes the open scene.
pub const PLAY_FOLDER: &str = "Play";

/// The name of the file of a scene that has none yet, in [`PLAY_FOLDER`].
const UNTITLED_FILE: &str = "Untitled.vscene";

/// What a run of the program of the game is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Purpose {
    /// Writing the component types into `file`, which was last changed at `before`; then
    /// playing the scene file `then_play`, when Play asked for the types.
    Types {
        file: PathBuf,
        before: Option<SystemTime>,
        then_play: Option<PathBuf>,
    },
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

    /// Runs the program of the game to write the component types of the project
    /// ([`COMPONENT_TYPES_FILE`]), and reads them again when it ends well.
    ///
    /// Returns `true` when the program started. It does not while a program of the game
    /// runs or in play mode, or when the project names no program; each is a notice.
    /// [`EditorSession::stop`] ends it.
    pub fn write_component_types(&mut self) -> bool {
        if !self.play_state.is_editing() || self.game.is_some() {
            let message = "Cannot write the component types during Play or while the game runs";
            self.notify(NoticeLevel::Warn, message);
            return false;
        }
        self.begin_task(Task::ComponentTypes, Stage::Compiling);
        self.start_types_run(None)
    }

    /// Moves what the program of the game wrote to the notices, and, when it has ended,
    /// reports how and goes on: after the component types, it reads them and starts the
    /// game for Play; after the game, it leaves play mode. Never waits for the program.
    pub fn update_game(&mut self) {
        let Some(mut run) = self.game.take() else {
            return;
        };
        let lines = run.work.take_lines();
        let ended = run.work.ended();
        self.show_lines(&mut run.purpose, lines);
        let Some(result) = ended else {
            self.game = Some(run);
            return;
        };
        // What arrived after the wait for the output, when the program left it open.
        let last = run.work.take_lines();
        self.show_lines(&mut run.purpose, last);
        self.finish_run(run.purpose, result.err());
    }

    /// Reads the lines of a program for the task that runs, and moves those that a
    /// terminal keeps to the notices, apart from the messages of Cargo in a build.
    fn show_lines(&mut self, purpose: &mut Purpose, lines: Vec<GameLine>) {
        let mut kept = Vec::with_capacity(lines.len());
        for line in lines {
            match self.read_task_line(&line) {
                Seen::Console => kept.push(line),
                Seen::Hidden => {}
                Seen::GameShown => self.game_shown(),
            }
        }
        if let Purpose::Build(step) = purpose {
            kept = step.take_messages(kept);
        }
        self.notices.extend(kept.iter().map(game_line_notice));
    }

    /// Starts the game for Play: writes the active scene, then runs the program to write
    /// the component types, which starts the game when it ends well. Returns `false` when
    /// play mode must not start: the scene or the program failed. A project that names no
    /// program, or no project, plays without a game, with a warning.
    pub(super) fn start_game_for_play(&mut self) -> bool {
        let names_program = self
            .project
            .as_ref()
            .is_some_and(|p| p.descriptor.game.is_some());
        if !names_program {
            let message = "Play does not run the game: the project names no program ([game])";
            self.notify(NoticeLevel::Warn, message);
            return true;
        }
        let Some(scene) = self.write_play_scene() else {
            return false;
        };
        self.begin_task(Task::Play, Stage::Compiling);
        self.start_types_run(Some(scene))
    }

    /// Ends the program of the game, if one runs, and the programs that it started, and
    /// reports it.
    pub(super) fn stop_game(&mut self) {
        let Some(mut run) = self.game.take() else {
            return;
        };
        let lines = run.work.take_lines();
        self.show_lines(&mut run.purpose, lines);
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
    fn write_play_scene(&mut self) -> Option<PathBuf> {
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

    /// Runs the program with [`WRITE_COMPONENT_TYPES`] set to the file of the project;
    /// then plays `then_play`, when it is a scene.
    fn start_types_run(&mut self, then_play: Option<PathBuf>) -> bool {
        let Some((mut command, root)) = self.game_command() else {
            self.fail_task("The project names no program of the game that can be run");
            return false;
        };
        if self.game_is_cargo_package() {
            self.enter_cargo_stage(Stage::Compiling, Stage::WritingTypes);
        } else {
            self.enter_stage(Stage::WritingTypes);
        }
        let file = root.join(COMPONENT_TYPES_FILE);
        command.env(WRITE_COMPONENT_TYPES, &file);
        command.env_remove(START_SCENE);
        command.env_remove(BUILD_PACKS);
        command.env_remove(REPORT_SHOWN);
        let before = modified(&file);
        let purpose = Purpose::Types {
            file,
            before,
            then_play,
        };
        self.start_run(command, purpose, "Writing the component types")
    }

    /// Runs the program with [`START_SCENE`] set to `scene`, which Play wrote.
    fn start_play_run(&mut self, scene: &Path) -> bool {
        let Some((mut command, _)) = self.game_command() else {
            return false;
        };
        command.env(START_SCENE, scene);
        command.env(REPORT_SHOWN, "1");
        command.env_remove(WRITE_COMPONENT_TYPES);
        command.env_remove(BUILD_PACKS);
        self.enter_stage(Stage::Starting);
        self.start_run(command, Purpose::Play, "Starting the game")
    }

    /// Whether the project names a Cargo package as the program of its game, which Cargo
    /// builds before it runs it.
    fn game_is_cargo_package(&self) -> bool {
        let Some(project) = self.project.as_ref() else {
            return false;
        };
        let game = project.descriptor.game.as_ref();
        let program = game.and_then(|game| game.program_in(&project.root).ok());
        matches!(program, Some(GameProgram::Cargo { .. }))
    }

    /// The command of the program that the project names, and the folder of the project,
    /// made absolute. A project without a program, or with a section that names none, is
    /// a notice.
    fn game_command(&mut self) -> Option<(Command, PathBuf)> {
        let project = self.project.as_ref();
        let Some((root, game)) = project.and_then(|p| Some((&p.root, p.descriptor.game.as_ref()?)))
        else {
            let message = "The project names no program of the game ([game])";
            self.notify(NoticeLevel::Warn, message);
            return None;
        };
        let root = std::path::absolute(root).unwrap_or_else(|_| root.clone());
        match game_command(&root, game) {
            Ok(command) => Some((command, root)),
            Err(error) => {
                self.notify(NoticeLevel::Error, format!("Cannot run the game: {error}"));
                None
            }
        }
    }

    /// Starts `command` for `purpose`, with a notice that says what it does.
    pub(super) fn start_run(&mut self, command: Command, purpose: Purpose, doing: &str) -> bool {
        let program = command.get_program().to_string_lossy().into_owned();
        match GameProcess::start(command) {
            Ok(process) => {
                self.notify(NoticeLevel::Info, format!("{doing}: {program}"));
                let work = Work::Program(process);
                self.game = Some(GameRun { work, purpose });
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

    /// Runs `work` on files on a thread of its own for `purpose`, as a program of the game
    /// runs: [`EditorSession::update_game`] goes on when it is done. Returns whether the
    /// thread started; when it did not, the notice says why.
    pub(super) fn start_files(
        &mut self,
        work: impl FnOnce() -> Result<(), String> + Send + 'static,
        purpose: Purpose,
    ) -> bool {
        match FileWork::start("build files", work) {
            Ok(files) => {
                let work = Work::Files(files);
                self.game = Some(GameRun { work, purpose });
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
            Purpose::Types {
                file,
                before,
                then_play,
            } => self.finish_types(&file, before, then_play, failure),
            Purpose::Play => self.finish_play(failure),
            Purpose::Build(step) => self.finish_build_step(*step, failure),
            Purpose::RunBuild => self.finish_run_of_build(failure),
        }
    }

    /// After the run that wrote the component types: reads them, and plays `then_play`.
    fn finish_types(
        &mut self,
        file: &Path,
        before: Option<SystemTime>,
        then_play: Option<PathBuf>,
        failure: Option<String>,
    ) {
        if let Some(failure) = failure {
            let message = format!(
                "Cannot write the component types: the program of the game ended with \
                 {failure}. It may have failed to build; see the lines above"
            );
            self.notify(NoticeLevel::Error, message);
            let reason = if self.task_stage() == Some(Stage::Compiling) {
                format!("The game did not compile: Cargo ended with {failure}")
            } else {
                format!("The program of the game ended with {failure}")
            };
            self.fail_task(reason);
            if then_play.is_some() {
                self.stop();
            }
            return;
        }
        let written = self.report_types(file, before);
        let Some(scene) = then_play else {
            if written {
                self.end_task(Outcome::Done(
                    "Wrote the component types of the game".into(),
                ));
            } else {
                self.fail_task("The program of the game ended without writing the types");
            }
            return;
        };
        if self.play_state.is_play_mode() && !self.start_play_run(&scene) {
            self.stop();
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

    /// Reads the component types again after a program that ended well, and says whether
    /// it wrote `file`: whether the file exists and changed since `before`. Returns whether
    /// it did.
    fn report_types(&mut self, file: &Path, before: Option<SystemTime>) -> bool {
        let after = modified(file);
        if after.is_none() || after == before {
            let message = format!(
                "The program of the game ended without writing {}: does it run Game::run?",
                file.display()
            );
            self.notify(NoticeLevel::Warn, message);
            return false;
        }
        self.read_game_component_types();
        self.notify(NoticeLevel::Info, "Wrote the component types of the game");
        true
    }
}

/// When `file` was last changed, if it exists.
fn modified(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// The notice of a line of the program, after `game: `. A line that starts with `error` or
/// has `ERROR` is an error, one that starts with `warning` or has `WARN` a warning, as
/// Cargo and the log of the engine write them; any other line is information.
fn game_line_notice(line: &GameLine) -> Notice {
    let text = line.text.trim_start();
    let lower = text.to_ascii_lowercase();
    let level = if lower.starts_with("error") || text.contains("ERROR") {
        NoticeLevel::Error
    } else if lower.starts_with("warning") || text.contains("WARN") {
        NoticeLevel::Warn
    } else {
        NoticeLevel::Info
    };
    Notice {
        level,
        message: format!("game: {}", line.text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_process::GameStream;

    fn level_of(text: &str) -> NoticeLevel {
        let line = GameLine::new(GameStream::Error, text);
        game_line_notice(&line).level
    }

    #[test]
    fn req_editor_080_lines_have_the_level_that_their_words_give() {
        assert_eq!(
            level_of("error[E0425]: cannot find value"),
            NoticeLevel::Error
        );
        assert_eq!(
            level_of("[2026-12-13T10:00:00Z ERROR vibe] no scene"),
            NoticeLevel::Error
        );
        assert_eq!(level_of("warning: unused variable"), NoticeLevel::Warn);
        assert_eq!(
            level_of("[2026-12-13T10:00:00Z WARN vibe] slow"),
            NoticeLevel::Warn
        );
        assert_eq!(level_of("   Compiling vibe-demo v0.1.0"), NoticeLevel::Info);
        let line = GameLine::new(GameStream::Output, "hello");
        assert_eq!(game_line_notice(&line).message, "game: hello");
    }
}
