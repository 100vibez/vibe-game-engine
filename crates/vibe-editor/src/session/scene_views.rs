//! The mode of the viewport (3D or 2D) that the user chose for each scene of a project
//! (REQ-EDITOR-148, ADR-0110), kept in [`SCENE_VIEWS_FILE`] in the project's `.vibe/Saved`
//! folder: a view of one user, not a change of the scene, and not kept in version control.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::project::ProjectState;

/// The name of the file, in the project's `.vibe/Saved` folder, of the modes of its scenes.
pub const SCENE_VIEWS_FILE: &str = "scene_views.json";

/// A mode of the viewport, as the file names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Mode {
    #[serde(rename = "3d")]
    ThreeD,
    #[serde(rename = "2d")]
    TwoD,
}

/// The mode chosen for each scene file, by its path relative to the project folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SceneViews {
    scenes: BTreeMap<PathBuf, Mode>,
}

impl SceneViews {
    /// The modes kept for `project`; none when there is no file or it cannot be read.
    pub(super) fn read(project: &ProjectState) -> Self {
        let file = file(project);
        let Ok(text) = std::fs::read_to_string(&file) else {
            return Self::default();
        };
        serde_json::from_str(&text)
            .inspect_err(|e| log::warn!("Ignoring {}: {e}", file.display()))
            .unwrap_or_default()
    }

    /// Whether the scene `path` of `project` is seen in 2D, when a mode was chosen for it.
    pub(super) fn is_2d(&self, project: &ProjectState, path: &Path) -> Option<bool> {
        let mode = self.scenes.get(&key(project, path))?;
        Some(*mode == Mode::TwoD)
    }

    /// Keeps the mode `two_d` for the scene `path` of `project`, and writes the file.
    pub(super) fn keep(project: &ProjectState, path: &Path, two_d: bool) {
        let mut views = Self::read(project);
        let mode = if two_d { Mode::TwoD } else { Mode::ThreeD };
        if views.scenes.insert(key(project, path), mode) == Some(mode) {
            return;
        }
        let file = file(project);
        if let Err(e) = views.write(&file) {
            log::warn!("Failed to write {}: {e}", file.display());
        }
    }

    fn write(&self, file: &Path) -> Result<(), String> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(file, text).map_err(|e| e.to_string())
    }
}

/// The file of the modes of the scenes of `project`.
#[must_use]
pub fn file(project: &ProjectState) -> PathBuf {
    project.paths.saved_dir().join(SCENE_VIEWS_FILE)
}

/// The path of the scene `path` in the file: relative to the project folder when inside it.
fn key(project: &ProjectState, path: &Path) -> PathBuf {
    path.strip_prefix(&project.root)
        .unwrap_or(path)
        .to_path_buf()
}
