//! The parts of a build of a project that do not wait for a program (REQ-EDITOR-082,
//! ADR-0034): the folder of the build, the command that builds a Cargo package, the program
//! that Cargo says it built, and the work on the files of the build (the module `files`).
//!
//! The session runs the programs: `cargo build --release`, and then the program of the game,
//! which writes the packs with its own component types (`vibe_engine::BUILD_PACKS`). Play
//! builds with the same command in the `dev` profile, and starts the program that Cargo says
//! it built (ADR-0033).

mod files;
mod shaders;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cargo_output::show_cargo_progress;
use crate::game_process::{GameLine, GameStream};

pub use files::{
    copy_program, is_inside, prepare_staging, staging_folder, swap_in, write_build_project,
};
pub use shaders::{give_shader_sources, shader_sources_of};

/// The folder of the build in the folder of the project.
pub const BUILD_FOLDER: &str = "Build";

/// The folder of the build of the project in the folder `root`.
#[must_use]
pub fn build_folder(root: &Path) -> PathBuf {
    root.join(BUILD_FOLDER)
}

/// The profile in which Cargo builds the program of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// `dev`, for Play: the build of the workspace's own work.
    Dev,
    /// `release`, for a build of the project.
    Release,
}

/// The command that builds the program of a Cargo package:
/// `cargo build --package <package>`, with `--release` for [`Profile::Release`], with `--bin`
/// and `--manifest-path` when they are given, and `--message-format=json-render-diagnostics`, so that Cargo writes its
/// errors as it always does on the error output and says on the standard output which
/// programs it built. It runs in the folder of the project. `cargo` is the program that the
/// environment variable `CARGO` names, or else `cargo` on the path, as for Play, and it
/// writes its progress line also into the pipe ([`show_cargo_progress`]).
#[must_use]
pub fn cargo_build_command(
    root: &Path,
    package: &str,
    bin: Option<&str>,
    manifest: Option<&Path>,
    profile: Profile,
) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(cargo);
    command.arg("build");
    if profile == Profile::Release {
        command.arg("--release");
    }
    command.args(["--package", package]);
    if let Some(bin) = bin {
        command.args(["--bin", bin]);
    }
    if let Some(manifest) = manifest {
        command.arg("--manifest-path").arg(manifest);
    }
    command
        .arg("--message-format=json-render-diagnostics")
        .current_dir(root);
    show_cargo_progress(&mut command);
    command
}

/// A program that Cargo built: the name of its target and its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltProgram {
    /// The name of the target, as `--bin` names it.
    pub name: String,
    /// The program.
    pub file: PathBuf,
}

/// The program that a line of Cargo's messages says it built: a `compiler-artifact` of a
/// target of the kind `bin` with an executable. `None` for every other line.
#[must_use]
pub fn built_program(line: &str) -> Option<BuiltProgram> {
    let message: serde_json::Value = serde_json::from_str(line).ok()?;
    if message.get("reason")?.as_str()? != "compiler-artifact" {
        return None;
    }
    let target = message.get("target")?;
    let kinds = target.get("kind")?.as_array()?;
    if !kinds.iter().any(|kind| kind.as_str() == Some("bin")) {
        return None;
    }
    Some(BuiltProgram {
        name: target.get("name")?.as_str()?.to_owned(),
        file: PathBuf::from(message.get("executable")?.as_str()?),
    })
}

/// Takes Cargo's messages out of `lines`, the lines of its standard output that start with
/// `{`, adds the programs that they say were built to `built`, and gives the other lines.
pub fn take_cargo_messages(built: &mut Vec<BuiltProgram>, lines: Vec<GameLine>) -> Vec<GameLine> {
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

/// The program of the game among those that Cargo built for `package`: the one named `bin`
/// when it is given, or else the only one, or else the one with the name of the package.
///
/// # Errors
///
/// A text that says why none or several of them can be the program.
pub fn program_of(
    built: &[BuiltProgram],
    package: &str,
    bin: Option<&str>,
) -> Result<PathBuf, String> {
    let named = |name: &str| built.iter().find(|program| program.name == name);
    let found = match (bin, built) {
        (Some(bin), _) => named(bin),
        (None, [one]) => Some(one),
        (None, _) => named(package),
    };
    found.map(|program| program.file.clone()).ok_or_else(|| {
        let names: Vec<&str> = built.iter().map(|p| p.name.as_str()).collect();
        match bin {
            Some(bin) => format!("Cargo did not build the program '{bin}' (it built {names:?})"),
            None => format!(
                "the package '{package}' has the programs {names:?}; name one with `bin` in \
                 the section [game]"
            ),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(command: &Command) -> Vec<String> {
        let arguments = command.get_args();
        arguments
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn req_editor_082_a_package_is_built_by_cargo_in_release() {
        let root = Path::new("/games/one");
        let manifest = root.join("../Cargo.toml");
        let command =
            cargo_build_command(root, "one", Some("play"), Some(&manifest), Profile::Release);
        let expected = [
            "build",
            "--release",
            "--package",
            "one",
            "--bin",
            "play",
            "--manifest-path",
            &manifest.to_string_lossy(),
            "--message-format=json-render-diagnostics",
        ];
        assert_eq!(arguments(&command), expected);
        assert_eq!(command.get_current_dir(), Some(root));
        let when = crate::cargo_output::tests::env_of(&command, "CARGO_TERM_PROGRESS_WHEN");
        assert_eq!(when.as_deref(), Some("always"), "REQ-EDITOR-085");
        let plain = cargo_build_command(root, "one", None, None, Profile::Release);
        assert_eq!(
            arguments(&plain)[..4],
            ["build", "--release", "--package", "one"]
        );
    }

    #[test]
    fn req_editor_078_play_builds_a_package_in_the_dev_profile() {
        let root = Path::new("/games/one");
        let manifest = root.join("../Cargo.toml");
        let command = cargo_build_command(root, "one", Some("play"), Some(&manifest), Profile::Dev);
        let expected = [
            "build",
            "--package",
            "one",
            "--bin",
            "play",
            "--manifest-path",
            &manifest.to_string_lossy(),
            "--message-format=json-render-diagnostics",
        ];
        assert_eq!(arguments(&command), expected);
        assert_eq!(command.get_current_dir(), Some(root));
        let when = crate::cargo_output::tests::env_of(&command, "CARGO_TERM_PROGRESS_WHEN");
        assert_eq!(when.as_deref(), Some("always"), "REQ-EDITOR-085");
    }

    #[test]
    fn req_editor_078_cargo_messages_are_taken_out_of_the_output() {
        let bin = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"one"},"executable":"/t/debug/one","fresh":true}"#;
        let lines = vec![
            GameLine::new(GameStream::Output, bin),
            GameLine::new(
                GameStream::Output,
                r#"{"reason":"build-finished","success":true}"#,
            ),
            GameLine::new(GameStream::Output, "hello"),
            GameLine::new(GameStream::Error, "   Compiling one v0.1.0"),
        ];
        let mut built = Vec::new();
        let shown = take_cargo_messages(&mut built, lines);
        let texts: Vec<&str> = shown.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["hello", "   Compiling one v0.1.0"]);
        assert_eq!(
            program_of(&built, "one", None),
            Ok(PathBuf::from("/t/debug/one"))
        );
    }

    #[test]
    fn req_editor_082_the_program_is_found_in_the_messages_of_cargo() {
        let bin = r#"{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"one"},"executable":"/t/release/one","fresh":true}"#;
        let lib = r#"{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"one"},"executable":null}"#;
        let one = BuiltProgram {
            name: "one".to_owned(),
            file: PathBuf::from("/t/release/one"),
        };
        assert_eq!(built_program(bin), Some(one.clone()));
        assert_eq!(built_program(lib), None);
        assert_eq!(
            built_program(r#"{"reason":"build-finished","success":true}"#),
            None
        );
        assert_eq!(built_program("   Compiling one v0.1.0"), None);

        let tool = BuiltProgram {
            name: "tool".to_owned(),
            file: PathBuf::from("/t/release/tool"),
        };
        let both = [tool.clone(), one.clone()];
        assert_eq!(
            program_of(std::slice::from_ref(&tool), "one", None),
            Ok(tool.file.clone())
        );
        assert_eq!(program_of(&both, "one", None), Ok(one.file.clone()));
        assert_eq!(
            program_of(&both, "one", Some("tool")),
            Ok(tool.file.clone())
        );
        assert!(program_of(&both, "other", None).is_err());
        assert!(program_of(&[], "one", Some("one")).is_err());
    }
}
