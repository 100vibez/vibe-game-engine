//! Hiding entities in the viewport and locking them against selection there
//! (REQ-EDITOR-113, REQ-EDITOR-114; ADR-0053).
//!
//! The flags belong to the open scene ([`crate::scene::ViewFlags`]) and change only what the
//! editor's viewport shows and what a click in it selects: the scene, its file and a game
//! that runs it are not changed.

use std::borrow::Cow;

use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::scene::ViewFlags;

use super::EditorSession;

impl EditorSession {
    /// Whether the user hid `id` itself in the viewport of the active scene.
    #[must_use]
    pub fn is_hidden(&self, id: Uuid) -> bool {
        self.view_flags().is_some_and(|flags| flags.is_hidden(id))
    }

    /// Whether the user locked `id` itself in the viewport of the active scene.
    #[must_use]
    pub fn is_locked(&self, id: Uuid) -> bool {
        self.view_flags().is_some_and(|flags| flags.is_locked(id))
    }

    /// Hides `id` in the viewport of the active scene, with what is under it, or shows it
    /// again. It adds no step of undo and does not mark the scene as changed.
    pub fn set_hidden(&mut self, id: Uuid, hidden: bool) {
        if let Some(flags) = self.view_flags_mut() {
            flags.set_hidden(id, hidden);
        }
    }

    /// Locks `id` in the viewport of the active scene, with what is under it, so that a
    /// click there does not select it, or unlocks it. It adds no step of undo and does not
    /// mark the scene as changed.
    pub fn set_locked(&mut self, id: Uuid, locked: bool) {
        if let Some(flags) = self.view_flags_mut() {
            flags.set_locked(id, locked);
        }
    }

    /// Whether the viewport shows `id`: neither it nor one of its ancestors is hidden.
    #[must_use]
    pub fn is_shown_in_viewport(&self, id: Uuid) -> bool {
        !self.any_in_line(id, ViewFlags::is_hidden)
    }

    /// Whether a click in the viewport can select `id`: neither it nor one of its ancestors
    /// is locked.
    #[must_use]
    pub fn is_selectable_in_viewport(&self, id: Uuid) -> bool {
        !self.any_in_line(id, ViewFlags::is_locked)
    }

    /// The active scene as the viewport draws it: a hidden entity is not enabled, so that
    /// neither it nor what is under it is drawn. The scene itself when nothing is hidden.
    #[must_use]
    pub fn viewport_document(&self) -> Option<Cow<'_, SceneDocument>> {
        let document = self.active_document()?;
        let flags = self.view_flags()?;
        if !flags.hides_any() {
            return Some(Cow::Borrowed(document));
        }
        let mut shown = document.clone();
        for entity in &mut shown.entities {
            if flags.is_hidden(entity.id) {
                entity.enabled = false;
            }
        }
        Some(Cow::Owned(shown))
    }

    /// Whether `test` holds for `id` or for one of its ancestors in the active scene.
    fn any_in_line(&self, id: Uuid, test: fn(&ViewFlags, Uuid) -> bool) -> bool {
        let (Some(document), Some(flags)) = (self.active_document(), self.view_flags()) else {
            return false;
        };
        let mut current = Some(id);
        // A chain is no longer than the scene; the limit ends a chain that is a circle.
        for _ in 0..=document.entities.len() {
            let Some(at) = current else {
                return false;
            };
            if test(flags, at) {
                return true;
            }
            current = document.get_entity(at).and_then(|entity| entity.parent);
        }
        false
    }

    /// What the user hid and locked in the viewport of the active scene.
    #[must_use]
    pub fn view_flags(&self) -> Option<&ViewFlags> {
        self.scenes.active_scene().map(|scene| scene.view_flags())
    }

    fn view_flags_mut(&mut self) -> Option<&mut ViewFlags> {
        self.scenes
            .active_scene_mut()
            .map(|scene| scene.view_flags_mut())
    }
}
