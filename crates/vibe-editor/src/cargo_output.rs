//! What the editor reads in the output of Cargo and of a game while Play and Build run
//! (REQ-EDITOR-085, REQ-EDITOR-087, ADR-0042): Cargo's progress line, the first error, and
//! the settings that make Cargo write its progress line into a pipe.
//!
//! Cargo draws its progress line only on a terminal, unless its setting `term.progress.when`
//! is `always`, which also needs `term.progress.width`. The line counts the units of the
//! build, as Cargo's own scheduler planned them: each library, program and build script
//! that it compiles, and each run of a build script. Cargo writes it over in place with a
//! carriage return, so it arrives as [`LineEnd::Return`](crate::game_process::LineEnd) or
//! [`LineEnd::Open`](crate::game_process::LineEnd).

use std::process::Command;

/// The width of Cargo's progress line, in characters: wide enough for the names of the
/// units that compile at once.
const PROGRESS_WIDTH: &str = "400";

/// Makes the Cargo that `command` runs write its progress line, also into a pipe.
pub fn show_cargo_progress(command: &mut Command) {
    command
        .env("CARGO_TERM_PROGRESS_WHEN", "always")
        .env("CARGO_TERM_PROGRESS_WIDTH", PROGRESS_WIDTH);
}

/// What Cargo's progress line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoProgress {
    /// The units that are done.
    pub done: u32,
    /// The units that the build has, done or not.
    pub planned: u32,
    /// The units that compile now, as Cargo names them.
    pub compiling: Vec<String>,
}

/// Reads Cargo's progress line, `Building [====>   ] 125/392: vibe-core, wgpu(build)`.
/// `None` for any other text.
#[must_use]
pub fn cargo_progress(text: &str) -> Option<CargoProgress> {
    let rest = text.trim_start().strip_prefix("Building [")?;
    let (_, counts) = rest.split_once(']')?;
    let (counts, names) = counts.split_once(':').unwrap_or((counts, ""));
    let (done, planned) = counts.trim().split_once('/')?;
    let compiling = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    Some(CargoProgress {
        done: done.trim().parse().ok()?,
        planned: planned.trim().parse().ok()?,
        compiling,
    })
}

/// The package that a status line of Cargo, `   Compiling vibe-core v0.1.0 (...)`, says
/// is compiling.
#[must_use]
pub fn compiling_package(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix("Compiling ")?;
    rest.split_whitespace().next()
}

/// Whether a line of Cargo says that a unit compiles: a status line `Compiling` on the error
/// output, or a message `compiler-artifact` with `"fresh": false` on the standard output. A
/// build that writes neither found everything up to date (REQ-EDITOR-274).
#[must_use]
pub fn compiles_a_unit(text: &str) -> bool {
    if compiling_package(text).is_some() {
        return true;
    }
    if !text.starts_with('{') {
        return false;
    }
    let Ok(message) = serde_json::from_str::<serde_json::Value>(text) else {
        return false;
    };
    let artifact = message.get("reason").and_then(|r| r.as_str()) == Some("compiler-artifact");
    artifact && message.get("fresh").and_then(serde_json::Value::as_bool) == Some(false)
}

/// Whether a status line of Cargo says that it waits for another Cargo, which holds the
/// lock of the build folder or of the package cache.
#[must_use]
pub fn waits_for_lock(text: &str) -> bool {
    text.trim_start()
        .starts_with("Blocking waiting for file lock")
}

/// The first error that a build or a game wrote: the line that says it, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstError {
    /// The line as it was written, as the Console shows it after `game: `.
    pub line: String,
    /// What went wrong: the line without its leading spaces, or the message of a panic.
    pub message: String,
    /// The file, line and column, when the error names them.
    pub location: Option<String>,
}

/// What the next line completes of the first error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaiting {
    Nothing,
    /// The `--> file:line:column` under an error of the compiler.
    Location,
    /// The message under `thread 'main' panicked at file:line:column:`.
    Message,
}

/// Finds the first error among the lines of the error output: an error of the compiler or
/// of Cargo (`error[E0425]: ...`, `error: ...`), or a panic of the game.
#[derive(Debug, Clone)]
pub struct ErrorWatch {
    first: Option<FirstError>,
    awaiting: Awaiting,
}

impl Default for ErrorWatch {
    fn default() -> Self {
        Self {
            first: None,
            awaiting: Awaiting::Nothing,
        }
    }
}

impl ErrorWatch {
    /// Reads the next line of the error output that a terminal keeps.
    pub fn read(&mut self, line: &str) {
        let text = line.trim_start();
        let awaiting = std::mem::replace(&mut self.awaiting, Awaiting::Nothing);
        if let Some(first) = self.first.as_mut() {
            match awaiting {
                Awaiting::Location => {
                    first.location = location_under(text).or(first.location.take());
                }
                Awaiting::Message => first.message = text.to_owned(),
                Awaiting::Nothing => {}
            }
            return;
        }
        if text.starts_with("error[") || text.starts_with("error:") {
            self.first = Some(FirstError {
                line: line.to_owned(),
                message: text.to_owned(),
                location: None,
            });
            self.awaiting = Awaiting::Location;
        } else if let Some(at) = panic_location(text) {
            self.first = Some(FirstError {
                line: line.to_owned(),
                message: "The game panicked".to_owned(),
                location: Some(at.to_owned()),
            });
            self.awaiting = Awaiting::Message;
        }
    }

    /// The first error, once one was read.
    #[must_use]
    pub fn first(&self) -> Option<&FirstError> {
        self.first.as_ref()
    }
}

/// The place in `--> src/main.rs:12:5`.
fn location_under(text: &str) -> Option<String> {
    let place = text.strip_prefix("--> ")?.trim();
    (!place.is_empty()).then(|| place.to_owned())
}

/// The place in `thread 'main' panicked at src/main.rs:12:5:`.
fn panic_location(text: &str) -> Option<&str> {
    let (_, at) = text.split_once("' panicked at ")?;
    let at = at.trim().trim_end_matches(':');
    (!at.is_empty()).then_some(at)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The value of the variable `name` in the environment of `command`.
    pub(crate) fn env_of(command: &Command, name: &str) -> Option<String> {
        let found = command.get_envs().find(|(key, _)| *key == name);
        found.and_then(|(_, value)| Some(value?.to_string_lossy().into_owned()))
    }

    #[test]
    fn req_editor_274_cargo_says_whether_a_unit_compiled() {
        assert!(compiles_a_unit("   Compiling game v0.1.0 (/games/game)"));
        let artifact = r#"{"reason":"compiler-artifact","target":{"name":"game"},"fresh":false}"#;
        assert!(compiles_a_unit(artifact));
        let fresh = r#"{"reason":"compiler-artifact","target":{"name":"game"},"fresh":true}"#;
        assert!(!compiles_a_unit(fresh));
        assert!(!compiles_a_unit(
            r#"{"reason":"build-finished","success":true}"#
        ));
        assert!(!compiles_a_unit(
            "    Finished `dev` profile [unoptimized] target(s) in 0.21s"
        ));
        assert!(!compiles_a_unit(
            "    Blocking waiting for file lock on build directory"
        ));
    }

    #[test]
    fn req_editor_085_cargo_is_asked_for_its_progress_line() {
        let mut command = Command::new("cargo");
        show_cargo_progress(&mut command);
        assert_eq!(
            env_of(&command, "CARGO_TERM_PROGRESS_WHEN").as_deref(),
            Some("always")
        );
        assert_eq!(
            env_of(&command, "CARGO_TERM_PROGRESS_WIDTH").as_deref(),
            Some(PROGRESS_WIDTH)
        );
    }

    #[test]
    fn req_editor_085_cargo_progress_line_is_read() {
        let line = "    Building [=======>          ] 125/392: vibe-core, wgpu(build)     ";
        let progress = cargo_progress(line).expect("a progress line");
        assert_eq!(progress.done, 125);
        assert_eq!(progress.planned, 392);
        assert_eq!(progress.compiling, ["vibe-core", "wgpu(build)"]);

        let bare = cargo_progress("Building [=> ] 3/9").expect("without names");
        assert_eq!((bare.done, bare.planned), (3, 9));
        assert!(bare.compiling.is_empty());

        assert_eq!(cargo_progress("   Compiling vibe-core v0.1.0"), None);
        assert_eq!(cargo_progress("Building the project"), None);
        assert_eq!(cargo_progress("Building [==> ] many/9"), None);
    }

    #[test]
    fn req_editor_085_status_lines_of_cargo_are_read() {
        let line = "   Compiling vibe-core v0.1.0 (/games/vibe/crates/vibe-core)";
        assert_eq!(compiling_package(line), Some("vibe-core"));
        assert_eq!(compiling_package("Compilingx"), None);
        assert!(waits_for_lock(
            "    Blocking waiting for file lock on build directory"
        ));
    }

    #[test]
    fn req_editor_087_the_first_error_of_the_compiler_is_kept_with_its_place() {
        let mut watch = ErrorWatch::default();
        for line in [
            "warning: unused variable: `x`",
            "  --> src/lib.rs:1:1",
            "error[E0425]: cannot find value `speed` in this scope",
            "  --> demo/game/src/main.rs:42:9",
            "error: could not compile `vibe-demo` (bin \"vibe-demo\") due to 1 previous error",
        ] {
            watch.read(line);
        }
        let first = watch.first().expect("an error");
        assert_eq!(
            first.message,
            "error[E0425]: cannot find value `speed` in this scope"
        );
        assert_eq!(
            first.location.as_deref(),
            Some("demo/game/src/main.rs:42:9")
        );
    }

    #[test]
    fn req_editor_087_an_error_of_cargo_and_a_panic_are_first_errors() {
        let mut watch = ErrorWatch::default();
        watch.read("error: package ID specification `gone` did not match any packages");
        watch.read("help: a package with a similar name exists");
        let first = watch.first().expect("an error");
        assert!(first.message.starts_with("error: package ID"));
        assert_eq!(first.location, None);

        let mut watch = ErrorWatch::default();
        watch.read("thread 'main' panicked at demo/game/src/main.rs:12:5:");
        watch.read("no scene named Courtyard");
        let first = watch.first().expect("a panic");
        assert_eq!(first.message, "no scene named Courtyard");
        assert_eq!(
            first.location.as_deref(),
            Some("demo/game/src/main.rs:12:5")
        );
    }
}
