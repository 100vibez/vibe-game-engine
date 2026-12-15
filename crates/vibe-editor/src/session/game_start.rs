//! How Play, and Update Game Components, start the program of the game (REQ-EDITOR-078,
//! REQ-EDITOR-081, REQ-EDITOR-230, ADR-0033): Cargo builds a package once, the editor starts
//! the program that Cargo says it built, first to write the component types when they are
//! not up to date, and then on the scene of Play.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use vibe_assets::project::{GameConfig, GameProgram};
use vibe_engine::{BUILD_PACKS, EDITOR_CHANNEL, REPORT_SHOWN, START_SCENE, WRITE_COMPONENT_TYPES};
use vibe_scene::COMPONENT_TYPES_FILE;

use crate::game_process::{program_command, GameLine, GameStream};
use crate::project_build::{
    cargo_build_command, give_shader_sources, program_of, shader_sources_of, take_cargo_messages,
    BuiltProgram, Profile,
};

use super::activity::{Outcome, Stage, Task};
use super::game::Purpose;
use super::types_record::{modified, types_up_to_date, TypesRecord, TYPES_RECORD_FILE};
use super::{EditorSession, NoticeLevel};

/// Cargo builds the package of the game for Play or for the component types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Compile {
    package: String,
    bin: Option<String>,
    /// The programs that Cargo said it built.
    pub(super) built: Vec<BuiltProgram>,
    /// The folder of the shaders of the renderer that Cargo built, when the game reads them
    /// from there (REQ-EDITOR-263).
    shaders: Option<PathBuf>,
    /// The scene to play once the program is built, for Play.
    then_play: Option<PathBuf>,
}

/// The program of the game runs to write the component types into `file`, which was last
/// changed at `before`; then the scene `then_play` is played, for Play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WriteTypes {
    program: PathBuf,
    file: PathBuf,
    before: Option<SystemTime>,
    then_play: Option<PathBuf>,
    /// The folder of the shaders for Play, as [`Compile`] found it.
    shaders: Option<PathBuf>,
}

impl Compile {
    /// Takes Cargo's messages out of `lines`: the programs that it built, and the folder of
    /// the shaders of its renderer. Gives the other lines.
    pub(super) fn take_messages(&mut self, lines: Vec<GameLine>) -> Vec<GameLine> {
        let mut messages = lines.iter().filter(|l| l.stream == GameStream::Output);
        if let Some(folder) = messages.find_map(|line| shader_sources_of(&line.text)) {
            self.shaders = Some(folder);
        }
        take_cargo_messages(&mut self.built, lines)
    }
}

impl EditorSession {
    /// Runs the program of the game to write the component types of the project
    /// ([`COMPONENT_TYPES_FILE`]), and reads them again when it ends well. A Cargo package is
    /// built first. The types are written also when they are up to date.
    ///
    /// Returns `true` when the work started. It does not while a program of the game runs or
    /// in play mode, or when the project names no program; each is a notice.
    /// [`EditorSession::stop`] ends it.
    pub fn write_component_types(&mut self) -> bool {
        if !self.play_state.is_editing() || self.game.is_some() {
            let message = "Cannot write the component types during Play or while the game runs";
            self.notify(NoticeLevel::Warn, message);
            return false;
        }
        self.begin_task(Task::ComponentTypes, Stage::Compiling);
        self.start_game_program(None)
    }

    /// Whether [`EditorSession::write_component_types`] can start now: while editing, when
    /// the project names a program and no program of the game runs.
    #[must_use]
    pub fn can_write_component_types(&self) -> bool {
        let named = self.project.as_ref();
        let named = named.is_some_and(|p| p.descriptor.game.is_some());
        named && self.play_state.is_editing() && self.game.is_none()
    }

    /// Starts the game for Play: writes the active scene, has Cargo build a package, writes
    /// the component types when they are not up to date, and starts the game on the scene.
    /// Returns `false` when play mode must not start: the scene could not be written or
    /// nothing could be started. A project that names no program, or no project, plays
    /// without a game, with a warning.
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
        self.start_game_program(Some(scene))
    }

    /// Has Cargo build the package that the project names, or goes on at once with the built
    /// program that it names. A build in the background that runs is waited for, instead of
    /// a second Cargo (REQ-EDITOR-258).
    fn start_game_program(&mut self, then_play: Option<PathBuf>) -> bool {
        let Some((root, game)) = self.game_section() else {
            self.fail_task("The project names no program of the game that can be run");
            return false;
        };
        let (package, bin, manifest) = match game.program_in(&root) {
            Ok(GameProgram::Built(program)) => {
                return self.program_ready(program, then_play, None);
            }
            Ok(GameProgram::Cargo {
                package,
                bin,
                manifest,
            }) => (package, bin, manifest),
            Err(error) => {
                let message = format!("Cannot run the game: {error}");
                self.notify(NoticeLevel::Error, message.clone());
                self.fail_task(message);
                return false;
            }
        };
        self.enter_stage(Stage::Compiling);
        let compile = Compile {
            package,
            bin,
            built: Vec::new(),
            shaders: None,
            then_play,
        };
        if let Some((process, lines)) = self.take_background_build() {
            let purpose = Purpose::Compile(Box::new(compile));
            self.adopt_run(process, lines, purpose);
            return true;
        }
        let mut command = cargo_build_command(
            &root,
            &compile.package,
            compile.bin.as_deref(),
            manifest.as_deref(),
            Profile::Dev,
        );
        command.env_remove(REPORT_SHOWN);
        self.start_run(
            command,
            Purpose::Compile(Box::new(compile)),
            "Building the game",
        )
    }

    /// After Cargo built the package: goes on with the program that it says it built.
    pub(super) fn finish_compile(&mut self, compile: Compile, failure: Option<String>) {
        let playing = compile.then_play.is_some();
        let built = program_of(&compile.built, &compile.package, compile.bin.as_deref());
        let reason = match (failure, built) {
            (None, Ok(program)) => {
                if !self.program_ready(program, compile.then_play, compile.shaders) && playing {
                    self.stop();
                }
                return;
            }
            (Some(failure), _) => format!("The game did not compile: Cargo ended with {failure}"),
            (None, Err(error)) => format!("Cannot run the game: {error}"),
        };
        self.notify(NoticeLevel::Error, format!("{reason}; see the lines above"));
        self.fail_task(reason);
        if playing {
            self.stop();
        }
    }

    /// Goes on with `program`, built: writes the component types, unless Play finds them up
    /// to date, and plays `then_play`, with the shaders of `shaders` (REQ-EDITOR-263).
    fn program_ready(
        &mut self,
        program: PathBuf,
        then_play: Option<PathBuf>,
        shaders: Option<PathBuf>,
    ) -> bool {
        let Some((root, _)) = self.game_section() else {
            return false;
        };
        let file = root.join(COMPONENT_TYPES_FILE);
        let Some(scene) = then_play else {
            return self.start_types_run(program, file, None, None);
        };
        let record = self.types_record_file();
        if !record.is_some_and(|record| types_up_to_date(&record, &program, &file)) {
            return self.start_types_run(program, file, Some(scene), shaders);
        }
        let message = "The component types are up to date: the program did not change since \
                       it wrote them";
        self.notify(NoticeLevel::Info, message);
        self.start_play_run(&program, &scene, shaders.as_deref())
    }

    /// Runs `program` with [`WRITE_COMPONENT_TYPES`] set to `file`; then plays `then_play`,
    /// when it is a scene, with the shaders of `shaders`.
    fn start_types_run(
        &mut self,
        program: PathBuf,
        file: PathBuf,
        then_play: Option<PathBuf>,
        shaders: Option<PathBuf>,
    ) -> bool {
        let Some(mut command) = self.program_command(&program) else {
            return false;
        };
        self.enter_stage(Stage::WritingTypes);
        command.env(WRITE_COMPONENT_TYPES, &file);
        command.env_remove(START_SCENE);
        command.env_remove(BUILD_PACKS);
        command.env_remove(REPORT_SHOWN);
        give_shader_sources(&mut command, None);
        let before = modified(&file);
        let types = WriteTypes {
            program,
            file,
            before,
            then_play,
            shaders,
        };
        let purpose = Purpose::Types(Box::new(types));
        self.start_run(command, purpose, "Writing the component types")
    }

    /// Runs `program` with [`START_SCENE`] set to `scene`, which Play wrote: for the
    /// Viewport, with the channel of [`EDITOR_CHANNEL`], or in a window of its own when the
    /// preferences said so when Play started (REQ-EDITOR-250). A scene that was changed
    /// since Play started, while the game was built, is written again first, so that the game
    /// starts with the changes (REQ-EDITOR-261). A game whose renderer Cargo built from
    /// `shaders` for development reads its shaders from there (REQ-EDITOR-263).
    fn start_play_run(&mut self, program: &Path, scene: &Path, shaders: Option<&Path>) -> bool {
        if self.changed_since_play() && self.write_play_scene().is_none() {
            return false;
        }
        let Some(mut command) = self.program_command(program) else {
            return false;
        };
        command.env(START_SCENE, scene);
        give_shader_sources(&mut command, shaders);
        command.env_remove(WRITE_COMPONENT_TYPES);
        command.env_remove(BUILD_PACKS);
        if !self.play_for_viewport() {
            command.env(REPORT_SHOWN, "1");
            command.env_remove(EDITOR_CHANNEL);
        } else {
            command.env_remove(REPORT_SHOWN);
            if !self.listen_for_viewport_game(&mut command) {
                return false;
            }
        }
        self.enter_stage(Stage::Starting);
        let started = self.start_run(command, Purpose::Play, "Starting the game");
        if !started {
            self.end_viewport_game();
        }
        started
    }

    /// The command that runs `program` for the open project, with the arguments of its
    /// section `[game]`. `None`, with a notice, without a project or a section.
    fn program_command(&mut self, program: &Path) -> Option<std::process::Command> {
        let Some((root, game)) = self.game_section() else {
            self.fail_task("The project names no program of the game that can be run");
            return None;
        };
        Some(program_command(&root, program, &game.arguments))
    }

    /// The folder of the open project, absolute, and its section `[game]`. A project without
    /// the section is a notice.
    fn game_section(&mut self) -> Option<(PathBuf, GameConfig)> {
        let project = self.project.as_ref();
        let found = project.and_then(|p| Some((p.root.clone(), p.descriptor.game.clone()?)));
        let Some((root, game)) = found else {
            let message = "The project names no program of the game ([game])";
            self.notify(NoticeLevel::Warn, message);
            return None;
        };
        Some((std::path::absolute(&root).unwrap_or(root), game))
    }

    /// The record of the program that wrote the component types, in the project's `.vibe/`.
    pub(super) fn types_record_file(&self) -> Option<PathBuf> {
        let vibe = &self.project.as_ref()?.paths.vibe_dir;
        let file = vibe.join(TYPES_RECORD_FILE);
        Some(std::path::absolute(&file).unwrap_or(file))
    }

    /// After the run that wrote the component types: reads them, keeps the record of the
    /// program that wrote them, and plays the scene of Play.
    pub(super) fn finish_types(&mut self, types: WriteTypes, failure: Option<String>) {
        let WriteTypes {
            program,
            file,
            before,
            then_play,
            shaders,
        } = types;
        if let Some(failure) = failure {
            let message = format!(
                "Cannot write the component types: the program of the game ended with \
                 {failure}; see the lines above"
            );
            self.notify(NoticeLevel::Error, message);
            self.fail_task(format!("The program of the game ended with {failure}"));
            if then_play.is_some() {
                self.stop();
            }
            return;
        }
        let written = self.report_types(&file, before);
        if written {
            self.keep_types_record(&program, &file);
        }
        let Some(scene) = then_play else {
            if written {
                let done = "Wrote the component types of the game".into();
                self.end_task(Outcome::Done(done));
            } else {
                self.fail_task("The program of the game ended without writing the types");
            }
            return;
        };
        let shaders = shaders.as_deref();
        if self.play_state.is_play_mode() && !self.start_play_run(&program, &scene, shaders) {
            self.stop();
        }
    }

    /// Keeps the record that `program` wrote the types in `file` as they are now. A record
    /// that cannot be written only means that the next Play writes the types again.
    pub(super) fn keep_types_record(&self, program: &Path, file: &Path) {
        let (Some(record), Some(kept)) =
            (self.types_record_file(), TypesRecord::now(program, file))
        else {
            return;
        };
        if let Err(error) = kept.write(&record) {
            log::warn!("Cannot write {}: {error}", record.display());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_263_play_keeps_the_shaders_of_the_renderer_that_cargo_built() {
        let renderer = serde_json::json!({
            "reason": "compiler-artifact",
            "package_id": "path+file:///work/crates/vibe-renderer#0.1.0",
            "manifest_path": "/work/crates/vibe-renderer/Cargo.toml",
            "target": { "kind": ["lib"], "name": "vibe_renderer" },
            "profile": { "debug_assertions": true },
            "fresh": true,
        });
        let game = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"one"},"executable":"/t/debug/one","fresh":true}"#;
        let lines = vec![
            GameLine::new(GameStream::Output, renderer.to_string()),
            GameLine::new(GameStream::Error, "   Compiling one v0.1.0"),
            GameLine::new(GameStream::Output, game),
        ];
        let mut compile = Compile {
            package: "one".to_owned(),
            bin: None,
            built: Vec::new(),
            shaders: None,
            then_play: None,
        };
        let shown = compile.take_messages(lines);
        assert_eq!(shown.len(), 1, "the messages of Cargo are not shown");
        let folder = PathBuf::from("/work/crates/vibe-renderer/src/shaders");
        assert_eq!(compile.shaders, Some(folder));
        assert_eq!(compile.built.len(), 1, "the program");
    }
}
