//! Build makes a folder that runs the game from packs, and Run starts it (REQ-EDITOR-082,
//! REQ-EDITOR-083, ADR-0034).
//!
//! A build is a row of steps, each a program of the game or work on files on a thread, as
//! for Play, so the editor goes on while they run and [`EditorSession::update_game`] moves
//! their output to the notices:
//!
//! 1. the build that is there is removed, and an empty folder is made in `.vibe/`;
//! 2. Cargo builds the program, when the project names a package;
//! 3. the program is copied into that folder;
//! 4. the copy writes the packs;
//! 5. the project file and the configuration are written, and the folder takes the place
//!    of `Build/`.
//!
//! What the build works on is read once, when it starts ([`BuildPlan`]), so that a project
//! opened in the meantime does not change it. A step that fails, and Stop, remove the folder
//! in `.vibe/`, so `Build/` is a whole build or not there.

use std::path::{Path, PathBuf};
use std::process::Command;

use vibe_assets::project::{GameConfig, GameProgram, Project, ProjectPacks};
use vibe_engine::{BUILD_PACKS, REPORT_SHOWN, START_SCENE, WRITE_COMPONENT_TYPES};

use crate::game_process::{game_command, GameLine, GameStream};
use crate::project_build::{
    build_folder, built_program, cargo_build_command, copy_program, is_inside, prepare_staging,
    program_of, staging_folder, swap_in, write_build_project, BuiltProgram,
};

use super::activity::{Outcome, Stage, Task};
use super::game::Purpose;
use super::{EditorSession, NoticeLevel};

/// What a build works on, read from the project when the build starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BuildPlan {
    /// The folder of the project, absolute.
    root: PathBuf,
    /// The project file.
    project_file: PathBuf,
    /// The folder of the configuration of the project.
    config: PathBuf,
    /// The section `[game]`.
    game: GameConfig,
    /// The folder of the build, `Build/`.
    build: PathBuf,
    /// The folder in `.vibe/` where the build is made.
    staging: PathBuf,
}

impl BuildPlan {
    /// Removes what the build made so far, after it failed or was stopped.
    fn abandon(&self) {
        if self.staging.exists() {
            if let Err(error) = std::fs::remove_dir_all(&self.staging) {
                log::warn!("Cannot remove {}: {error}", self.staging.display());
            }
        }
    }
}

/// Where the program of the build comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    /// A package that Cargo builds.
    Cargo {
        package: String,
        bin: Option<String>,
        manifest: Option<PathBuf>,
    },
    /// A built program.
    Built(PathBuf),
}

/// The step of a build that runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BuildStep {
    /// The build that is there is removed; then the program comes from `source`.
    Prepare { plan: BuildPlan, source: Source },
    /// Cargo builds the package; the programs that it said it built.
    Program {
        plan: BuildPlan,
        package: String,
        bin: Option<String>,
        built: Vec<BuiltProgram>,
    },
    /// The program is copied; the name of its file in the build.
    Copy { plan: BuildPlan, program: String },
    /// The copy of the program writes the packs.
    Packs { plan: BuildPlan, program: String },
    /// The project file and the configuration are written, and the build is put in place.
    Finish { plan: BuildPlan },
}

impl BuildStep {
    fn plan(&self) -> &BuildPlan {
        match self {
            Self::Prepare { plan, .. }
            | Self::Program { plan, .. }
            | Self::Copy { plan, .. }
            | Self::Packs { plan, .. }
            | Self::Finish { plan } => plan,
        }
    }

    /// Takes the messages of Cargo out of `lines`, and gives the lines that are shown.
    pub(super) fn take_messages(&mut self, lines: Vec<GameLine>) -> Vec<GameLine> {
        let Self::Program { built, .. } = self else {
            return lines;
        };
        let mut shown = Vec::with_capacity(lines.len());
        for line in lines {
            if line.stream == GameStream::Output && line.text.starts_with('{') {
                built.extend(built_program(&line.text));
            } else {
                shown.push(line);
            }
        }
        shown
    }

    /// Removes what the build made so far, after it was stopped. The work of the step has
    /// ended.
    pub(super) fn abandon(&self) {
        self.plan().abandon();
    }
}

impl EditorSession {
    /// The folder of the build of the open project, `Build` in its folder, absolute.
    #[must_use]
    pub fn build_folder(&self) -> Option<PathBuf> {
        let root = &self.project.as_ref()?.root;
        let root = std::path::absolute(root).unwrap_or_else(|_| root.clone());
        Some(build_folder(&root))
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

    /// Builds the project into [`EditorSession::build_folder`]: removes the build that is
    /// there, builds the program of the game with `cargo build --release` or takes the built
    /// program that the project names, copies it, runs the copy to write the packs, writes
    /// the project file of the build, and puts the build in place. Never waits:
    /// [`EditorSession::update_game`] goes on with each step, and says in a notice when the
    /// build is done or failed.
    ///
    /// Returns `true` when the build started. It does not in play mode, while a program of
    /// the game runs, or when the project names no program; each is a notice.
    pub fn build_project(&mut self) -> bool {
        let Some(plan) = self.build_plan() else {
            return false;
        };
        let message = format!("Building the project into {}", plan.build.display());
        self.notify(NoticeLevel::Info, message);
        self.begin_task(Task::Build, Stage::Preparing);
        let source = match plan.game.program_in(&plan.root) {
            Ok(GameProgram::Cargo {
                package,
                bin,
                manifest,
            }) => Source::Cargo {
                package,
                bin,
                manifest,
            },
            Ok(GameProgram::Built(program)) => Source::Built(program),
            Err(error) => return self.build_failed(&plan, &error.to_string()),
        };
        if let Source::Built(program) = &source {
            if is_inside(program, &plan.build) || is_inside(program, &plan.staging) {
                let reason = format!(
                    "the program {} is in the folder of the build; name one outside it",
                    program.display()
                );
                return self.build_failed(&plan, &reason);
            }
        }
        let (build, staging) = (plan.build.clone(), plan.staging.clone());
        let step = BuildStep::Prepare { plan, source };
        self.start_build_files(move || prepare_staging(&build, &staging), step)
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
        let build = Project::open(&folder).ok().filter(|b| b.packs().is_some());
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
                command.env(REPORT_SHOWN, "1");
                self.begin_task(Task::RunBuild, Stage::Starting);
                self.start_run(command, Purpose::RunBuild, "Running the build")
            }
            Err(error) => {
                self.notify(NoticeLevel::Error, format!("Cannot run the build: {error}"));
                false
            }
        }
    }

    /// Goes on with a build after the work of `step` ended, with `failure` when it did not
    /// end well.
    pub(super) fn finish_build_step(&mut self, step: BuildStep, failure: Option<String>) {
        if let Some(failure) = failure {
            let reason = match &step {
                BuildStep::Program { .. } => {
                    format!("Cargo ended with {failure}; see the lines above")
                }
                BuildStep::Packs { .. } => format!(
                    "the program of the game ended with {failure} while it wrote the packs; \
                     see the lines above"
                ),
                _ => failure,
            };
            self.build_failed(step.plan(), &reason);
            return;
        }
        match step {
            BuildStep::Prepare { plan, source } => self.start_program(plan, source),
            BuildStep::Program {
                plan,
                package,
                bin,
                built,
            } => match program_of(&built, &package, bin.as_deref()) {
                Ok(program) => self.start_copy(plan, &program),
                Err(error) => self.build_failed(&plan, &error),
            },
            BuildStep::Copy { plan, program } => self.start_packs(plan, program),
            BuildStep::Packs { plan, program } => self.start_finish(plan, program),
            BuildStep::Finish { plan } => {
                let message = format!("Built the project into {}", plan.build.display());
                self.notify(NoticeLevel::Info, message.clone());
                self.end_task(Outcome::Done(message));
                true
            }
        };
    }

    /// Reports the end of the game of the build.
    pub(super) fn finish_run_of_build(&mut self, failure: Option<String>) {
        self.end_start_of_game(failure.as_deref());
        match failure {
            None => self.notify(NoticeLevel::Info, "The build ended"),
            Some(failure) => {
                let message = format!("The build ended with {failure}");
                self.notify(NoticeLevel::Error, message);
            }
        }
    }

    /// What a build of the open project works on, when a build can start now. Otherwise a
    /// notice says why not.
    fn build_plan(&mut self) -> Option<BuildPlan> {
        let (root, game) = self.idle_game("build the project")?;
        let project = self.project.as_ref()?;
        let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.into());
        Some(BuildPlan {
            build: build_folder(&root),
            staging: staging_folder(&absolute(&project.paths.vibe_dir)),
            project_file: absolute(&project.file),
            config: absolute(&project.paths.config_dir),
            root,
            game,
        })
    }

    /// The folder of the project, absolute, and its section `[game]`, when a program of the
    /// game can be started now to `doing`. Otherwise a notice says why not.
    fn idle_game(&mut self, doing: &str) -> Option<(PathBuf, GameConfig)> {
        if !self.play_state.is_editing() || self.game.is_some() {
            let message = format!("Cannot {doing} during Play or while the game runs");
            self.notify(NoticeLevel::Warn, message);
            return None;
        }
        let project = self.project.as_ref();
        let found = project.and_then(|p| Some((p.root.clone(), p.descriptor.game.clone()?)));
        let Some((root, game)) = found else {
            let message =
                format!("Cannot {doing}: the project names no program of the game ([game])");
            self.notify(NoticeLevel::Warn, message);
            return None;
        };
        Some((std::path::absolute(&root).unwrap_or(root), game))
    }

    /// Step 2: Cargo builds the package, or the built program is copied.
    fn start_program(&mut self, plan: BuildPlan, source: Source) -> bool {
        let (package, bin, manifest) = match source {
            Source::Built(program) => return self.start_copy(plan, &program),
            Source::Cargo {
                package,
                bin,
                manifest,
            } => (package, bin, manifest),
        };
        let mut command =
            cargo_build_command(&plan.root, &package, bin.as_deref(), manifest.as_deref());
        command.env_remove(REPORT_SHOWN);
        self.enter_stage(Stage::Compiling);
        let step = BuildStep::Program {
            plan,
            package,
            bin,
            built: Vec::new(),
        };
        self.start_build_run(command, step, "Building the program")
    }

    /// Step 3: the program is copied into the folder of the build, on a thread.
    fn start_copy(&mut self, plan: BuildPlan, program: &Path) -> bool {
        let Some(name) = program.file_name() else {
            let reason = format!("the program {} has no name", program.display());
            return self.build_failed(&plan, &reason);
        };
        let name = name.to_string_lossy().into_owned();
        let (from, into) = (program.to_path_buf(), plan.staging.clone());
        let copy = move || {
            let copied = copy_program(&from, &into);
            copied
                .map(|_| ())
                .map_err(|e| format!("the program {} cannot be copied: {e}", from.display()))
        };
        let step = BuildStep::Copy {
            plan,
            program: name,
        };
        self.enter_stage(Stage::Copying);
        self.start_build_files(copy, step)
    }

    /// Step 4: the copy of the program writes the packs.
    fn start_packs(&mut self, plan: BuildPlan, program: String) -> bool {
        let copy = plan.staging.join(&program);
        let config = GameConfig {
            arguments: plan.game.arguments.clone(),
            ..GameConfig::built(copy.to_string_lossy())
        };
        let mut command = match game_command(&plan.root, &config) {
            Ok(command) => command,
            Err(error) => return self.build_failed(&plan, &error.to_string()),
        };
        command.env(BUILD_PACKS, &plan.staging);
        command.env_remove(START_SCENE);
        command.env_remove(WRITE_COMPONENT_TYPES);
        command.env_remove(REPORT_SHOWN);
        self.enter_stage(Stage::WritingPacks);
        let step = BuildStep::Packs { plan, program };
        self.start_build_run(command, step, "Writing the packs")
    }

    /// Step 5: the project file and the configuration are written, on a thread, and the
    /// build takes the place of `Build/`.
    fn start_finish(&mut self, plan: BuildPlan, program: String) -> bool {
        let at = plan.clone();
        let finish = move || {
            if !ProjectPacks::in_folder(&at.staging).exist() {
                let reason = "the program of the game ended without writing the packs: does \
                              it run Game::run?";
                return Err(reason.to_owned());
            }
            let (file, config, staging) = (&at.project_file, &at.config, &at.staging);
            write_build_project(file, config, staging, &program, &at.game)?;
            swap_in(staging, &at.build)
        };
        self.enter_stage(Stage::Finishing);
        self.start_build_files(finish, BuildStep::Finish { plan })
    }

    /// Starts a program for a step of the build; when it does not start, the build failed.
    fn start_build_run(&mut self, command: Command, step: BuildStep, doing: &str) -> bool {
        let plan = step.plan().clone();
        if self.start_run(command, Purpose::Build(Box::new(step)), doing) {
            return true;
        }
        self.build_failed(&plan, "the program did not start")
    }

    /// Starts work on files for a step of the build; when it does not start, the build
    /// failed.
    fn start_build_files(
        &mut self,
        work: impl FnOnce() -> Result<(), String> + Send + 'static,
        step: BuildStep,
    ) -> bool {
        let plan = step.plan().clone();
        if self.start_files(work, Purpose::Build(Box::new(step))) {
            return true;
        }
        self.build_failed(&plan, "the work on the files did not start")
    }

    /// Removes what the build made, and says why it failed. Returns `false`.
    fn build_failed(&mut self, plan: &BuildPlan, reason: &str) -> bool {
        plan.abandon();
        let message = format!("The build failed: {reason}");
        self.notify(NoticeLevel::Error, message.clone());
        self.fail_task(message);
        false
    }
}
