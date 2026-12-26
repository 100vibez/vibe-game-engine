//! What the editor keeps about an asset by its path, and how it follows a move.

use std::fs;
use std::path::{Path, PathBuf};

use crate::scene::OpenScene;
use crate::session::scene_views;
use crate::session::EditorSession;

/// What the editor knew by the old path, found while the file was still there.
pub(super) struct Followers {
    tabs: Vec<u64>,
    recent: Vec<PathBuf>,
    is_selected: bool,
    /// The scene in the kept views.
    view: Option<PathBuf>,
    /// The scenes that the project starts with, whether they are the one that moves.
    starts: [bool; 2],
}

/// Whether the two paths give one file, or are the same text.
pub(super) fn is_same_file(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).ok();
    a == b || real(a).is_some_and(|a| real(b) == Some(a))
}

impl EditorSession {
    pub(super) fn followers_of(&self, file: &Path) -> Followers {
        let has_file =
            |scene: &&OpenScene| scene.path().is_some_and(|path| is_same_file(path, file));
        let recent = self.preferences.get_recent_files().iter();
        let selected = self.selected_asset_path.as_deref();
        let project = self.project.as_ref();
        let is_start = |scene: Option<&String>| {
            let start = scene.zip(project);
            let start = start.and_then(|(scene, project)| project.paths.content_file(scene));
            start.is_some_and(|start| is_same_file(&start, file))
        };
        let startup = project.map(|project| &project.descriptor.startup);
        Followers {
            tabs: (self.scenes.iter().filter(has_file))
                .map(OpenScene::tab_id)
                .collect(),
            recent: recent
                .filter(|path| is_same_file(path, file))
                .cloned()
                .collect(),
            is_selected: selected.is_some_and(|path| is_same_file(path, file)),
            view: project.and_then(|project| scene_views::key(project, file)),
            starts: [
                is_start(startup.and_then(|startup| startup.default_scene.as_ref())),
                is_start(startup.and_then(|startup| startup.editor_startup_map.as_ref())),
            ],
        }
    }

    /// Gives what followed the old path the new one, `file`, which exists.
    pub(super) fn follow(&mut self, followers: Followers, file: &Path) {
        for scene in self.scenes.iter_mut() {
            if followers.tabs.contains(&scene.tab_id()) {
                scene.moved_to(file.to_owned());
            }
        }
        if followers.is_selected {
            self.selected_asset_path = Some(file.to_owned());
        }
        if !followers.recent.is_empty() {
            let recent = self.preferences.recent_files_manager_mut();
            for old in &followers.recent {
                recent.replace(old, file);
            }
            if let Err(error) = self.save_preferences() {
                log::warn!("Failed to save preferences after a move: {error}");
            }
        }
        self.follow_start_scenes(followers.starts, file);
        if let (Some(old), Some(project)) = (followers.view, &self.project) {
            self.scene_views.follow(project, &old, file);
        }
        self.remember_open_scenes();
    }

    /// The project file has the new path already.
    fn follow_start_scenes(&mut self, starts: [bool; 2], file: &Path) {
        let Some(project) = &mut self.project else {
            return;
        };
        let content = project.paths.primary_content_dir();
        let real = |path: &Path| fs::canonicalize(path).ok();
        let new = content.and_then(|content| {
            let (content, file) = (real(content)?, real(file)?);
            let inside = file.strip_prefix(content).ok()?;
            let parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
            Some(parts.join("/"))
        });
        let startup = &mut project.descriptor.startup;
        let scenes = [&mut startup.default_scene, &mut startup.editor_startup_map];
        for (scene, _) in scenes.into_iter().zip(starts).filter(|(_, is_it)| *is_it) {
            scene.clone_from(&new);
        }
    }
}
