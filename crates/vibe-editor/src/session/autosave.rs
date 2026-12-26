//! Autosave: a copy of each changed scene in a file of its own, and its recovery.
//!
//! The copy is written next to the scene file and never to the scene file itself, so the
//! user can still close a scene without its changes. The copies of a round are written on
//! a thread of their own (`autosave_round.rs`, REQ-EDITOR-285). A copy is removed when its
//! scene is saved or closed. One that is still there when the scene is opened was left by
//! a run of the editor that did not end in order, and is offered to the user.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vibe_scene::SceneDocument;

use crate::scene::OpenScene;

use super::autosave_round::{
    autosave_writing_path, remove_hidden, AutosaveDisk, CopyEnd, CopyWrite, Ended, Round,
};
use super::{EditorSession, NoticeLevel};

/// An open scene for which an autosaved copy was found; see
/// [`EditorSession::recoverable_scene`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoverableScene {
    /// The scene's tab id.
    pub tab_id: u64,
    /// The name the editor shows for the scene.
    pub name: String,
}

/// The file that holds the autosaved copy of the scene file `scene`: in the same folder,
/// with a dot before the name and `.autosave` after it, as `.level.vscene.autosave`.
#[must_use]
pub fn autosave_path(scene: &Path) -> PathBuf {
    let name = scene.file_name().unwrap_or_default().to_string_lossy();
    scene.with_file_name(format!(".{name}.autosave"))
}

/// Removes the autosaved copy of the scene file `scene`, if there is one, and a hidden file
/// that a round left beside it.
pub(super) fn remove_copy(scene: &Path) {
    let copy = autosave_path(scene);
    remove_hidden(&autosave_writing_path(&copy));
    if !copy.exists() {
        return;
    }
    if let Err(e) = std::fs::remove_file(&copy) {
        log::warn!("Failed to remove {}: {e}", copy.display());
    }
}

/// The copy of `scene`, which has a file, for a round to write.
fn copy_write(scene: &OpenScene) -> Result<CopyWrite, String> {
    let path = scene.path().ok_or("the scene has no file")?;
    let text = serde_json::to_string_pretty(scene.document()).map_err(|e| e.to_string())?;
    Ok(CopyWrite {
        name: scene.display_name().to_string(),
        copy: autosave_path(path),
        text,
    })
}

/// Reads the copy of the scene file `scene`, when it exists and can be read as a scene.
fn read_copy(scene: &Path) -> Option<SceneDocument> {
    let content = std::fs::read_to_string(autosave_path(scene)).ok()?;
    serde_json::from_str(&content).ok()
}

impl EditorSession {
    /// Whether autosave is on in the preferences.
    #[must_use]
    pub fn is_autosave_on(&self) -> bool {
        self.preferences.auto_save
    }

    /// Turns autosave on or off and saves the preferences. Turning it on starts a new
    /// interval.
    pub fn set_autosave(&mut self, on: bool) {
        self.preferences.auto_save = on;
        self.last_autosave = None;
        if let Err(e) = self.save_preferences() {
            log::warn!("Failed to save preferences: {e}");
        }
    }

    /// How long autosave waits between two rounds.
    #[must_use]
    pub fn autosave_interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.preferences.auto_save_interval_secs))
    }

    /// Sets how long autosave waits between two rounds and saves the preferences. The
    /// interval that runs is not started again: it ends earlier or later.
    pub fn set_autosave_interval(&mut self, interval: Duration) {
        let secs = u32::try_from(interval.as_secs()).unwrap_or(u32::MAX);
        self.preferences.auto_save_interval_secs = secs;
        if let Err(e) = self.save_preferences() {
            log::warn!("Failed to save preferences: {e}");
        }
    }

    /// Restarts the interval of the autosave at `ended`, the end of a save, or, without it,
    /// at the next check. The interval never starts earlier than it did.
    pub(super) fn restart_autosave_interval(&mut self, ended: Option<Instant>) {
        let Some(ended) = ended else {
            self.autosave_restart = true;
            return;
        };
        let last = self.last_autosave.map_or(ended, |last| last.max(ended));
        self.last_autosave = Some(last);
    }

    /// Starts a round that writes a copy of every scene that has unsaved changes and a file,
    /// when autosave is on, the editor is not in play mode, no round writes and the interval
    /// has passed. The scenes stay changed and their files are not written.
    ///
    /// The copies are written on a thread, as the scenes are now; their messages come when
    /// each write ends, which [`EditorSession::update_background_work`] notices. The
    /// interval is counted from the start of the last round, or from the end of the last
    /// save, whichever is later; when there was neither, from the first call. Returns
    /// `true` when a round started.
    pub fn autosave_if_due(&mut self, now: Instant) -> bool {
        self.update_autosave();
        if std::mem::take(&mut self.autosave_restart) {
            self.restart_autosave_interval(Some(now));
        }
        let editing = self.play_state.is_editing();
        if !self.preferences.auto_save || !editing || self.autosave_round.is_some() {
            return false;
        }
        // The interval starts at the first check, not at a save that never happened.
        let Some(last_autosave) = self.last_autosave else {
            self.last_autosave = Some(now);
            return false;
        };
        if now.duration_since(last_autosave) < self.autosave_interval() {
            return false;
        }
        let results: Vec<(String, Result<CopyWrite, String>)> = self
            .scenes
            .iter()
            .filter(|scene| scene.is_dirty() && scene.path().is_some())
            .map(|scene| (scene.display_name().to_string(), copy_write(scene)))
            .collect();
        if results.is_empty() {
            return false;
        }
        self.last_autosave = Some(now);
        let mut writes = Vec::new();
        for (name, result) in results {
            match result {
                Ok(write) => writes.push(write),
                Err(e) => self.autosave_failed(&name, &e),
            }
        }
        if writes.is_empty() {
            return false;
        }
        match Round::start(writes, Arc::clone(&self.disks.autosave)) {
            Ok(round) => {
                self.autosave_round = Some(round);
                true
            }
            Err(e) => {
                self.autosave_failed("the open scenes", &e.to_string());
                false
            }
        }
    }

    /// Whether a round of autosave writes its copies.
    #[must_use]
    pub fn autosave_writing(&self) -> bool {
        self.autosave_round.is_some()
    }

    /// Waits for the round of autosave that writes, if one does, and gives the messages of
    /// its copies.
    pub fn wait_for_autosave(&mut self) {
        if let Some(mut round) = self.autosave_round.take() {
            let ends = round.wait();
            self.report_copies(ends);
        }
    }

    /// Stops the round of autosave that writes, if one does, before its next write or
    /// rename, and waits for it: for an exit (REQ-EDITOR-285, criterion 8).
    pub fn stop_autosave(&mut self) {
        self.autosave_round = None;
    }

    /// Lets autosave write its copies with `disk`: for a test that holds a write back or
    /// makes it fail.
    pub fn set_autosave_disk(&mut self, disk: Arc<dyn AutosaveDisk>) {
        self.disks.autosave = disk;
    }

    /// Gives the messages of the copies whose write ended, and forgets the round once it
    /// is over. Never waits.
    pub(super) fn update_autosave(&mut self) {
        let Some(round) = self.autosave_round.as_mut() else {
            return;
        };
        let (ends, over) = round.take_ends();
        if over {
            self.autosave_round = None;
        }
        self.report_copies(ends);
    }

    /// The message, or the error, of each copy whose write ended (REQ-EDITOR-046,
    /// criterion 6). A copy that was dropped, because its scene was saved or closed, has
    /// none.
    fn report_copies(&mut self, ends: Vec<Ended>) {
        for (name, copy, end) in ends {
            match end {
                CopyEnd::Written => {
                    let copy = copy.display();
                    self.notify(
                        NoticeLevel::Info,
                        format!("Autosaved a copy of {name}: {copy}"),
                    );
                }
                CopyEnd::Failed(reason) => self.autosave_failed(&name, &reason),
                CopyEnd::Dropped => {}
            }
        }
    }

    fn autosave_failed(&mut self, name: &str, reason: &str) {
        let message = format!("Autosave of {name} failed: {reason}");
        self.notify(NoticeLevel::Error, message);
    }

    /// Removes the autosaved copy of the scene file `scene`, whose scene was saved or
    /// closed, and makes sure that the round that writes leaves none of it, whenever it
    /// ends (REQ-EDITOR-285, criteria 6 and 7).
    pub(super) fn drop_autosave(&self, scene: &Path) {
        if let Some(round) = &self.autosave_round {
            round.void(&autosave_path(scene));
        }
        remove_copy(scene);
    }

    /// Looks for an autosaved copy of the scene `tab_id`, which was just opened from its
    /// file, and offers it when it differs from the file. A copy that equals the file is
    /// removed.
    pub(super) fn look_for_autosave(&mut self, tab_id: u64) {
        let Some(scene) = self.scenes.iter().find(|scene| scene.tab_id() == tab_id) else {
            return;
        };
        let Some(path) = scene.path().map(Path::to_path_buf) else {
            return;
        };
        if scene.is_dirty() || self.autosave_offers.contains(&tab_id) {
            return;
        }
        let Some(copy) = read_copy(&path) else {
            return;
        };
        let same = serde_json::to_value(&copy).ok() == serde_json::to_value(scene.document()).ok();
        if same {
            remove_copy(&path);
        } else {
            self.autosave_offers.push(tab_id);
        }
    }

    /// The first open scene for which an autosaved copy waits for an answer:
    /// [`EditorSession::recover_autosave`] or [`EditorSession::discard_autosave`].
    #[must_use]
    pub fn recoverable_scene(&self) -> Option<RecoverableScene> {
        self.autosave_offers.iter().find_map(|&tab_id| {
            let scene = self.scenes.iter().find(|scene| scene.tab_id() == tab_id)?;
            Some(RecoverableScene {
                tab_id,
                name: scene.display_name().to_string(),
            })
        })
    }

    /// Replaces the content of the scene `tab_id` with its autosaved copy. The scene then has
    /// unsaved changes and an empty undo history; the copy stays until the scene is saved or
    /// closed. Returns `false` when there is no offer for the scene or the copy cannot be
    /// read; the offer is withdrawn either way.
    pub fn recover_autosave(&mut self, tab_id: u64) -> bool {
        if !self.take_offer(tab_id) {
            return false;
        }
        let Some(index) = self.scenes.find_by_tab_id(tab_id) else {
            return false;
        };
        let Some(scene) = self.scenes.get_mut(index) else {
            return false;
        };
        let Some(mut copy) = scene.path().and_then(read_copy) else {
            let name = scene.display_name().to_string();
            self.notify(
                NoticeLevel::Error,
                format!("The autosaved copy of {name} cannot be read"),
            );
            return false;
        };
        // The scene keeps the name of its file.
        copy.name.clone_from(&scene.document().name);
        *scene.document_mut() = copy;
        scene.clear_selection();
        scene.clear_history();
        scene.mark_dirty();
        let name = scene.display_name().to_string();
        self.notify(
            NoticeLevel::Info,
            format!("Recovered the autosaved changes of {name}"),
        );
        true
    }

    /// Removes the autosaved copy of the scene `tab_id` and leaves the scene as its file has
    /// it. Returns `false` when there is no offer for the scene.
    pub fn discard_autosave(&mut self, tab_id: u64) -> bool {
        if !self.take_offer(tab_id) {
            return false;
        }
        let path = self.scenes.iter().find(|scene| scene.tab_id() == tab_id);
        if let Some(path) = path.and_then(OpenScene::path) {
            remove_copy(path);
        }
        true
    }

    /// Removes the autosaved copies of every open scene, also those that the round that
    /// writes would leave. For an exit in order: the user has saved each scene or chosen
    /// not to.
    pub fn remove_autosaves(&mut self) {
        self.autosave_offers.clear();
        for scene in self.scenes.iter() {
            if let Some(path) = scene.path() {
                self.drop_autosave(path);
            }
        }
    }

    /// Withdraws the offer for `tab_id`. Returns whether there was one.
    fn take_offer(&mut self, tab_id: u64) -> bool {
        let before = self.autosave_offers.len();
        self.autosave_offers.retain(|&offered| offered != tab_id);
        self.autosave_offers.len() < before
    }
}
