//! The sources of the game that the build in the background watches (REQ-EDITOR-257,
//! ADR-0114): the folder of the game's package and of each package of the workspace that it
//! depends on, found with `cargo metadata`, and the files of the workspace that change what
//! Cargo builds. A look at them is the size and the time of the last change of each file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// How deep a look goes below the folder of a package. It stops a loop of links.
const MAX_DEPTH: usize = 32;

/// The folders at the top of a package that the program of the game is not built from.
const NOT_BUILT: [&str; 4] = ["target", "tests", "benches", "examples"];

/// The files of the workspace, beside its packages, that change what Cargo builds.
const WORKSPACE_FILES: [&str; 3] = ["Cargo.toml", "Cargo.lock", ".cargo/config.toml"];

/// What is watched: folders, looked at with what is in them, and single files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sources {
    /// The folders of the packages.
    pub(crate) folders: Vec<PathBuf>,
    /// The files of the workspace.
    pub(crate) files: Vec<PathBuf>,
    /// Folders and files that are left out, such as the content of a project whose folder is
    /// the folder of its game's package.
    pub(crate) left_out: Vec<PathBuf>,
}

/// What a look at the sources found: for each file, its size and the time of its last
/// change, as the system says.
pub(crate) type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

/// The command that describes the packages of the workspace of the game, without their
/// dependencies from outside it: `cargo metadata --no-deps --format-version 1`, run in the
/// folder of the project, with `--manifest-path` when the section `[game]` names one. `cargo`
/// is the program that the variable `CARGO` names, or else `cargo` on the path, as for Play.
pub(crate) fn metadata_command(root: &Path, manifest: Option<&Path>) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut command = Command::new(cargo);
    command.args(["metadata", "--no-deps", "--format-version", "1"]);
    if let Some(manifest) = manifest {
        command.arg("--manifest-path").arg(manifest);
    }
    command.current_dir(root);
    command
}

/// The sources of `package`, from the output of [`metadata_command`]: its folder, the folder
/// of each package that it depends on by a path, for itself or for its build script, and of
/// theirs in turn, and the files of the workspace. `left_out` is kept as it is given.
///
/// # Errors
///
/// A sentence that says why: the output cannot be read, or has no package of that name.
pub(crate) fn sources_of(
    metadata: &str,
    package: &str,
    left_out: Vec<PathBuf>,
) -> Result<Sources, String> {
    let metadata: serde_json::Value = serde_json::from_str(metadata)
        .map_err(|error| format!("Cargo's description of the workspace cannot be read: {error}"))?;
    let packages = metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .ok_or("Cargo's description of the workspace has no packages")?;
    let folders: HashMap<PathBuf, &serde_json::Value> = packages
        .iter()
        .filter_map(|p| Some((folder_of(p)?, p)))
        .collect();
    let start = packages
        .iter()
        .find(|p| p.get("name").and_then(serde_json::Value::as_str) == Some(package))
        .and_then(folder_of)
        .ok_or_else(|| format!("the workspace has no package '{package}'"))?;
    let found = with_path_dependencies(start, &folders);
    let root = metadata
        .get("workspace_root")
        .and_then(serde_json::Value::as_str);
    let files = root.map_or_else(Vec::new, |root| {
        WORKSPACE_FILES
            .iter()
            .map(|f| Path::new(root).join(f))
            .collect()
    });
    Ok(Sources {
        folders: found,
        files,
        left_out,
    })
}

/// The folder of a package of Cargo's description: that of its `manifest_path`.
fn folder_of(package: &serde_json::Value) -> Option<PathBuf> {
    let manifest = package.get("manifest_path")?.as_str()?;
    Path::new(manifest).parent().map(Path::to_path_buf)
}

/// `start` and the folders of the packages that it depends on by a path, for itself or its
/// build script, and so on. A package outside the workspace is watched, but what it depends
/// on is not known.
fn with_path_dependencies(
    start: PathBuf,
    packages: &HashMap<PathBuf, &serde_json::Value>,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut next = vec![start];
    while let Some(folder) = next.pop() {
        if !seen.insert(folder.clone()) {
            continue;
        }
        if let Some(package) = packages.get(&folder) {
            next.extend(path_dependencies(package));
        }
        found.push(folder);
    }
    found.sort();
    found
}

/// The folders of the dependencies of `package` that are given by a path, apart from those
/// of its tests (`dev`).
fn path_dependencies(package: &serde_json::Value) -> Vec<PathBuf> {
    let Some(dependencies) = package.get("dependencies").and_then(|d| d.as_array()) else {
        return Vec::new();
    };
    dependencies
        .iter()
        .filter(|d| d.get("kind").and_then(serde_json::Value::as_str) != Some("dev"))
        .filter_map(|d| d.get("path")?.as_str().map(PathBuf::from))
        .collect()
}

impl Sources {
    /// Whether `path` is the manifest of a package or of the workspace, whose change can
    /// change which packages are watched.
    pub(crate) fn is_manifest(path: &Path) -> bool {
        path.file_name().is_some_and(|name| name == "Cargo.toml")
    }

    /// Looks at every file of the sources. A file or folder that cannot be read is left out
    /// of the look, so that it is a change when it can be read again.
    pub(crate) fn snapshot(&self) -> Snapshot {
        let left_out: Vec<PathBuf> = self.left_out.iter().map(|p| canonical(p)).collect();
        let mut snapshot = Snapshot::new();
        for folder in &self.folders {
            look_into(&canonical(folder), 0, &left_out, &mut snapshot);
        }
        for file in &self.files {
            if let Ok(meta) = fs::metadata(file) {
                snapshot.insert(canonical(file), (meta.len(), meta.modified().ok()));
            }
        }
        snapshot
    }
}

/// The path with its links resolved, or the path as it is when that fails.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Adds the files below `folder`, at `depth` below the folder of its package, to `snapshot`.
/// Hidden files and folders, the folders of [`NOT_BUILT`] at the top, folders of other
/// packages and those of `left_out` are left out.
fn look_into(folder: &Path, depth: usize, left_out: &[PathBuf], snapshot: &mut Snapshot) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if name.starts_with('.') || name.ends_with('~') || left_out.contains(&path) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let skipped = depth == 0 && NOT_BUILT.contains(&name.as_ref());
            let package = path.join("Cargo.toml").is_file();
            if !skipped && !package && depth < MAX_DEPTH {
                look_into(&path, depth + 1, left_out, snapshot);
            }
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            snapshot.insert(path, (meta.len(), meta.modified().ok()));
        }
    }
}

/// The files that differ between `before` and `after`: changed, new or gone.
pub(crate) fn changed_files<'a>(before: &'a Snapshot, after: &'a Snapshot) -> Vec<&'a Path> {
    let changed = after
        .iter()
        .filter(|(path, look)| before.get(*path) != Some(look))
        .map(|(path, _)| path.as_path());
    let gone = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .map(PathBuf::as_path);
    changed.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(root: &Path) -> String {
        let at = |folder: &str| root.join(folder).join("Cargo.toml");
        serde_json::json!({
            "workspace_root": root,
            "packages": [
                { "name": "game", "manifest_path": at("game"), "dependencies": [
                    { "name": "engine", "kind": null, "path": root.join("engine") },
                    { "name": "log", "kind": null },
                    { "name": "helper", "kind": "dev", "path": root.join("helper") },
                ]},
                { "name": "engine", "manifest_path": at("engine"), "dependencies": [
                    { "name": "maker", "kind": "build", "path": root.join("maker") },
                ]},
                { "name": "maker", "manifest_path": at("maker"), "dependencies": [] },
                { "name": "helper", "manifest_path": at("helper"), "dependencies": [] },
                { "name": "editor", "manifest_path": at("editor"), "dependencies": [] },
            ]
        })
        .to_string()
    }

    #[test]
    fn req_editor_257_the_game_and_the_packages_it_depends_on_by_a_path_are_watched() {
        let root = Path::new("/work");
        let sources = sources_of(&metadata(root), "game", Vec::new()).expect("sources");
        let folders: Vec<PathBuf> = ["engine", "game", "maker"]
            .iter()
            .map(|f| root.join(f))
            .collect();
        assert_eq!(
            sources.folders, folders,
            "not the tests' helper, not the editor"
        );
        assert_eq!(sources.files[0], root.join("Cargo.toml"));
        assert_eq!(sources.files[1], root.join("Cargo.lock"));
        let error = sources_of(&metadata(root), "other", Vec::new()).expect_err("no package");
        assert!(error.contains("'other'"), "{error}");
        assert!(sources_of("not json", "game", Vec::new()).is_err());
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        fs::write(path, text).expect("written");
    }

    /// The files of a package, with some that are not built from.
    const FILES: [&str; 13] = [
        "Cargo.toml",
        "build.rs",
        "src/main.rs",
        "src/shaders/sky.wgsl",
        "shaders/sea.wgsl",
        "tests/play.rs",
        "target/debug/game",
        ".git/HEAD",
        "src/.main.rs.swp",
        "src/main.rs~",
        "inner/Cargo.toml",
        "inner/src/lib.rs",
        "Content/rock.png",
    ];

    /// The paths of `snapshot` below `folder`, sorted, with `/` between their parts.
    fn below(snapshot: &Snapshot, folder: &Path) -> Vec<String> {
        let mut seen: Vec<String> = snapshot
            .keys()
            .filter_map(|p| p.strip_prefix(folder).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        seen.sort();
        seen
    }

    #[test]
    fn req_editor_257_a_look_takes_the_sources_and_leaves_out_what_is_not_built() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let game = dir.path().join("game");
        for file in FILES {
            write(&game.join(file), "x");
        }
        let sources = Sources {
            folders: vec![game.clone()],
            files: vec![dir.path().join("Cargo.lock")],
            left_out: vec![game.join("Content")],
        };
        let snapshot = sources.snapshot();
        let game = canonical(&game);
        let expected = [
            "Cargo.toml",
            "build.rs",
            "shaders/sea.wgsl",
            "src/main.rs",
            "src/shaders/sky.wgsl",
        ];
        assert_eq!(below(&snapshot, &game), expected);

        write(&dir.path().join("Cargo.lock"), "lock");
        write(&game.join("src/main.rs"), "changed");
        let after = sources.snapshot();
        let mut changed: Vec<&Path> = changed_files(&snapshot, &after);
        changed.sort();
        let lock = canonical(&dir.path().join("Cargo.lock"));
        let main = game.join("src/main.rs");
        assert_eq!(changed, [lock.as_path(), main.as_path()]);
        assert!(Sources::is_manifest(&game.join("Cargo.toml")));
        assert!(!Sources::is_manifest(&lock));
    }
}
