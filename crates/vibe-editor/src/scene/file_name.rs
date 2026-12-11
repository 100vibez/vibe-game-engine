//! The names of scene files: they end in `.vscene` (REQ-SCENE-032).

use std::path::{Path, PathBuf};

/// The ending of the name of a scene file.
pub const SCENE_FILE_ENDING: &str = ".vscene";

/// Whether `path` names a scene file: its name ends in `.vscene`, upper and lower case
/// alike.
pub fn is_scene_file(path: &Path) -> bool {
    scene_name(path).is_some()
}

/// The name of the scene of a scene file: the name of the file without the ending. `None`
/// when `path` does not name a scene file.
pub fn scene_name(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let split = name.len().checked_sub(SCENE_FILE_ENDING.len())?;
    let ending = name.get(split..)?;
    ending
        .eq_ignore_ascii_case(SCENE_FILE_ENDING)
        .then(|| &name[..split])
}

/// The path under which a new scene file is written when the user chose `path`.
///
/// A name that ends in `.vscene` stays. Any other name gets `.vscene` after it.
pub fn scene_file_path(path: &Path) -> PathBuf {
    if is_scene_file(path) {
        return path.to_path_buf();
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.to_path_buf();
    };
    path.with_file_name(format!("{name}{SCENE_FILE_ENDING}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_scene_032_a_scene_file_ends_in_vscene() {
        for name in ["level.vscene", "LEVEL.VSCENE", "a/b/Main.Vscene"] {
            assert!(is_scene_file(Path::new(name)), "{name}");
        }
        for name in [
            "level.scene.json",
            "data.json",
            "level.vibe",
            "level.vscene.bak",
            "vscene",
            "level",
            "",
        ] {
            assert!(!is_scene_file(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn req_scene_032_the_name_of_a_scene_is_the_file_name_without_the_ending() {
        fn name(path: &str) -> Option<&str> {
            scene_name(Path::new(path))
        }
        assert_eq!(name("a/level.vscene"), Some("level"));
        assert_eq!(name("a/Level 2.VSCENE"), Some("Level 2"));
        assert_eq!(name("a/first.level.vscene"), Some("first.level"));
        assert_eq!(name("a/ναός.vscene"), Some("ναός"));
        assert_eq!(name("a/level.scene.json"), None);
        assert_eq!(name("a/level"), None);
    }

    #[test]
    fn req_scene_032_a_chosen_name_gets_the_ending() {
        let written = |chosen: &str| scene_file_path(Path::new(chosen));
        assert_eq!(written("a/level.vscene"), Path::new("a/level.vscene"));
        assert_eq!(written("a/LEVEL.VSCENE"), Path::new("a/LEVEL.VSCENE"));
        assert_eq!(written("a/level"), Path::new("a/level.vscene"));
        assert_eq!(written("a/level.txt"), Path::new("a/level.txt.vscene"));
        assert_eq!(written("a/level.json"), Path::new("a/level.json.vscene"));
        assert_eq!(written("a/ναός"), Path::new("a/ναός.vscene"));
    }
}
