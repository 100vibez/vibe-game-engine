//! Build makes a folder that runs the game from packs, and Run starts it (REQ-EDITOR-082,
//! REQ-EDITOR-083, ADR-0034).
//!
//! A build is two runs of programs, each a [`GameProcess`](crate::game_process::GameProcess)
//! as for Play, so the editor goes on while they run and [`EditorSession::update_game`]
//! moves their output to the notices: Cargo builds the program, when the project names a
//! package, and then the copy of the program in the folder of the build writes the packs.

use std::path::{Path, PathBuf};

use vibe_assets::project::{GameConfig, GameProgram, Project, ProjectPacks};
use vibe_engine::{BUILD_PACKS, START_SCENE, WRITE_COMPONENT_TYPES};

use crate::game_process::{game_command, GameLine, GameStream};
use crate::project_build::{
    build_folder, built_program, cargo_build_command, copy_program, program_of,
    write_build_project, BuiltProgram,
};

use super::game::Purpose;
use super::{EditorSession, NoticeLevel};

/// The step of a build that a program of the session runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BuildStep {
    /// Cargo builds the package; the programs that it said it built.
    Program {
        package: String,
        bin: Option<String>,
        built: Vec<BuiltProgram>,
    },
    /// The copy of the program writes the packs. The name of its file in the build.
    Packs { program: String },
}

impl BuildStep {
    /// Takes the messages of Cargo out of `lines`, and gives the lines that are shown.
    pub(super) fn take_messages(&mut self, lines: Vec<GameLine>) -> Vec<GameLine> {
        let Self::Program { built, .. } = self else {
            return lines;
        };
        let mut shown = Vec::with_capacity(lines.len());
        for line in lines {
            let message = line.stream == GameStream::Output && line.text.starts_with('{');
            if !message {
                shown.push(line);
                continue;
            }
            built.extend(built_program(&line.text));
        }
        shown
    }
}

impl EditorSession {
    /// The folder of the build of the open project, `Build` in its folder, absolute.
    #[must_use]
    pub fn build_folder(&self) -> Option<PathBuf> {
        let root = &self.project.as_ref()?.root;
        Some(build_folder(
            &std::path::absolute(root).unwrap_or_else(|_| root.clone()),
        ))
    }

    /// Whether the folder of the build has a project file, so that Run has something to run.
    #[must_use]
    pub fn has_build(&self) -> bool {
        let file = self.project.as_ref().and_then(|p| p.file.file_name());
        let folder = self.build_folder();
        folder
            .zip(file)
            .is_some_and(|(folder, file)| folder.join(file).is_file())
    }

    /// Builds the project into [`EditorSession::build_folder`]: builds the program of the
    /// game with `cargo build --release`, or takes the built program that the project names,
    /// copies it into the folder, runs the copy to write the packs, and writes the project
    /// file of the build. Never waits: [`EditorSession::update_game`] goes on with each
    /// step, and says in a notice when the build is done or failed.
    ///
    /// Returns `true` when the build started. It does not in play mode, while a program of
    /// the game runs, or when the project names no program; each is a notice.
    pub fn build_project(&mut self) -> bool {
        let Some((root, game)) = self.idle_game("build the project") else {
            return false;
        };
        let folder = build_folder(&root);
        let message = format!("Building the project into {}", folder.display());
        self.notify(NoticeLevel::Info, message);
        match game.program_in(&root) {
            Ok(GameProgram::Cargo {
                package,
                bin,
                manifest,
            }) => {
                let command =
                    cargo_build_command(&root, &package, bin.as_deref(), manifest.as_deref());
                let step = BuildStep::Program {
                    package,
                    bin,
                    built: Vec::new(),
                };
                self.start_run(command, Purpose::Build(step), "Building the program")
            }
            Ok(GameProgram::Built(program)) => self.build_packs_with(&program),
            Err(error) => {
                self.build_failed(&error.to_string());
                false
            }
        }
    }

    /// Runs the game of the build in [`EditorSession::build_folder`]: the program that its
    /// project file names, on the folder of the build. Its output goes to the notices and
    /// Stop ends it, as for Play; play mode does not start.
    ///
    /// Returns `true` when the game started. It does not in play mode, while a program of the
    /// game runs, or when there is no build; each is a notice.
    pub fn run_build(&mut self) -> bool {
        if self.idle_game("run the build").is_none() {
            return false;
        }
        let Some(folder) = self.build_folder() else {
            return false;
        };
        let build = Project::open(&folder)
            .ok()
            .filter(|build| build.packs().is_some());
        let game = build
            .as_ref()
            .and_then(|b| Some((b, b.descriptor().game.clone()?)));
        let Some((build, game)) = game else {
            let message = format!(
                "There is no build in {}: build the project first",
                folder.display()
            );
            self.notify(NoticeLevel::Warn, message);
            return false;
        };
        match game_command(build.root(), &game) {
            Ok(mut command) => {
                command.env_remove(START_SCENE);
                command.env_remove(WRITE_COMPONENT_TYPES);
                command.env_remove(BUILD_PACKS);
                self.start_run(command, Purpose::RunBuild, "Running the build")
            }
            Err(error) => {
                self.notify(NoticeLevel::Error, format!("Cannot run the build: {error}"));
                false
            }
        }
    }

    /// Goes on with a build after the program of `step` ended, with `failure` when it did
    /// not end well.
    pub(super) fn finish_build_step(&mut self, step: BuildStep, failure: Option<String>) {
        match (step, failure) {
            (BuildStep::Program { .. }, Some(failure)) => {
                self.build_failed(&format!("Cargo ended with {failure}; see the lines above"));
            }
            (
                BuildStep::Program {
                    package,
                    bin,
                    built,
                },
                None,
            ) => match program_of(&built, &package, bin.as_deref()) {
                Ok(program) => {
                    self.build_packs_with(&program);
                }
                Err(error) => self.build_failed(&error),
            },
            (BuildStep::Packs { .. }, Some(failure)) => self.build_failed(&format!(
                "the program of the game ended with {failure} while it wrote the packs; see \
                 the lines above"
            )),
            (BuildStep::Packs { program }, None) => self.finish_build(&program),
        }
    }

    /// Reports the end of the game of the build.
    pub(super) fn finish_run_of_build(&mut self, failure: Option<String>) {
        match failure {
            None => self.notify(NoticeLevel::Info, "The build ended"),
            Some(failure) => {
                let message = format!("The build ended with {failure}");
                self.notify(NoticeLevel::Error, message);
            }
        }
    }

    /// The folder of the project, absolute, and its section `[game]`, when a program of the
    /// game can be started now to `doing`. Otherwise a notice says why not.
    fn idle_game(&mut self, doing: &str) -> Option<(PathBuf, GameConfig)> {
        if !self.play_state.is_editing() || self.game.is_some() {
            let message = format!("Cannot {doing} during Play or while the game runs");
            self.notify(NoticeLevel::Warn, message);
            return None;
        }
        let found = self.root_and_game();
        if found.is_none() {
            let message =
                format!("Cannot {doing}: the project names no program of the game ([game])");
            self.notify(NoticeLevel::Warn, message);
        }
        found
    }

    /// The folder of the project, absolute, and its section `[game]`.
    fn root_and_game(&self) -> Option<(PathBuf, GameConfig)> {
        let project = self.project.as_ref()?;
        let game = project.descriptor.game.clone()?;
        let root = &project.root;
        Some((
            std::path::absolute(root).unwrap_or_else(|_| root.clone()),
            game,
        ))
    }

    /// Copies `program` into the folder of the build and runs the copy to write the packs.
    fn build_packs_with(&mut self, program: &Path) -> bool {
        let Some((root, game)) = self.root_and_game() else {
            return false;
        };
        let folder = build_folder(&root);
        let copy = match copy_program(program, &folder) {
            Ok(copy) => copy,
            Err(error) => {
                let reason = format!(
                    "the program {} cannot be copied: {error}",
                    program.display()
                );
                self.build_failed(&reason);
                return false;
            }
        };
        let name = copy
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let config = GameConfig {
            arguments: game.arguments,
            ..GameConfig::built(copy.to_string_lossy())
        };
        let Ok(mut command) = game_command(&root, &config) else {
            return false;
        };
        command.env(BUILD_PACKS, &folder);
        command.env_remove(START_SCENE);
        command.env_remove(WRITE_COMPONENT_TYPES);
        let step = BuildStep::Packs { program: name };
        self.start_run(command, Purpose::Build(step), "Writing the packs")
    }

    /// Writes the project file of the build, which names `program`, and says that the build
    /// is done.
    fn finish_build(&mut self, program: &str) {
        let (Some(folder), Some(project)) = (self.build_folder(), self.project.as_ref()) else {
            return;
        };
        if !ProjectPacks::in_folder(&folder).exist() {
            let reason =
                "the program of the game ended without writing the packs: does it run Game::run?";
            self.build_failed(reason);
            return;
        }
        let game = project.descriptor.game.clone().unwrap_or_default();
        let config = &project.paths.config_dir;
        match write_build_project(&project.file, config, &folder, program, &game) {
            Ok(_) => {
                let message = format!("Built the project into {}", folder.display());
                self.notify(NoticeLevel::Info, message);
            }
            Err(error) => self.build_failed(&error),
        }
    }

    fn build_failed(&mut self, reason: &str) {
        self.notify(NoticeLevel::Error, format!("The build failed: {reason}"));
    }
}
