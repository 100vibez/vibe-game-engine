//! The programs of the build in the background (REQ-EDITOR-257, REQ-EDITOR-259, ADR-0114):
//! Play's `cargo build` and then the program of the game that writes the component types, at
//! a low priority, and what their lines say.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Instant, SystemTime};

use crate::cargo_output::{
    cargo_progress, compiles_a_unit, compiling_package, waits_for_lock, ErrorWatch,
};
use crate::game_process::{GameLine, GameProcess, GameStream, LineEnd};
use crate::project_build::{built_program, BuiltProgram};

use super::super::activity::Units;
use super::super::tasks::TaskId;

/// How much lower the build in the background runs on Unix, as `nice` counts: its default.
#[cfg(unix)]
const NICENESS: &str = "10";

/// `BELOW_NORMAL_PRIORITY_CLASS` of Windows, a flag of the creation of a process. The
/// programs that Cargo starts inherit it.
#[cfg(windows)]
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

/// `command` at a low priority, which the programs that it starts inherit: on Unix it is run
/// by `nice`, so that the editor needs no library for it; on Windows it is made with the
/// class below normal.
pub(crate) fn low_priority(command: Command) -> Command {
    #[cfg(unix)]
    {
        let mut nice = Command::new("nice");
        nice.args(["-n", NICENESS])
            .arg(command.get_program())
            .args(command.get_args());
        copy_environment(&command, &mut nice);
        nice
    }
    #[cfg(windows)]
    {
        let mut command = command;
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            BELOW_NORMAL_PRIORITY_CLASS,
        );
        command
    }
    #[cfg(not(any(unix, windows)))]
    {
        command
    }
}

/// Gives `to` the changes of the environment and the working folder of `from`.
#[cfg(unix)]
fn copy_environment(from: &Command, to: &mut Command) {
    for (name, value) in from.get_envs() {
        match value {
            Some(value) => to.env(name, value),
            None => to.env_remove(name),
        };
    }
    if let Some(folder) = from.get_current_dir() {
        to.current_dir(folder);
    }
}

/// What the status bar shows of the build, from its lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Reading {
    /// The units done of those planned, once Cargo has said.
    pub(crate) units: Option<Units>,
    /// What compiles now, as Cargo names the units.
    pub(crate) compiling: Vec<String>,
    /// Whether Cargo waits for another Cargo that holds a lock.
    pub(crate) waiting: bool,
    /// Whether Cargo said that a unit compiles, so the build is more than a look at a
    /// program that is up to date (REQ-EDITOR-274).
    pub(crate) compiled: bool,
}

/// What a program of the build in the background does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunKind {
    /// Cargo builds the package of the game.
    Compile,
    /// The program that Cargo built writes the component types into `file`, which was last
    /// changed at `before`.
    Types {
        program: PathBuf,
        file: PathBuf,
        before: Option<SystemTime>,
    },
}

/// A program of the build in the background that runs.
pub(crate) struct BackgroundRun {
    pub(crate) process: GameProcess,
    pub(crate) kind: RunKind,
    /// Its line in the status bar.
    pub(crate) task: TaskId,
    pub(crate) started: Instant,
    /// The lines that a terminal keeps, and Cargo's messages: for Play, when it waits for
    /// the build, and for the Console, when the build fails.
    lines: Vec<GameLine>,
    /// Cargo's last progress line.
    progress: Option<GameLine>,
    reading: Reading,
    errors: ErrorWatch,
}

impl BackgroundRun {
    pub(crate) fn new(process: GameProcess, kind: RunKind, task: TaskId) -> Self {
        Self {
            process,
            kind,
            task,
            started: Instant::now(),
            lines: Vec::new(),
            progress: None,
            reading: Reading::default(),
            errors: ErrorWatch::default(),
        }
    }

    /// Reads what Cargo wrote since the last call, and gives what the status bar shows.
    pub(crate) fn read(&mut self) -> &Reading {
        for line in self.process.take_lines() {
            self.read_line(line);
        }
        &self.reading
    }

    fn read_line(&mut self, line: GameLine) {
        let progress = (line.stream == GameStream::Error)
            .then(|| cargo_progress(&line.text))
            .flatten();
        if let Some(progress) = progress {
            self.reading.units = Some(Units {
                done: progress.done,
                planned: progress.planned,
            });
            self.reading.compiling = progress.compiling;
            self.reading.waiting = false;
            self.progress = Some(line);
            return;
        }
        if line.end != LineEnd::Newline {
            return;
        }
        self.reading.compiled |= compiles_a_unit(&line.text);
        if line.stream == GameStream::Error {
            self.read_status(&line.text);
        }
        self.lines.push(line);
    }

    /// Reads a line that Cargo, or the compiler, wrote on the error output.
    fn read_status(&mut self, text: &str) {
        self.errors.read(text);
        if waits_for_lock(text) {
            self.reading.waiting = true;
        } else if let Some(package) = compiling_package(text) {
            self.reading.waiting = false;
            if self.reading.units.is_none() {
                self.reading.compiling = vec![package.to_owned()];
            }
        }
    }

    /// The programs that Cargo said it built.
    pub(crate) fn built_programs(&self) -> Vec<BuiltProgram> {
        let messages = self.lines.iter().filter(|l| l.stream == GameStream::Output);
        messages
            .filter_map(|line| built_program(&line.text))
            .collect()
    }

    /// The first error that Cargo or the compiler wrote, if any.
    pub(crate) fn first_error(&self) -> Option<&crate::cargo_output::FirstError> {
        self.errors.first()
    }

    /// The lines for the Console: those of the error output, where Cargo and the compiler
    /// write; Cargo's messages on the standard output are not for people.
    pub(crate) fn console_lines(&mut self) -> Vec<GameLine> {
        let lines = std::mem::take(&mut self.lines);
        let errors = lines.into_iter().filter(|l| l.stream == GameStream::Error);
        errors.collect()
    }

    /// The program and every line that it wrote so far, Cargo's last progress line last,
    /// for Play to read as if it had started the program itself.
    pub(crate) fn into_parts(mut self) -> (GameProcess, Vec<GameLine>) {
        self.read();
        let mut lines = std::mem::take(&mut self.lines);
        lines.extend(self.progress.take());
        (self.process, lines)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn arguments(command: &Command) -> Vec<String> {
        let arguments = command.get_args();
        arguments
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn req_editor_257_the_build_runs_under_nice_with_the_command_of_play() {
        let mut command = Command::new("cargo");
        command
            .args(["build", "--package", "game"])
            .env("CARGO_TERM_PROGRESS_WHEN", "always")
            .env_remove("VIBE_REPORT_SHOWN")
            .current_dir("/games/one");
        let nice = low_priority(command);
        assert_eq!(nice.get_program(), "nice");
        assert_eq!(
            arguments(&nice),
            ["-n", "10", "cargo", "build", "--package", "game"]
        );
        let envs: Vec<_> = nice.get_envs().collect();
        assert!(envs.contains(&("CARGO_TERM_PROGRESS_WHEN".as_ref(), Some("always".as_ref()))));
        assert!(envs.contains(&("VIBE_REPORT_SHOWN".as_ref(), None)));
        assert_eq!(nice.get_current_dir(), Some("/games/one".as_ref()));
    }
}
