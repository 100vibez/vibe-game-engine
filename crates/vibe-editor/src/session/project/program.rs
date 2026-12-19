//! The editable Cargo package for New Project (ADR-0139).
use std::path::{Path, PathBuf};

use vibe_assets::project::GameConfig;

use crate::project::{ProjectError, ProjectState};

const PACKAGE: &str = "vibe-game";
const MAIN: &str = include_str!("main.rs.in");

// Read the two literal fields in the engine's own [package] header.
fn field<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    let package = manifest.split_once("[package]")?.1;
    package
        .lines()
        .take_while(|line| !line.trim().starts_with('['))
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().trim_matches('"'))
        })
}

fn engine_dir() -> Result<PathBuf, ProjectError> {
    let version = vibe_engine::VERSION;
    let installed = std::env::current_exe()?.with_file_name(format!("vibe-sdk-{version}"));
    let workspace = if installed.try_exists()? {
        installed
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("editor under crates")
            .to_owned()
    };
    validate_workspace(&workspace, version)
}

fn validate_workspace(workspace: &Path, version: &str) -> Result<PathBuf, ProjectError> {
    let engine = workspace.join("crates/vibe-engine");
    let manifest = engine.join("Cargo.toml");
    let actual = std::fs::read_to_string(&manifest).unwrap_or_default();
    if !workspace.join("Cargo.toml").is_file()
        || !engine.join("src/lib.rs").is_file()
        || field(&actual, "name") != Some("vibe-engine")
        || field(&actual, "version") != Some(version)
    {
        return Err(ProjectError::CreateError(format!(
            "Restore the Vibe Engine {version} workspace. Expected its manifest at {}",
            manifest.display()
        )));
    }
    Ok(engine)
}

fn manifest() -> Result<String, ProjectError> {
    let path = engine_dir()?;
    let text = path
        .to_str()
        .ok_or_else(|| ProjectError::CreateError("The engine path must be valid UTF-8".into()))?;
    // JSON string escaping also covers TOML basic strings, except for DEL.
    let path = serde_json::to_string(text)
        .expect("a path string serializes")
        .replace('\u{7f}', "\\u007f");
    Ok(format!(
        r#"[package]
name = "{PACKAGE}"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
vibe-engine = {{ path = {path} }}
"#
    ))
}

/// Files created by this attempt. A failed write must never remove an existing file.
#[derive(Default)]
pub(super) struct Creation {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Creation {
    fn folder(&mut self, path: &Path) -> Result<(), ProjectError> {
        std::fs::create_dir(path).map_err(|error| {
            ProjectError::CreateError(format!("Cannot create {}: {error}", path.display()))
        })?;
        self.folders.push(path.to_owned());
        Ok(())
    }

    pub(super) fn reserve(&mut self, path: &Path) -> Result<std::fs::File, ProjectError> {
        let file = std::fs::File::create_new(path).map_err(|error| {
            ProjectError::CreateError(format!("Cannot create {}: {error}", path.display()))
        })?;
        self.files.push(path.to_owned());
        Ok(file)
    }

    pub(super) fn write_program(&mut self, project: &mut ProjectState) -> Result<(), ProjectError> {
        use std::io::Write;
        let cargo = manifest()?;
        let source = &project.paths.source_dir;
        self.folder(source)?;
        self.folder(&source.join("src"))?;
        self.reserve(&source.join("Cargo.toml"))?
            .write_all(cargo.as_bytes())?;
        self.reserve(&source.join("src/main.rs"))?
            .write_all(MAIN.as_bytes())?;
        let mut game = GameConfig::cargo(PACKAGE);
        game.manifest = Some("Source/Cargo.toml".into());
        project.descriptor.game = Some(game);
        Ok(())
    }

    pub(super) fn commit(mut self) {
        self.files.clear();
        self.folders.clear();
    }
}

impl Drop for Creation {
    fn drop(&mut self) {
        for file in self.files.iter().rev() {
            let _ = std::fs::remove_file(file);
        }
        for folder in self.folders.iter().rev() {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_275_the_sdk_must_contain_the_matching_engine() {
        let sdk = tempfile::TempDir::new().expect("SDK");
        let engine = sdk.path().join("crates/vibe-engine");
        assert!(validate_workspace(sdk.path(), "1.2.3").is_err());
        std::fs::create_dir_all(engine.join("src")).expect("source");
        std::fs::write(engine.join("src/lib.rs"), "").expect("library");
        std::fs::write(sdk.path().join("Cargo.toml"), "[workspace]").expect("workspace");
        let manifest = engine.join("Cargo.toml");
        let package = r#"[package]
name = "vibe-engine"
version = "1.2.3"
"#;
        std::fs::write(&manifest, package).expect("engine");
        assert_eq!(
            validate_workspace(sdk.path(), "1.2.3").expect("matching SDK"),
            engine
        );
        assert!(validate_workspace(sdk.path(), "1.2.4").is_err());
        std::fs::write(manifest, package.replace("vibe-engine", "other")).expect("wrong package");
        assert!(validate_workspace(sdk.path(), "1.2.3").is_err());
    }
}
