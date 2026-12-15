//! The Hierarchy pane: the entities of the active scene as a tree (`docs/editor/design.md`,
//! "Hierarchy").
//!
//! A header with the search and the Add button, then a row per entity over the full width of
//! the pane: the caret of its children, the icon of its kind, its name, and at the right the
//! eye and the lock of the viewport. Rows select, rename, move by dragging and open a context
//! menu. The pane draws its own margins, so that rows and their selection reach its edges.

mod drop;
mod empty;
mod header;
mod keys;
mod kind;
mod menu;
mod paint;
mod row;
mod rows;
mod tree;

/// The kind of an entity, which the markers of the viewport show too (REQ-EDITOR-147).
pub(super) use kind::{is_sensor, Kind, CHARACTERS, COLLIDERS};

use std::collections::HashSet;
use std::path::PathBuf;

use uuid::Uuid;

use crate::session::{EditorSession, NewEntity};

use super::actions::copy_entities;
use super::reveal::Reveal;
use super::theme::tokens;

/// What the Hierarchy pane remembers between frames.
#[derive(Default)]
pub(super) struct HierarchyState {
    /// Entities whose children are hidden.
    collapsed: HashSet<Uuid>,
    /// The row the next Shift + click extends the selection from.
    anchor: Option<Uuid>,
    /// The entity being renamed, if any.
    rename: Option<Rename>,
    /// The text of the search field.
    search: String,
    /// Whether the search field takes the keyboard focus in the next frame.
    focus_search: bool,
    /// Whether the pane has the focus: the last click of the pointer was in it.
    focused: bool,
    /// The selection of the last frame, to see when another pane changed it.
    seen_selection: Vec<Uuid>,
    /// The row to scroll to in the next frame, and how.
    scroll_to: Option<(Uuid, Reveal)>,
}

struct Rename {
    id: Uuid,
    text: String,
    /// The text field takes the keyboard focus on its first frame.
    focus_requested: bool,
}

/// What the user did to the pane this frame. Applied after the pane is drawn.
enum Action {
    Select(Vec<Uuid>),
    Toggle(Uuid),
    StartRename(Uuid),
    CommitRename,
    CancelRename,
    Reparent(Vec<Uuid>, Option<Uuid>),
    /// Put the entities under a parent, before an entity or at the end.
    Move(Vec<Uuid>, Option<Uuid>, Option<Uuid>),
    SetHidden(Uuid, bool),
    SetLocked(Uuid, bool),
    AddModel(PathBuf),
    Create(NewEntity),
    Duplicate,
    Copy,
    Paste,
    Delete,
}

/// Draws the Hierarchy pane.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession, state: &mut HierarchyState) {
    // The pane gives a margin; rows reach its edges, so the pane takes the whole body.
    let margin = egui::vec2(tokens::PANE_MARGIN_X, tokens::PANE_MARGIN_Y);
    let body = ui.max_rect().expand2(margin);
    let builder = egui::UiBuilder::new().max_rect(body);
    ui.scope_builder(builder, |ui| {
        ui.set_clip_rect(body.intersect(ui.clip_rect().expand2(margin)));
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        state.follow_focus(ui, body);
        contents(ui, body, session, state);
    });
}

fn contents(
    ui: &mut egui::Ui,
    body: egui::Rect,
    session: &mut EditorSession,
    state: &mut HierarchyState,
) {
    let Some(document) = session.active_document() else {
        empty::no_scene(ui);
        return;
    };
    let mut actions = Vec::new();
    header::show(ui, state, &mut actions);
    state.reveal_new_selection(session);
    let search = state.search.trim().to_lowercase();
    let filter = rows::Filter {
        collapsed: &state.collapsed,
        search: &search,
        flags: session.view_flags(),
        types: session.component_types(),
    };
    let rows = rows::rows(document, &filter);
    tree::show(ui, session, state, &rows, &mut actions);
    let selection = session.selection();
    keys::handle(ui, body, &rows, selection, state, &mut actions);
    for action in actions {
        apply(action, session, state, ui.ctx());
    }
}

impl HierarchyState {
    /// The pane takes the focus with a click in it and loses it with a click elsewhere.
    fn follow_focus(&mut self, ui: &egui::Ui, body: egui::Rect) {
        let pressed = ui.input(|input| {
            let pressed = input.pointer.any_pressed();
            pressed.then(|| input.pointer.interact_pos()).flatten()
        });
        if let Some(position) = pressed {
            self.focused = body.contains(position);
        }
    }

    /// When the selection changed in another pane, shows its first entity: its ancestors
    /// are expanded and the tree scrolls it to the middle, unless it shows with room around
    /// it already.
    fn reveal_new_selection(&mut self, session: &EditorSession) {
        let selection = session.selection();
        if selection == self.seen_selection.as_slice() {
            return;
        }
        self.seen_selection = selection.to_vec();
        if self.focused {
            return;
        }
        let (Some(&first), Some(document)) = (selection.first(), session.active_document()) else {
            return;
        };
        let mut parent = document.get_entity(first).and_then(|entity| entity.parent);
        for _ in 0..document.entities.len() {
            let Some(id) = parent else {
                break;
            };
            self.collapsed.remove(&id);
            parent = document.get_entity(id).and_then(|entity| entity.parent);
        }
        self.scroll_to = Some((first, Reveal::Middle));
    }

    /// Hides the children of `id` when they are shown, and shows them when they are hidden.
    fn toggle_collapsed(&mut self, id: Uuid) {
        if !self.collapsed.remove(&id) {
            self.collapsed.insert(id);
        }
    }
}

fn apply(
    action: Action,
    session: &mut EditorSession,
    state: &mut HierarchyState,
    ctx: &egui::Context,
) {
    match action {
        Action::Select(ids) => session.set_selection(ids),
        Action::Toggle(id) => session.toggle_selection(id),
        Action::StartRename(id) => start_rename(id, session, state),
        Action::CommitRename => commit_rename(session, state),
        Action::CancelRename => state.rename = None,
        Action::Reparent(ids, parent) => {
            session.reparent(&ids, parent);
            // Show the entities where they went.
            if let Some(parent) = parent {
                state.collapsed.remove(&parent);
            }
        }
        Action::Move(ids, parent, before) => {
            session.move_entities(&ids, parent, before);
            if let Some(parent) = parent {
                state.collapsed.remove(&parent);
            }
        }
        Action::SetHidden(id, hidden) => session.set_hidden(id, hidden),
        Action::SetLocked(id, locked) => session.set_locked(id, locked),
        Action::AddModel(path) => {
            session.add_model(&path, glam::Vec3::ZERO);
        }
        Action::Create(kind) => {
            session.create(kind);
        }
        Action::Duplicate => {
            session.duplicate_selected();
        }
        Action::Copy => copy_entities(session, ctx),
        Action::Paste => {
            session.paste();
        }
        Action::Delete => {
            session.delete_selected();
        }
    }
}

fn start_rename(id: Uuid, session: &mut EditorSession, state: &mut HierarchyState) {
    let Some(entity) = session
        .active_document()
        .and_then(|document| document.get_entity(id))
    else {
        return;
    };
    state.rename = Some(Rename {
        id,
        text: entity.name.clone(),
        focus_requested: false,
    });
    session.set_selection(vec![id]);
}

fn commit_rename(session: &mut EditorSession, state: &mut HierarchyState) {
    let Some(rename) = state.rename.take() else {
        return;
    };
    let Some(old_name) = session
        .active_document()
        .and_then(|document| document.get_entity(rename.id))
        .map(|entity| entity.name.clone())
    else {
        return;
    };
    session.rename_entity(rename.id, old_name, rename.text);
}
