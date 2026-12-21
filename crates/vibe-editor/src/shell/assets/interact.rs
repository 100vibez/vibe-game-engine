//! What a tile of the grid and a row of the list do, alike: a click selects a file, a double
//! click opens, a right click opens the context menu, and model and scene files can be
//! dragged to the Viewport pane.

use std::path::Path;

use egui::{Rect, Role, Sense, Ui, WidgetInfo};

use super::kind::describe;
use super::kind::AssetKind;
use super::scan::{self, Entry};
use super::{Action, DraggedAsset};

/// The response of a tile or a row.
pub(super) struct EntryResponse {
    response: egui::Response,
}

impl EntryResponse {
    /// Whether the pointer is over it.
    pub(super) fn hovered(&self) -> bool {
        self.response.hovered()
    }

    /// Turns what the user did to `entry` into actions.
    pub(super) fn act(
        self,
        ui: &Ui,
        entry: &Entry,
        root: &Path,
        selected: bool,
        actions: &mut Vec<Action>,
        reason: Option<&str>,
    ) {
        if self.response.has_focus() {
            ui.painter().rect_stroke(
                self.response.rect,
                2.,
                (2., crate::shell::theme::tokens::TEXT_PRIMARY),
                egui::StrokeKind::Inside,
            );
        }
        let mut tip = tooltip(entry, root);
        if let Some(reason) = reason {
            tip.push('\n');
            tip.push_str(reason);
        }
        let response = self.response.on_hover_text(tip);
        if response.has_focus() && !response.hovered() {
            if let Some(reason) = reason {
                response.show_tooltip_text(reason);
            }
        }
        let is_file = entry.kind != AssetKind::Folder;
        if response.double_clicked() {
            actions.push(Action::Open(entry.clone()));
        } else if response.clicked() && is_file {
            actions.push(Action::Select(entry.path.clone()));
        }
        if response.secondary_clicked() && is_file && !selected {
            actions.push(Action::Select(entry.path.clone()));
        }
        response.context_menu(|ui| entry_menu(ui, entry, actions));
        let dragged = match entry.kind {
            AssetKind::Model => Some(DraggedAsset::Model(entry.path.clone())),
            AssetKind::Scene => Some(DraggedAsset::Scene(entry.path.clone())),
            _ => None,
        };
        if let Some(dragged) = dragged.filter(|_| response.drag_started()) {
            response.dnd_set_drag_payload(dragged);
        }
    }
}

/// The response of the tile or row of `entry` over `rect`, with its accessible name: the
/// file's name with its extension.
pub(super) fn entry_response(ui: &Ui, rect: Rect, entry: &Entry, selected: bool) -> EntryResponse {
    let sense = if matches!(entry.kind, AssetKind::Model | AssetKind::Scene) {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let id = ui.scope_id().with(("assets_entry", &entry.path));
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &entry.name));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    EntryResponse { response }
}

/// The tooltip: the whole name, the kind and the path inside the content folder.
fn tooltip(entry: &Entry, root: &Path) -> String {
    let relative = entry.path.strip_prefix(root).unwrap_or(&entry.path);
    format!(
        "{}\n{} · {}",
        entry.name,
        describe(&entry.path, entry.kind),
        relative.display()
    )
}

/// The context menu of a file or folder. Open is offered for what can be opened: scenes and
/// folders.
fn entry_menu(ui: &mut Ui, entry: &Entry, actions: &mut Vec<Action>) {
    if matches!(entry.kind, AssetKind::Folder | AssetKind::Scene) && ui.button("Open").clicked() {
        actions.push(Action::Open(entry.clone()));
    }
    if ui.button("Copy Path").clicked() {
        actions.push(Action::CopyPath(entry.path.clone()));
    }
    if ui.button("Show in File Manager").clicked() {
        let folder = scan::file_manager_folder(&entry.path, entry.kind);
        actions.push(Action::ShowInFileManager(folder));
    }
}
