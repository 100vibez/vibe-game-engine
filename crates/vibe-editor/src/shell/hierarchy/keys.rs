//! The keys of the pane while it has the focus (REQ-EDITOR-118): F2 renames, the arrows move
//! the selection and open and close rows, and Ctrl + F (Cmd + F on macOS) goes to the search.

use egui::{Key, KeyboardShortcut, Modifiers};
use uuid::Uuid;

use super::rows::Row;
use super::{Action, HierarchyState};
use crate::shell::reveal::Reveal;

/// Takes the keys meant for the pane. `body` is the pane's rect; Ctrl + F also works while
/// the pointer is over it.
pub(super) fn handle(
    ui: &egui::Ui,
    body: egui::Rect,
    rows: &[Row],
    selection: &[Uuid],
    state: &mut HierarchyState,
    actions: &mut Vec<Action>,
) {
    let pointer_in = ui.rect_contains_pointer(body);
    let find = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
    if (state.focused || pointer_in) && ui.input_mut(|input| input.consume_shortcut(&find)) {
        state.focus_search = true;
        state.focused = true;
    }
    let typing = ui.ctx().text_edit_focused();
    if !state.focused || typing || state.rename.is_some() {
        return;
    }
    let pressed = |key: Key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
    let current = selection
        .last()
        .and_then(|id| rows.iter().position(|row| row.id == *id));
    if pressed(Key::F2) {
        if let [only] = selection {
            actions.push(Action::StartRename(*only));
        }
    } else if pressed(Key::ArrowDown) {
        let next = current.map_or(0, |index| (index + 1).min(rows.len().saturating_sub(1)));
        select(rows.get(next), state, actions);
    } else if pressed(Key::ArrowUp) {
        let previous = current.map_or(0, |index| index.saturating_sub(1));
        select(rows.get(previous), state, actions);
    } else if pressed(Key::ArrowRight) {
        if let Some(index) = current {
            open_or_enter(rows, index, state, actions);
        }
    } else if pressed(Key::ArrowLeft) {
        if let Some(index) = current {
            close_or_leave(rows, index, state, actions);
        }
    }
}

/// Selects the entity of `row` alone and scrolls to it.
fn select(row: Option<&Row>, state: &mut HierarchyState, actions: &mut Vec<Action>) {
    let Some(row) = row else {
        return;
    };
    state.anchor = Some(row.id);
    state.scroll_to = Some((row.id, Reveal::Near));
    actions.push(Action::Select(vec![row.id]));
}

/// Right: shows the children of a closed row, or goes to the first child of an open one.
fn open_or_enter(
    rows: &[Row],
    index: usize,
    state: &mut HierarchyState,
    actions: &mut Vec<Action>,
) {
    let row = &rows[index];
    if !row.has_children {
        return;
    }
    if !row.expanded {
        state.collapsed.remove(&row.id);
        return;
    }
    let child = rows.get(index + 1).filter(|child| child.depth > row.depth);
    select(child, state, actions);
}

/// Left: hides the children of an open row, or goes to the parent.
fn close_or_leave(
    rows: &[Row],
    index: usize,
    state: &mut HierarchyState,
    actions: &mut Vec<Action>,
) {
    let row = &rows[index];
    if row.has_children && row.expanded && state.search.trim().is_empty() {
        state.collapsed.insert(row.id);
        return;
    }
    let parent = rows[..index]
        .iter()
        .rev()
        .find(|above| above.depth < row.depth);
    select(parent, state, actions);
}
