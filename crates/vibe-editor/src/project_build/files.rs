//! The files of a build (ADR-0034). A build is made in a folder of its own in `.vibe/` and
//! takes the place of the folder `Build/` only when it is complete, so `Build/` is either a
//! whole build or not there.

use std::path::{Component, Path, PathBuf};

use vibe_assets::project::{GameConfig, ProjectDescriptor};

/// The folder in `.vibe/` of the project where a build is made before it takes the place of
/// `Build/`.
const STAGING_FOLDER: &str = "Building";

/// The folder of the configuration in a build whose project names one that is not a plain
/// folder inside the project.
const CONFIG_FOLDER: &str = "Config";

/// The folder where a build of the project whose `.vibe/` folder is `vibe` is made.
#[must_use]
pub fn staging_folder(vibe: &Path) -> PathBuf {
    vibe.join(STAGING_FOLDER)
}

/// Starts a build: removes the build that is in `build`, so that no part of it is taken for
/// the new one, and makes `staging` empty.
///
/// # Errors
///
/// A sentence that says which folder cannot be removed or made.
pub fn prepare_staging(build: &Path, staging: &Path) -> Result<(), String> {
    for folder in [build, staging] {
        if folder.exists() {
            std::fs::remove_dir_all(folder)
                .map_err(|e| format!("the folder {} cannot be removed: {e}", folder.display()))?;
        }
    }
    std::fs::create_dir_all(staging)
        .map_err(|e| format!("the folder {} cannot be made: {e}", staging.display()))
}

/// Puts the complete build in `staging` in the place of `build`.
///
/// # Errors
///
/// A sentence that says what could not be moved.
pub fn swap_in(staging: &Path, build: &Path) -> Result<(), String> {
    if build.exists() {
        std::fs::remove_dir_all(build)
            .map_err(|e| format!("the folder {} cannot be removed: {e}", build.display()))?;
    }
    std::fs::rename(staging, build).map_err(|e| {
        let (from, to) = (staging.display(), build.display());
        format!("the build cannot be moved from {from} to {to}: {e}")
    })
}

/// Whether `file` is inside `folder`, both as the file system finds them. `false` when
/// either is not there.
#[must_use]
pub fn is_inside(file: &Path, folder: &Path) -> bool {
    match (file.canonicalize(), folder.canonicalize()) {
        (Ok(file), Ok(folder)) => file.starts_with(folder),
        _ => false,
    }
}

/// Copies `program` into `folder`, which is made when it is not there, under the name of
/// its file, and gives the copy. A program that is that copy already is left as it is.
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
    let same = program.canonicalize()? == copy.canonicalize().unwrap_or_default();
    if same {
        return Ok(copy);
    }
    if copy.exists() {
        std::fs::remove_file(&copy)?;
    }
    std::fs::copy(program, &copy)?;
    Ok(copy)
}

/// Writes the project file of the build into `folder`: the project file `project`, with the
/// section `[game]` naming the program `program` in the folder of the build and the
/// arguments of `game`, so that the build can be run as a project. Copies the folder of the
/// configuration `config` too, when it exists, to the place in the build that the project
/// file of the build names: the same as in the project when the project names a folder
/// inside itself, or else `Config`. Gives the project file of the build.
///
/// # Errors
///
/// A sentence that says what could not be read or written.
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
    let config_root = config_in_build(&descriptor.paths.config_root);
    descriptor.paths.config_root.clone_from(&config_root);
    let file = folder.join(project.file_name().unwrap_or_default());
    descriptor
        .save(&file)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))?;
    if config.is_dir() {
        let into = folder.join(&config_root);
        let copied = remove_folder(&into).and_then(|()| copy_folder(config, &into));
        copied.map_err(|e| format!("the folder {} cannot be copied: {e}", config.display()))?;
    }
    Ok(file)
}

/// Where the configuration goes in a build: `config_root` when it is a folder inside the
/// project, or else [`CONFIG_FOLDER`].
fn config_in_build(config_root: &str) -> String {
    let path = Path::new(config_root);
    let plain = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if plain && !config_root.is_empty() {
        config_root.to_owned()
    } else {
        CONFIG_FOLDER.to_owned()
    }
}

fn remove_folder(folder: &Path) -> std::io::Result<()> {
    if folder.exists() {
        std::fs::remove_dir_all(folder)?;
    }
    Ok(())
}

/// Copies the folder `from` with everything in it into `to`.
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

    #[test]
    fn req_editor_082_the_configuration_goes_where_the_build_names_it() {
        assert_eq!(config_in_build("Config"), "Config");
        assert_eq!(config_in_build("Settings/Game"), "Settings/Game");
        assert_eq!(config_in_build("/etc/game"), CONFIG_FOLDER);
        assert_eq!(config_in_build("../shared"), CONFIG_FOLDER);
        assert_eq!(config_in_build(""), CONFIG_FOLDER);

        let dir = tempfile::TempDir::new().expect("temp dir");
        let project = dir.path().join("Game.vproject");
        let mut descriptor = ProjectDescriptor::new("Game");
        descriptor.paths.config_root = "Settings".to_owned();
        descriptor.save(&project).expect("saved");
        let config = dir.path().join("Settings");
        std::fs::create_dir_all(config.join("Keys")).expect("made");
        std::fs::write(config.join("Keys/Bindings.json"), "{}").expect("written");
        let build = dir.path().join("Build");
        std::fs::create_dir_all(build.join("Settings")).expect("made");
        std::fs::write(build.join("Settings/old.json"), "{}").expect("written");

        let game = GameConfig::built("x");
        let file = write_build_project(&project, &config, &build, "game", &game).expect("written");
        let written = ProjectDescriptor::load(&file).expect("loads");
        assert_eq!(written.paths.config_root, "Settings");
        assert!(build.join("Settings/Keys/Bindings.json").is_file());
        assert!(
            !build.join("Settings/old.json").exists(),
            "the old copy is removed"
        );
    }

    #[test]
    fn req_editor_082_a_program_that_is_its_copy_is_kept() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let program = dir.path().join("game");
        std::fs::write(&program, "program").expect("written");
        let copy = copy_program(&program, dir.path()).expect("copied");
        assert_eq!(copy, program);
        assert_eq!(std::fs::read(&program).expect("still there"), b"program");
        assert!(is_inside(&program, dir.path()));
        assert!(!is_inside(&program, &dir.path().join("other")));
    }
}
