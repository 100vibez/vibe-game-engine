//! The context menu of a row and of the space under the rows (REQ-EDITOR-010), and the items
//! of the Create menu, which the Add button of the header opens too (REQ-EDITOR-116).

use egui::Response;
use uuid::Uuid;

use crate::session::NewEntity;

use super::Action;

/// Opens the context menu of `entity`, or of no entity, on a right click on `response`.
pub(super) fn attach(
    response: &Response,
    entity: Option<Uuid>,
    can_paste: bool,
    actions: &mut Vec<Action>,
) {
    response.context_menu(|ui| context_menu(ui, entity, can_paste, actions));
}

/// The items that add an entity: one per choice of [`NewEntity`].
pub(super) fn create_items(ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    // Every item is drawn: `filter` runs for all of them before the last is taken.
    let clicked = |kind: &NewEntity| ui.button(kind.label()).clicked();
    let chosen = NewEntity::ALL.into_iter().filter(clicked).last();
    actions.extend(chosen.map(Action::Create));
}

/// The context menu of a row (`entity` is set) or of the space under the rows.
fn context_menu(
    ui: &mut egui::Ui,
    entity: Option<Uuid>,
    can_paste: bool,
    actions: &mut Vec<Action>,
) {
    ui.menu_button("Create", |ui| create_items(ui, actions));
    if let Some(id) = entity {
        ui.separator();
        if ui.button("Rename").clicked() {
            actions.push(Action::StartRename(id));
        }
        if ui.button("Duplicate").clicked() {
            actions.push(Action::Duplicate);
        }
        if ui.button("Copy").clicked() {
            actions.push(Action::Copy);
        }
    }
    let paste = egui::Button::new("Paste");
    if ui.add_enabled(can_paste, paste).clicked() {
        actions.push(Action::Paste);
    }
    if entity.is_some() {
        ui.separator();
        if ui.button("Delete").clicked() {
            actions.push(Action::Delete);
        }
    }
}
