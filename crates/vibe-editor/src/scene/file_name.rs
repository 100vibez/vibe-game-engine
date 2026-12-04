//! The names of scene files: they end in `.scene.json`.

use std::path::{Path, PathBuf};

/// The ending of the name of a scene file.
pub const SCENE_FILE_ENDING: &str = ".scene.json";

/// Whether `path` names a scene file: its name ends in `.scene.json`, upper and lower case
/// alike.
pub fn is_scene_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.to_lowercase().ends_with(SCENE_FILE_ENDING))
}

/// The path under which a new scene file is written when the user chose `path`.
///
/// A name that ends in `.scene.json` stays. A name that ends in `.json` gets `.scene` before
/// it, and any other name gets `.scene.json` after it.
pub fn scene_file_path(path: &Path) -> PathBuf {
    if is_scene_file(path) {
        return path.to_path_buf();
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.to_path_buf();
    };
    let json = ".json";
    let stem = match name.len().checked_sub(json.len()) {
        Some(split) if name.is_char_boundary(split) && name[split..].eq_ignore_ascii_case(json) => {
            &name[..split]
        }
        _ => name,
    };
    path.with_file_name(format!("{stem}{SCENE_FILE_ENDING}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_060_a_scene_file_ends_in_scene_json() {
        for name in [
            "level.scene.json",
            "LEVEL.SCENE.JSON",
            "a/b/Main.Scene.Json",
        ] {
            assert!(is_scene_file(Path::new(name)), "{name}");
        }
        for name in [
            "data.json",
            "level.vibe",
            "scene.json.bak",
            "scene.json",
            "level",
            "",
        ] {
            assert!(!is_scene_file(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn req_editor_060_a_chosen_name_gets_the_ending() {
        let written = |chosen: &str| scene_file_path(Path::new(chosen));
        assert_eq!(
            written("a/level.scene.json"),
            Path::new("a/level.scene.json")
        );
        assert_eq!(
            written("a/LEVEL.SCENE.JSON"),
            Path::new("a/LEVEL.SCENE.JSON")
        );
        assert_eq!(written("a/level.json"), Path::new("a/level.scene.json"));
        assert_eq!(written("a/level.JSON"), Path::new("a/level.scene.json"));
        assert_eq!(written("a/level"), Path::new("a/level.scene.json"));
        assert_eq!(written("a/level.txt"), Path::new("a/level.txt.scene.json"));
        assert_eq!(written("a/ναός"), Path::new("a/ναός.scene.json"));
    }
}
