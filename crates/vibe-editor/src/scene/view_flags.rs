//! What the user hid in the viewport of a scene and what it cannot select there
//! (REQ-EDITOR-113, REQ-EDITOR-114; ADR-0053).
//!
//! These are states of the editor's view, not of the scene: a game draws a hidden entity and
//! can use a locked one. They are kept with the open scene for as long as it is open, are not
//! written to its file, add no step of undo and do not mark the scene as changed.

use std::collections::HashSet;

use uuid::Uuid;

/// The entities that the user hid in the viewport, and those that it cannot select there.
///
/// Each set holds the entities that were toggled themselves; an entity under one of them
/// follows it (see [`crate::session::EditorSession::is_shown_in_viewport`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewFlags {
    hidden: HashSet<Uuid>,
    locked: HashSet<Uuid>,
}

impl ViewFlags {
    /// Whether the user hid `id` itself.
    #[must_use]
    pub fn is_hidden(&self, id: Uuid) -> bool {
        self.hidden.contains(&id)
    }

    /// Whether the user locked `id` itself.
    #[must_use]
    pub fn is_locked(&self, id: Uuid) -> bool {
        self.locked.contains(&id)
    }

    /// Whether any entity is hidden.
    #[must_use]
    pub fn hides_any(&self) -> bool {
        !self.hidden.is_empty()
    }

    /// Hides `id`, or shows it again.
    pub fn set_hidden(&mut self, id: Uuid, hidden: bool) {
        set(&mut self.hidden, id, hidden);
    }

    /// Locks `id`, or unlocks it.
    pub fn set_locked(&mut self, id: Uuid, locked: bool) {
        set(&mut self.locked, id, locked);
    }
}

fn set(ids: &mut HashSet<Uuid>, id: Uuid, on: bool) {
    if on {
        ids.insert(id);
    } else {
        ids.remove(&id);
    }
}
