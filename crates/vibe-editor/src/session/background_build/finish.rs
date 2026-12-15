//! What follows a program of the build in the background (REQ-EDITOR-257, REQ-EDITOR-259):
//! after Cargo, the program writes the component types when they are not up to date, so that
//! Play neither waits for them nor for the first start of a program that was just linked;
//! after a failure, one toast with the first error.

use std::path::Path;

use vibe_engine::{BUILD_PACKS, EDITOR_CHANNEL, REPORT_SHOWN, START_SCENE, WRITE_COMPONENT_TYPES};
use vibe_scene::COMPONENT_TYPES_FILE;

use crate::diagnostics::DiagnosticJoiner;
use crate::game_process::program_command;
use crate::project_build::program_of;

use super::super::game_notices::error_entry_notice;
use super::super::tasks::clock;
use super::super::toasts::{Toast, ToastLevel, ToastLink};
use super::super::types_record::{modified, types_up_to_date};
use super::super::EditorSession;
use super::run::{BackgroundRun, RunKind};
use super::BACKGROUND_BUILD;

impl EditorSession {
    /// Goes on after a program of the build ended: well, with `failure` `None`, or not.
    pub(super) fn finish_background_run(&mut self, run: BackgroundRun, failure: Option<String>) {
        if let Some(failure) = failure {
            self.background_failure(run, &failure);
            return;
        }
        match &run.kind {
            RunKind::Compile => self.after_background_compile(&run),
            RunKind::Types {
                program,
                file,
                before,
            } => {
                if modified(file) != *before {
                    self.keep_types_record(program, file);
                    self.read_game_component_types();
                }
                log::info!("Wrote the component types of the game in the background");
            }
        }
    }

    /// After Cargo built the game: the toast of a failure before closes, and the program
    /// writes the component types unless they are up to date.
    fn after_background_compile(&mut self, run: &BackgroundRun) {
        if let Some(old) = self.background_build.failure_toast.take() {
            self.close_toast(old);
        }
        log::info!(
            "Built the game in the background in {}",
            clock(run.started.elapsed())
        );
        let Some((game, _)) = &self.background_build.watch else {
            return;
        };
        let program = match program_of(&run.built_programs(), &game.package, game.bin.as_deref()) {
            Ok(program) => program,
            Err(error) => {
                log::warn!("The build in the background built no program to run: {error}");
                return;
            }
        };
        let file = game.root.join(COMPONENT_TYPES_FILE);
        let record = self.types_record_file();
        if record.is_some_and(|record| types_up_to_date(&record, &program, &file)) {
            return;
        }
        let mut command = program_command(&game.root, &program, &game.arguments);
        command.env(WRITE_COMPONENT_TYPES, &file);
        for name in [START_SCENE, BUILD_PACKS, REPORT_SHOWN, EDITOR_CHANNEL] {
            command.env_remove(name);
        }
        let before = modified(&file);
        let kind = RunKind::Types {
            program,
            file,
            before,
        };
        self.start_background_program(command, kind);
    }

    /// After a program of the build failed: its error output goes to the Console, and one
    /// toast says so with the first error. It takes the place of the toast of the failure
    /// before, so that edits that fail again and again do not pile toasts up.
    fn background_failure(&mut self, mut run: BackgroundRun, failure: &str) {
        if let Some(old) = self.background_build.failure_toast.take() {
            self.close_toast(old);
        }
        let mut joiner = DiagnosticJoiner::default();
        for line in run.console_lines() {
            let notices = joiner.push(&line.text).into_iter().map(error_entry_notice);
            self.notices.extend(notices);
        }
        if let Some(text) = joiner.flush() {
            self.notices.push(error_entry_notice(text));
        }
        let error = run.first_error().cloned();
        let reveal = error.as_ref().map(|error| format!("game: {}", error.line));
        let line = failure_line(&run.kind, failure);
        let title = format!("{BACKGROUND_BUILD} failed");
        let mut toast =
            Toast::new(ToastLevel::Error, title, line).with_link(ToastLink::Console(reveal));
        toast.error = error;
        let id = self.post_toast(toast);
        self.background_build.failure_toast = Some(id);
    }
}

/// The line of the toast of a program of the build that ended with `failure`.
fn failure_line(kind: &RunKind, failure: &str) -> String {
    match kind {
        RunKind::Compile => format!("The game does not build: Cargo ended with {failure}"),
        RunKind::Types { program, .. } => format!(
            "The game ended with {failure} while it wrote its component types ({})",
            Path::new(program)
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        ),
    }
}
