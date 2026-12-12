//! The file that describes a project: its name ends in `.vproject` (REQ-ASSET-015).

use std::path::{Path, PathBuf};

use super::ProjectError;

/// The ending of the name of a project file.
pub const PROJECT_FILE_ENDING: &str = ".vproject";

/// Whether `path` names a project file: its name ends in `.vproject`, upper and lower
/// case alike, and has something before the ending.
#[must_use]
pub fn is_project_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let split = name.len().checked_sub(PROJECT_FILE_ENDING.len());
    let ending = split.filter(|split| *split > 0);
    let ending = ending.and_then(|split| name.get(split..));
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case(PROJECT_FILE_ENDING))
}

/// The name of the project file of a new project with this name: the name in a form that
/// is safe for a file, and the ending.
///
/// A character that a file name cannot have on one of Windows, macOS and Linux
/// (`< > : " / \ | ? *` and a control character) becomes `_`. Spaces and dots at the two
/// ends are taken off. A name with nothing left is `project`.
#[must_use]
pub fn project_file_name(project_name: &str) -> String {
    let safe = |character: char| {
        let refused = character.is_control() || r#"<>:"/\|?*"#.contains(character);
        if refused {
            '_'
        } else {
            character
        }
    };
    let name: String = project_name.chars().map(safe).collect();
    let name = name.trim_matches(|character: char| character == '.' || character.is_whitespace());
    let name = if name.is_empty() { "project" } else { name };
    format!("{name}{PROJECT_FILE_ENDING}")
}

/// The project file of a folder: the one file in it whose name ends in `.vproject`.
/// `None` when the folder has none, and so is not a project.
///
/// # Errors
///
/// [`ProjectError::SeveralProjectFiles`] when the folder has more than one, and
/// [`ProjectError::Io`] when the folder cannot be read.
pub fn project_file_in(folder: &Path) -> Result<Option<PathBuf>, ProjectError> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if is_project_file(&path) && path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    if files.len() > 1 {
        return Err(ProjectError::SeveralProjectFiles {
            folder: folder.to_path_buf(),
            files,
        });
    }
    Ok(files.pop())
}

/// Whether a folder has a project file, one or more. `false` for a folder that cannot be
/// read.
#[must_use]
pub fn has_project_file(folder: &Path) -> bool {
    !matches!(project_file_in(folder), Ok(None) | Err(ProjectError::Io(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_asset_015_a_project_file_ends_in_vproject() {
        for name in ["game.vproject", "GAME.VPROJECT", "a/b/My Game.Vproject"] {
            assert!(is_project_file(Path::new(name)), "{name}");
        }
        let others = [
            "vibe.project.toml",
            "game.vproject.bak",
            "game.toml",
            ".vproject",
            "vproject",
            "",
        ];
        for name in others {
            assert!(!is_project_file(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn req_asset_015_the_name_of_a_project_is_made_safe_for_a_file() {
        let names = [
            ("My Game", "My Game.vproject"),
            ("Παιχνίδι 2", "Παιχνίδι 2.vproject"),
            ("a/b\\c:d*e?f\"g<h>i|j", "a_b_c_d_e_f_g_h_i_j.vproject"),
            ("tab\there", "tab_here.vproject"),
            ("  .hidden. ", "hidden.vproject"),
            ("...", "project.vproject"),
            ("", "project.vproject"),
        ];
        for (name, file) in names {
            assert_eq!(project_file_name(name), file, "{name:?}");
        }
    }
}
