//! The parts of a build of a project that do not wait for a program (REQ-EDITOR-082,
//! ADR-0034): the folder of the build, the command that builds a Cargo package, the program
//! that Cargo says it built, the copy of the program, and the project file of the build.
//!
//! The session runs the programs: `cargo build --release`, and then the program of the game,
//! which writes the packs with its own component types (`vibe_engine::BUILD_PACKS`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use vibe_assets::project::{GameConfig, ProjectDescriptor};

/// The folder of the build in the folder of the project.
pub const BUILD_FOLDER: &str = "Build";

/// The folder of the build of the project in the folder `root`.
#[must_use]
pub fn build_folder(root: &Path) -> PathBuf {
    root.join(BUILD_FOLDER)
}

/// The command that builds the program of a Cargo package for a build:
/// `cargo build --release --package <package>`, with `--bin` and `--manifest-path` when they
/// are given, and `--message-format=json-render-diagnostics`, so that Cargo writes its
/// errors as it always does on the error output and says on the standard output which
/// programs it built. It runs in the folder of the project. `cargo` is the program that the
/// environment variable `CARGO` names, or else `cargo` on the path, as for Play.
#[must_use]
pub fn cargo_build_command(
    root: &Path,
    package: &str,
    bin: Option<&str>,
    manifest: Option<&Path>,
) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(cargo);
    command.args(["build", "--release", "--package", package]);
    if let Some(bin) = bin {
        command.args(["--bin", bin]);
    }
    if let Some(manifest) = manifest {
        command.arg("--manifest-path").arg(manifest);
    }
    command
        .arg("--message-format=json-render-diagnostics")
        .current_dir(root);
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

/// Copies `program` into `folder`, which is made when it is not there, under the name of
/// its file, and gives the copy. A program of an earlier build is replaced.
///
/// # Errors
///
/// When the folder cannot be made or the program cannot be copied.
pub fn copy_program(program: &Path, folder: &Path) -> std::io::Result<PathBuf> {
    let name = program.file_name().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "the program has no name")
    })?;
    std::fs::create_dir_all(folder)?;
    let copy = folder.join(name);
    if copy.exists() {
        std::fs::remove_file(&copy)?;
    }
    std::fs::copy(program, &copy)?;
    Ok(copy)
}

/// Writes the project file of the build into `folder`: the project file `project`, with the
/// section `[game]` naming the program `program` in the folder of the build and the
/// arguments of `game`, so that the build can be run as a project. Copies the folder of the
/// configuration `config` too, when it exists. Gives the project file of the build.
///
/// # Errors
///
/// A text that says what could not be read or written.
pub fn write_build_project(
    project: &Path,
    config: &Path,
    folder: &Path,
    program: &str,
    game: &GameConfig,
) -> Result<PathBuf, String> {
    let mut descriptor = ProjectDescriptor::load(project).map_err(|error| {
        format!(
            "the project file {} cannot be read: {error}",
            project.display()
        )
    })?;
    descriptor.game = Some(GameConfig {
        arguments: game.arguments.clone(),
        ..GameConfig::built(program)
    });
    let name = project.file_name().unwrap_or_default();
    let file = folder.join(name);
    descriptor
        .save(&file)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))?;
    if config.is_dir() {
        let into = config.file_name().map(|name| folder.join(name));
        let into = into.ok_or_else(|| format!("{} has no name", config.display()))?;
        copy_folder(config, &into).map_err(|error| {
            format!("the folder {} cannot be copied: {error}", config.display())
        })?;
    }
    Ok(file)
}

/// Copies the folder `from` with everything in it into `to`, over what is there.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let path = entry?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy_folder(&path, &to.join(name))?;
        } else {
            std::fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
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
        let command = cargo_build_command(root, "one", Some("play"), Some(&manifest));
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
        let plain = cargo_build_command(root, "one", None, None);
        assert_eq!(
            arguments(&plain)[..4],
            ["build", "--release", "--package", "one"]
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
