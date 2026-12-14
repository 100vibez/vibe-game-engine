//! Autosave: a copy of each changed scene in a file of its own, and its recovery.
//!
//! The copy is written next to the scene file and never to the scene file itself, so the
//! user can still close a scene without its changes. A copy is removed when its scene is
//! saved or closed. One that is still there when the scene is opened was left by a run of
//! the editor that did not end in order, and is offered to the user.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use vibe_scene::SceneDocument;

use crate::scene::OpenScene;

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

/// Removes the autosaved copy of the scene file `scene`, if there is one.
pub(super) fn remove_copy(scene: &Path) {
    let copy = autosave_path(scene);
    if !copy.exists() {
        return;
    }
    if let Err(e) = std::fs::remove_file(&copy) {
        log::warn!("Failed to remove {}: {e}", copy.display());
    }
}

/// Writes the copy of `scene`, which has a file. Returns the path of the copy.
fn write_copy(scene: &OpenScene) -> Result<PathBuf, String> {
    let path = scene.path().ok_or("the scene has no file")?;
    let copy = autosave_path(path);
    let content = serde_json::to_string_pretty(scene.document()).map_err(|e| e.to_string())?;
    std::fs::write(&copy, content).map_err(|e| e.to_string())?;
    Ok(copy)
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

    /// Writes a copy of every scene that has unsaved changes and a file, when autosave is on
    /// and its interval has passed. The scenes stay changed and their files are not written.
    ///
    /// The interval is counted from the last save or autosave; when there was none, from the
    /// first call. Nothing is written in play mode. Returns `true` when a copy was written.
    pub fn autosave_if_due(&mut self, now: Instant) -> bool {
        if !self.preferences.auto_save || !self.play_state.is_editing() {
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
        let results: Vec<(String, Result<PathBuf, String>)> = self
            .scenes
            .iter()
            .filter(|scene| scene.is_dirty() && scene.path().is_some())
            .map(|scene| (scene.display_name().to_string(), write_copy(scene)))
            .collect();
        if results.is_empty() {
            return false;
        }
        self.last_autosave = Some(now);
        let mut written = false;
        for (name, result) in results {
            match result {
                Ok(copy) => {
                    written = true;
                    let copy = copy.display();
                    self.notify(
                        NoticeLevel::Info,
                        format!("Autosaved a copy of {name}: {copy}"),
                    );
                }
                Err(e) => self.notify(
                    NoticeLevel::Error,
                    format!("Autosave of {name} failed: {e}"),
                ),
            }
        }
        written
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
        if self.switching_project() || !self.take_offer(tab_id) {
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

    /// Removes the autosaved copies of every open scene. For an exit in order: the user has
    /// saved each scene or chosen not to.
    pub fn remove_autosaves(&mut self) {
        self.autosave_offers.clear();
        for scene in self.scenes.iter() {
            if let Some(path) = scene.path() {
                remove_copy(path);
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
