//! The editor's tools over the picture of the game in the Viewport, while the editor has the
//! input (REQ-EDITOR-273, ADR-0130): the tools at the top left, the gizmo on the selection
//! where the game draws it, and a click that selects what the game draws under the pointer.
//!
//! They see the picture through the camera of the game in the frame shown
//! ([`View::of_game`]); a drag sends its edits to the game as one in the editor's picture does.

use crate::session::EditorSession;

use super::{controls, tool_keys, View, ViewportState};

/// Draws the tools over the game's picture in the pane of `response`, and carries out what the
/// pointer and the keys do with them.
pub(super) fn show(
    ui: &mut egui::Ui,
    response: &egui::Response,
    session: &mut EditorSession,
    state: &mut ViewportState,
) {
    let rect = response.rect;
    controls::show_tools(ui, rect, session);
    let Some(view) = View::of_game(rect, session) else {
        // No camera of the game to draw the gizmo with: a drag in progress ends.
        state.gizmo.stop(session);
        return;
    };
    let alt = ui.input(|input| input.modifiers.alt);
    let on_handle = state.gizmo.interact(ui, response, &view, session, alt);
    if response.clicked() && !alt && !on_handle {
        pick(ui, response, &view, session);
    }
    if response.hovered() && !ui.ctx().text_edit_focused() {
        tool_keys(ui, session);
    }
    state.gizmo.paint(&ui.painter_at(rect), &view, session);
}

/// Asks the game what is under the click, and selects it when the answer comes: alone, or
/// added to the selection or taken out of it with Ctrl (Cmd on macOS).
fn pick(ui: &egui::Ui, response: &egui::Response, view: &View, session: &mut EditorSession) {
    let Some(position) = response.interact_pointer_pos() else {
        return;
    };
    let toggle = ui.input(|input| input.modifiers.command);
    session.pick_in_game(view.ray(position), toggle);
}
