//! The context menu of the Viewport pane, opened with a right click.

use crate::session::{EditorSession, NewEntity};

use super::super::actions::copy_entities;
use super::markers::MarkerLink;
use super::{pick, View};

/// What the context menu remembers while it is open.
#[derive(Default)]
pub(super) struct MenuState {
    /// Whether the right click that opened the menu was on an entity.
    on_entity: bool,
    requested: Option<egui::Pos2>,
    opening: bool,
}

/// What the user chose in the menu.
enum Choice {
    Create(NewEntity),
    Duplicate,
    Copy,
    Paste,
    Delete,
    Focus,
    ResetCamera,
}

impl MenuState {
    /// Use the same context actions and multi-selection policy for a list choice.
    pub(super) fn open_for(
        &mut self,
        entity: uuid::Uuid,
        pane: &egui::Response,
        session: &mut EditorSession,
    ) {
        if !session.selection().contains(&entity) {
            session.set_selection(vec![entity]);
        }
        self.on_entity = true;
        self.requested = Some(
            pane.ctx
                .input(|i| i.pointer.interact_pos())
                .filter(|_| pane.ctx.input(|i| i.pointer.any_released()))
                .unwrap_or(pane.rect.center()),
        );
        self.opening = true;
        pane.ctx.request_repaint();
    }

    /// Opens the menu on a right click and carries out what is chosen in it. A right click
    /// on an entity that is not selected selects that entity only; one on empty space leaves
    /// the selection as it is.
    pub(super) fn show(
        &mut self,
        response: &egui::Response,
        (view, markers): (&View, &MarkerLink),
        session: &mut EditorSession,
    ) {
        if session.active_document().is_none() {
            return;
        }
        if response.secondary_clicked() {
            self.on_entity = select_under_pointer(response, (view, markers), session);
        }
        let mut choice = None;
        let on_entity = self.on_entity;
        let mut popup = egui::Popup::context_menu(response);
        if let Some(position) = self.requested {
            popup = popup.at_position(position);
        }
        if std::mem::take(&mut self.opening) {
            egui::Popup::open_id(&response.ctx, egui::Popup::default_response_id(response));
        }
        popup.show(|ui| choice = items(ui, session, on_entity));
        if !response.context_menu_opened() {
            self.requested = None;
        }
        if let Some(choice) = choice {
            apply(choice, session, &response.ctx);
        }
    }
}

/// Selects the entity under the pointer unless it is selected already. Returns whether
/// there is an entity under the pointer.
fn select_under_pointer(
    response: &egui::Response,
    (view, markers): (&View, &MarkerLink),
    session: &mut EditorSession,
) -> bool {
    let Some(position) = response.interact_pointer_pos() else {
        return false;
    };
    let Some(entity) = pick::entity_at(position, view, session, markers) else {
        return false;
    };
    if !session.selection().contains(&entity) {
        session.set_selection(vec![entity]);
    }
    true
}

/// Draws the items. The items that act on entities are there only when the menu was
/// opened on an entity.
fn items(ui: &mut egui::Ui, session: &EditorSession, on_entity: bool) -> Option<Choice> {
    let mut choice = None;
    let mut item = |ui: &mut egui::Ui, enabled: bool, label: &str, value: Choice| {
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            choice = Some(value);
        }
    };
    let editing = session.scene_editable();
    ui.menu_button("Create", |ui| {
        for kind in NewEntity::ALL {
            item(ui, editing, kind.label(), Choice::Create(kind));
        }
    });
    if on_entity {
        ui.separator();
        item(ui, editing, "Duplicate", Choice::Duplicate);
        item(ui, true, "Copy", Choice::Copy);
    }
    let can_paste = editing && !session.clipboard().is_empty();
    item(ui, can_paste, "Paste", Choice::Paste);
    if on_entity {
        ui.separator();
        item(ui, editing, "Delete", Choice::Delete);
    }
    ui.separator();
    let has_selection = !session.selection().is_empty();
    item(ui, has_selection, "Focus on Selection", Choice::Focus);
    item(ui, true, "Reset Camera", Choice::ResetCamera);
    choice
}

fn apply(choice: Choice, session: &mut EditorSession, ctx: &egui::Context) {
    match choice {
        Choice::Create(kind) => {
            session.create(kind);
        }
        Choice::Duplicate => {
            session.duplicate_selected();
        }
        Choice::Copy => copy_entities(session, ctx),
        Choice::Paste => {
            session.paste();
        }
        Choice::Delete => {
            session.delete_selected();
        }
        Choice::Focus => {
            session.focus_on_selection();
        }
        Choice::ResetCamera => session.camera.reset(),
    }
}
