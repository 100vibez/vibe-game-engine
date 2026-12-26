//! Save Scene, Save Scene As and Save Project (REQ-EDITOR-033, REQ-EDITOR-191). The text of
//! each file is made here; `saving.rs` writes the files on a thread, and a save that takes
//! longer than [`super::QUIET_TIME`] goes on as a task of the status bar. A failure is a
//! toast, and a line for each file in the Console.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::asset_names::NewNames;
use crate::scene::OpenScene;

use super::saving::{FileWrite, SaveFailure, Writing, Written};
use super::scenes::SaveOutcome;
use super::{EditorSession, NoticeLevel};

#[cfg(test)]
mod tests;

/// The name of the task of a save.
const NAME: &str = "Save";

/// A save that goes on in the background.
pub(super) struct SaveRun {
    pub(super) writing: Writing,
    kind: SaveKind,
}

/// What a save writes.
enum SaveKind {
    /// One scene.
    Scene(SceneSave),
    /// The changed scenes that have a file, then the project's file.
    Project {
        scenes: Vec<SceneSave>,
        name: String,
        /// The changed scenes that have no file, and are not saved.
        without_file: usize,
    },
}

/// A scene that a save writes.
struct SceneSave {
    tab_id: u64,
    /// Its revision when its text was made (see [`OpenScene::revision`]).
    revision: u64,
    name: String,
    /// Its file before the save, for Save As.
    old_path: Option<PathBuf>,
    /// The names of assets that its text has in place of those of the open scene.
    new_names: NewNames,
}

impl SceneSave {
    fn of(scene: &OpenScene) -> Self {
        Self {
            tab_id: scene.tab_id(),
            revision: scene.revision(),
            name: scene.display_name().to_owned(),
            old_path: scene.path().map(Path::to_path_buf),
            new_names: NewNames::default(),
        }
    }
}

impl EditorSession {
    /// Saves the active scene to its file.
    ///
    /// `now` restarts the autosave interval, or, for a save that goes on in the
    /// background, the first check of the autosave after the save ends.
    pub fn save_active_scene(&mut self, now: Instant) -> SaveOutcome {
        match self.active_tab_id() {
            Some(tab_id) => self.save_scene(tab_id, now),
            None => self.no_scene_to_save(),
        }
    }

    /// Saves the active scene to `path`, which becomes its file.
    ///
    /// `now` restarts the autosave interval, or, for a save that goes on in the
    /// background, the first check of the autosave after the save ends.
    pub fn save_active_scene_as(&mut self, path: &Path, now: Instant) -> SaveOutcome {
        match self.active_tab_id() {
            Some(tab_id) => self.save_scene_as(tab_id, path, now),
            None => self.no_scene_to_save(),
        }
    }

    /// Saves the open scene `tab_id` to its file, whether it is active or not.
    ///
    /// `now` restarts the autosave interval, or, for a save that goes on in the
    /// background, the first check of the autosave after the save ends.
    pub fn save_scene(&mut self, tab_id: u64, now: Instant) -> SaveOutcome {
        let Some(scene) = self.open_scene_by_tab(tab_id) else {
            return self.no_scene_to_save();
        };
        let Some(path) = scene.path().map(Path::to_path_buf) else {
            return SaveOutcome::NeedsPath;
        };
        self.start_scene_save(tab_id, path, now)
    }

    /// Saves the open scene `tab_id` to `path`, which becomes its file.
    ///
    /// The autosaved copy of the file the scene had before is removed too: its changes are
    /// in `path` now. `now` restarts the autosave interval, or, for a save that goes on in the
    /// background, the first check of the autosave after the save ends.
    pub fn save_scene_as(&mut self, tab_id: u64, path: &Path, now: Instant) -> SaveOutcome {
        if self.open_scene_by_tab(tab_id).is_none() {
            return self.no_scene_to_save();
        }
        self.start_scene_save(tab_id, path.to_path_buf(), now)
    }

    /// Saves the project: every changed scene that has a file, the project descriptor and
    /// the asset registry. Scenes without a file are skipped and counted in the notice,
    /// except an untitled scene that holds nothing (see [`EditorSession::unsaved_scenes`]).
    /// The shell asks for their files first.
    ///
    /// Returns `false` when no project is loaded.
    pub fn save_project(&mut self) -> bool {
        let Some(project) = &self.project else {
            self.notify(NoticeLevel::Warn, "No project loaded to save");
            return false;
        };
        let name = project.name().to_string();
        let descriptor = project.descriptor.clone();
        let file = project.file.clone();
        let without_file = self.unsaved_scenes().iter().filter(|s| !s.has_file).count();
        let (scenes, mut writes) = self.scene_writes();
        let write_descriptor = move |to: &Path| {
            descriptor
                .save(to)
                .map_err(|e| io::Error::other(e.to_string()))
        };
        writes.push(FileWrite::with(file, Box::new(write_descriptor)));
        self.keep_view();
        self.remember_open_scenes();
        let kind = SaveKind::Project {
            scenes,
            name,
            without_file,
        };
        self.run_save(kind, writes, Instant::now());
        true
    }

    /// The scenes with changes that have a file, and the writes of their files.
    fn scene_writes(&mut self) -> (Vec<SceneSave>, Vec<FileWrite>) {
        let mut saves = Vec::new();
        let mut writes = Vec::new();
        let mut failures = Vec::new();
        let changed = self.scenes.iter().filter(|scene| scene.is_dirty());
        let changed = changed.filter_map(|scene| Some((scene.path()?.to_owned(), scene)));
        let changed: Vec<_> = changed
            .map(|(path, scene)| (path, SceneSave::of(scene)))
            .collect();
        for (path, mut save) in changed {
            match self.scene_text(save.tab_id, &path) {
                Ok((text, names)) => {
                    save.new_names = names;
                    writes.push(FileWrite::text(path, text));
                    saves.push(save);
                }
                Err(reason) => {
                    let what = format!("scene {}", save.name);
                    failures.push(SaveFailure::new(what, &path, reason));
                }
            }
        }
        self.save_failed(&failures);
        (saves, writes)
    }

    /// Starts writing the scene `tab_id` to `path`.
    fn start_scene_save(&mut self, tab_id: u64, path: PathBuf, now: Instant) -> SaveOutcome {
        let Some(scene) = self.open_scene_by_tab(tab_id) else {
            return self.no_scene_to_save();
        };
        let mut save = SceneSave::of(scene);
        match self.scene_text(tab_id, &path) {
            Ok((text, names)) => {
                save.new_names = names;
                let writes = vec![FileWrite::text(path, text)];
                self.run_save(SaveKind::Scene(save), writes, now)
            }
            Err(reason) => {
                let what = format!("scene {}", save.name);
                self.save_failed(&[SaveFailure::new(what, &path, reason)]);
                SaveOutcome::Failed
            }
        }
    }

    /// Writes `writes` for the save `kind`, and ends it when it is done within the quiet
    /// time; otherwise it goes on in the background.
    fn run_save(&mut self, kind: SaveKind, writes: Vec<FileWrite>, now: Instant) -> SaveOutcome {
        match self.write_files(NAME, writes) {
            Ok((written, paths)) => self.finish_save(&kind, &paths, &written, Some(now)),
            Err(writing) => {
                self.saves.push(SaveRun { writing, kind });
                SaveOutcome::Saving
            }
        }
    }

    /// Ends a save that went on in the background. The interval of the autosave starts
    /// again at the next check, the first time that the session is given after the end.
    pub(super) fn finish_save_run(&mut self, save: SaveRun, written: &Written) {
        let paths = save.writing.paths().to_vec();
        self.finish_save(&save.kind, &paths, written, None);
    }

    fn finish_save(
        &mut self,
        kind: &SaveKind,
        paths: &[PathBuf],
        written: &Written,
        ended: Option<Instant>,
    ) -> SaveOutcome {
        match kind {
            SaveKind::Scene(scene) => self.finish_scene_save(scene, &paths[0], written, ended),
            SaveKind::Project {
                scenes,
                name,
                without_file,
            } => {
                let what = (name.as_str(), *without_file);
                self.finish_project_save(scenes, paths, written, what, ended);
                SaveOutcome::Saved
            }
        }
    }

    /// Records the save of one scene, or says why it failed.
    fn finish_scene_save(
        &mut self,
        save: &SceneSave,
        path: &Path,
        written: &Written,
        ended: Option<Instant>,
    ) -> SaveOutcome {
        if let Some(reason) = written.failure(0) {
            let what = format!("scene {}", save.name);
            self.save_failed(&[SaveFailure::new(what, path, reason)]);
            return SaveOutcome::Failed;
        }
        let save_as = save.old_path.as_deref() != Some(path);
        let name = self.scene_saved(save, path);
        let message = if save_as {
            format!("Saved scene: {name} ({})", path.to_string_lossy())
        } else {
            format!("Saved scene: {name}")
        };
        self.notify(NoticeLevel::Info, message);
        self.add_recent_file(&path.to_string_lossy());
        self.drop_autosave(path);
        if let (true, Some(old_path)) = (save_as, &save.old_path) {
            self.drop_autosave(old_path);
        }
        self.restart_autosave_interval(ended);
        self.save_registry_after_save();
        SaveOutcome::Saved
    }

    /// Records the save of the project, and says what was saved or what failed.
    fn finish_project_save(
        &mut self,
        scenes: &[SceneSave],
        paths: &[PathBuf],
        written: &Written,
        (name, without_file): (&str, usize),
        ended: Option<Instant>,
    ) {
        let mut failures = Vec::new();
        let mut saved = 0;
        for (index, scene) in scenes.iter().enumerate() {
            match written.failure(index) {
                None => {
                    self.scene_saved(scene, &paths[index]);
                    // As Save Scene: its copy goes and the interval starts again
                    // (REQ-EDITOR-285, criterion 6).
                    self.drop_autosave(&paths[index]);
                    self.restart_autosave_interval(ended);
                    saved += 1;
                }
                Some(reason) => {
                    let what = format!("scene {}", scene.name);
                    failures.push(SaveFailure::new(what, &paths[index], reason));
                }
            }
        }
        if let Some(reason) = written.failure(scenes.len()) {
            let what = "project settings".to_owned();
            failures.push(SaveFailure::new(what, &paths[scenes.len()], reason));
        }
        self.save_registry_after_save();
        if !failures.is_empty() {
            self.save_failed(&failures);
            return;
        }
        let mut message = format!("Project '{name}' saved");
        if saved > 0 {
            message.push_str(&format!(", {saved} scenes saved"));
        }
        if without_file > 0 {
            message.push_str(&format!(", {without_file} scenes need Save As"));
        }
        self.notify(NoticeLevel::Info, message);
    }

    /// Records that the scene of `save` was written to `path`, when it is still open. Gives
    /// the name of the scene.
    ///
    /// The scene names its assets as its file does from now on, without a step of undo and
    /// without a change to save. So the next save finds them also when a file has moved.
    fn scene_saved(&mut self, save: &SceneSave, path: &Path) -> String {
        self.scene_saves += 1;
        let Some(index) = self.scenes.find_by_tab_id(save.tab_id) else {
            return save.name.clone();
        };
        let Some(scene) = self.scenes.get_mut(index) else {
            return save.name.clone();
        };
        scene.saved_as(path.to_path_buf(), save.revision);
        let names = &save.new_names;
        names.write_into(scene.document_mut(), &self.component_types);
        let name = scene.display_name().to_owned();
        self.keep_tab_view(save.tab_id);
        name
    }

    fn save_registry_after_save(&mut self) {
        if let Err(e) = self.save_asset_registry() {
            log::warn!("Failed to save asset registry: {e}");
        }
    }

    /// The open scene `tab_id`.
    fn open_scene_by_tab(&self, tab_id: u64) -> Option<&OpenScene> {
        let index = self.scenes.find_by_tab_id(tab_id)?;
        self.scenes.get(index)
    }

    /// Reports that there is no scene to save.
    fn no_scene_to_save(&mut self) -> SaveOutcome {
        self.notify(NoticeLevel::Warn, "No scene to save");
        SaveOutcome::NoScene
    }
}
