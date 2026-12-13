//! The section `[game]` of the project file: the program of the game, which the editor
//! starts for Play and to write the component types (REQ-ASSET-022, ADR-0033).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The section `[game]` of a project file: the program that runs the game of the project.
///
/// It names either a Cargo package, which the editor runs with `cargo run`, or a built
/// program. [`GameConfig::program_in`] tells which.
///
/// ```toml
/// [game]
/// package = "vibe-demo"
/// ```
///
/// ```
/// use std::path::Path;
/// use vibe_assets::project::{GameConfig, GameProgram};
///
/// let game = GameConfig::cargo("vibe-demo");
/// let program = game.program_in(Path::new("/games/demo")).expect("one program");
/// assert!(matches!(program, GameProgram::Cargo { ref package, .. } if package == "vibe-demo"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    /// The Cargo package of the game, run with `cargo run --package`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,

    /// The program of the package to run, when it has several (`cargo run --bin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bin: Option<String>,

    /// The `Cargo.toml` of the package or of its workspace, against the folder of the
    /// project, when the project is not inside that workspace (`cargo run --manifest-path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,

    /// A built program, against the folder of the project or absolute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,

    /// The arguments given to the game after the folder of the project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<String>,
}

/// The program of a game, as [`GameConfig::program_in`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameProgram {
    /// A Cargo package, built when it has changed and run by `cargo run`.
    Cargo {
        /// The package.
        package: String,
        /// The program of the package, when it has several.
        bin: Option<String>,
        /// The `Cargo.toml` to read, made absolute, when the project names one.
        manifest: Option<PathBuf>,
    },
    /// A built program, made absolute.
    Built(PathBuf),
}

/// Why the section `[game]` names no program.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameConfigError {
    /// The section has neither `package` nor `program`.
    #[error("the section [game] names neither a package nor a program")]
    NoProgram,
    /// The section has both `package` and `program`.
    #[error("the section [game] names both a package and a program; keep one")]
    PackageAndProgram,
}

impl GameConfig {
    /// A section that names the Cargo package `package`.
    #[must_use]
    pub fn cargo(package: impl Into<String>) -> Self {
        Self {
            package: Some(package.into()),
            ..Self::default()
        }
    }

    /// A section that names the built program at `program`, against the folder of the
    /// project or absolute.
    #[must_use]
    pub fn built(program: impl Into<String>) -> Self {
        Self {
            program: Some(program.into()),
            ..Self::default()
        }
    }

    /// The program that the section names, with its paths made absolute against `root`,
    /// the folder of the project.
    ///
    /// # Errors
    ///
    /// [`GameConfigError::NoProgram`] when the section names neither a package nor a
    /// program, and [`GameConfigError::PackageAndProgram`] when it names both. An empty
    /// text is not a name.
    pub fn program_in(&self, root: &Path) -> Result<GameProgram, GameConfigError> {
        match (named(self.package.as_ref()), named(self.program.as_ref())) {
            (Some(_), Some(_)) => Err(GameConfigError::PackageAndProgram),
            (None, None) => Err(GameConfigError::NoProgram),
            (Some(package), None) => Ok(GameProgram::Cargo {
                package: package.to_owned(),
                bin: named(self.bin.as_ref()).map(str::to_owned),
                manifest: named(self.manifest.as_ref()).map(|path| root.join(path)),
            }),
            (None, Some(program)) => Ok(GameProgram::Built(root.join(program))),
        }
    }
}

/// The text, when it is not empty or only spaces.
fn named(text: Option<&String>) -> Option<&str> {
    text.map(String::as_str)
        .filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectDescriptor;

    /// A project file with only what it must have, and the given text after it.
    fn project_file(rest: &str) -> String {
        format!(
            r#"schema_version = 1

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Game"

[engine]
min_version = "0.1.0"

[startup]
{rest}"#
        )
    }

    fn load(text: &str) -> ProjectDescriptor {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let file = dir.path().join("Game.vproject");
        std::fs::write(&file, text).expect("written");
        ProjectDescriptor::load(&file).expect("the project file loads")
    }

    fn round_trip(descriptor: &ProjectDescriptor) -> (ProjectDescriptor, String) {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let file = dir.path().join("Game.vproject");
        descriptor.save(&file).expect("saved");
        let text = std::fs::read_to_string(&file).expect("read");
        (ProjectDescriptor::load(&file).expect("loads again"), text)
    }

    #[test]
    fn req_asset_022_the_section_round_trips() {
        let mut descriptor = ProjectDescriptor::new("Game");
        descriptor.game = Some(GameConfig {
            package: Some("my-game".to_owned()),
            bin: Some("play".to_owned()),
            manifest: Some("../code/Cargo.toml".to_owned()),
            program: None,
            arguments: vec!["--windowed".to_owned(), "two words".to_owned()],
        });
        let (loaded, text) = round_trip(&descriptor);
        assert_eq!(loaded.game, descriptor.game);
        assert!(text.contains("[game]"), "{text}");

        descriptor.game = Some(GameConfig::built("Build/game"));
        assert_eq!(round_trip(&descriptor).0.game, descriptor.game);
    }

    #[test]
    fn req_asset_022_a_file_without_the_section_loads_and_is_saved_without_it() {
        let descriptor = load(&project_file("default_scene = \"Scenes/Main.vscene\"\n"));
        assert_eq!(descriptor.game, None);
        let (loaded, text) = round_trip(&descriptor);
        assert_eq!(loaded.game, None);
        assert!(!text.contains("[game]"), "{text}");
    }

    #[test]
    fn req_asset_022_the_demo_names_its_package() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project/Demo.vproject");
        let descriptor = ProjectDescriptor::load(&file).expect("the demo loads");
        let game = descriptor.game.expect("the demo names its program");
        let program = game.program_in(Path::new("/demo")).expect("one program");
        let GameProgram::Cargo { package, .. } = program else {
            panic!("the demo is a Cargo package: {program:?}");
        };
        assert_eq!(package, "vibe-demo");
    }

    #[test]
    fn req_asset_022_the_program_is_a_package_or_a_built_program() {
        let root = Path::new("/games/one");
        let descriptor = load(&project_file(
            "\n[game]\npackage = \"one\"\nbin = \"play\"\nmanifest = \"../Cargo.toml\"\n",
        ));
        let game = descriptor.game.expect("the section");
        assert_eq!(
            game.program_in(root),
            Ok(GameProgram::Cargo {
                package: "one".to_owned(),
                bin: Some("play".to_owned()),
                manifest: Some(root.join("../Cargo.toml")),
            })
        );

        let built = GameConfig::built("Build/one");
        assert_eq!(
            built.program_in(root),
            Ok(GameProgram::Built(root.join("Build/one")))
        );
        let absolute = GameConfig::built("/opt/one");
        assert_eq!(
            absolute.program_in(root),
            Ok(GameProgram::Built(PathBuf::from("/opt/one")))
        );
    }

    #[test]
    fn req_asset_022_both_or_neither_is_an_error() {
        let root = Path::new("/games/one");
        let both = GameConfig {
            program: Some("one".to_owned()),
            ..GameConfig::cargo("one")
        };
        assert_eq!(
            both.program_in(root),
            Err(GameConfigError::PackageAndProgram)
        );
        assert_eq!(
            GameConfig::default().program_in(root),
            Err(GameConfigError::NoProgram)
        );
        let empty = GameConfig::cargo("  ");
        assert_eq!(empty.program_in(root), Err(GameConfigError::NoProgram));
    }
}
