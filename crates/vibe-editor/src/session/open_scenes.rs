//! The scenes that were open in a project, so that the project opens with them again.
//!
//! The editor keeps the files of the open scenes of the loaded project, and which one is
//! active, in [`OPEN_SCENES_FILE`] in the project's `.vibe/Saved` folder. That folder is
//! generated and is not kept in version control: the list belongs to one user's editor, as
//! the last scenes are in Unity, Unreal and Godot. Untitled scenes have no file and are not
//! kept.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::project::ProjectState;
use crate::scene::OpenScene;

use super::EditorSession;

/// The name of the file, in the project's `.vibe/Saved` folder, that lists the open scenes.
pub const OPEN_SCENES_FILE: &str = "open_scenes.json";

/// The scene files that are open in a project, in the order of their tabs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OpenScenes {
    /// The files, relative to the project folder when they are inside it.
    scenes: Vec<PathBuf>,
    /// The index in `scenes` of the active scene, if it has a file.
    active: Option<usize>,
}

impl OpenScenes {
    /// The scene files open in `session`, relative to `root` where they are inside it.
    fn of(session: &EditorSession, root: &Path) -> Self {
        let mut scenes = Vec::new();
        let mut active = None;
        let active_tab = session.scenes.active_scene().map(OpenScene::tab_id);
        for scene in session.scenes.iter() {
            let Some(path) = scene.path() else {
                continue;
            };
            if Some(scene.tab_id()) == active_tab {
                active = Some(scenes.len());
            }
            scenes.push(path.strip_prefix(root).unwrap_or(path).to_path_buf());
        }
        Self { scenes, active }
    }

    /// The list kept in `file`, or `None` when there is none or it cannot be read.
    fn read(file: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(file).ok()?;
        serde_json::from_str(&text)
            .inspect_err(|e| log::warn!("Ignoring {}: {e}", file.display()))
            .ok()
    }

    /// Writes the list to `file`, making its folder when needed.
    fn write(&self, file: &Path) -> Result<(), String> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(file, text).map_err(|e| e.to_string())
    }
}

/// The file that lists the open scenes of `project`.
#[must_use]
pub fn open_scenes_file(project: &ProjectState) -> PathBuf {
    project.paths.saved_dir().join(OPEN_SCENES_FILE)
}

impl EditorSession {
    /// Writes the scene files that are open in the loaded project, and which one is active,
    /// to [`open_scenes_file`] when they differ from what was written last. Does nothing
    /// without a project or in play mode.
    ///
    /// The shell calls it once per frame; the session calls it before it closes the scenes
    /// of a project and when it saves the project.
    pub fn remember_open_scenes(&mut self) {
        if !self.play_state.is_editing() {
            return;
        }
        let Some(project) = &self.project else {
            return;
        };
        let open = OpenScenes::of(self, &project.root);
        if self.remembered_scenes.as_ref() == Some(&open) {
            return;
        }
        let file = open_scenes_file(project);
        if let Err(e) = open.write(&file) {
            log::warn!("Failed to write {}: {e}", file.display());
        }
        // Kept even when the write failed, so that a failing folder is not tried every frame.
        self.remembered_scenes = Some(open);
    }

    /// Opens the scenes that were open in the loaded project, and makes the one that was
    /// active the active one. A file that no longer exists is left out. Returns how many
    /// scenes were opened.
    pub(super) fn reopen_scenes(&mut self) -> usize {
        let Some(project) = &self.project else {
            return 0;
        };
        let root = project.root.clone();
        let Some(open) = OpenScenes::read(&open_scenes_file(project)) else {
            return 0;
        };
        let mut opened = 0;
        let mut active_tab = None;
        for (index, scene) in open.scenes.iter().enumerate() {
            let path = root.join(scene);
            if !path.is_file() {
                log::info!("A scene that was open is gone: {}", path.display());
                continue;
            }
            if !self.open_scene(&path) {
                continue;
            }
            opened += 1;
            if open.active == Some(index) {
                active_tab = self.scenes.active_scene().map(OpenScene::tab_id);
            }
        }
        if let Some(tab_id) = active_tab {
            self.activate_scene(tab_id);
        }
        opened
    }
}
