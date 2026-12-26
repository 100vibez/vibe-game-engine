//! What a tile of the grid and a row of the list do, alike: a click selects a file, a double
//! click opens, a right click opens the context menu, and an asset can be dragged:
//! onto a folder, which moves it, and models and scenes to the Viewport pane too.

use std::path::Path;

use egui::{Rect, Role, Sense, Ui, WidgetInfo};

use super::kind::describe;
use super::kind::AssetKind;
use super::scan::{self, Entry};
use super::{Action, AssetRequest, DraggedAsset};
use crate::session::move_asset::is_asset;
use crate::shell::actions::Action as MenuAction;
use crate::shell::theme::tokens;

/// The response of a tile or a row.
pub(super) struct EntryResponse {
    response: egui::Response,
}

impl EntryResponse {
    /// Whether the pointer is over it.
    pub(super) fn hovered(&self) -> bool {
        self.response.hovered()
    }

    /// Scrolls it into view.
    pub(super) fn reveal(&self) {
        self.response.scroll_to_me(None);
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
            _ => is_asset(&entry.path).then(|| DraggedAsset::Other(entry.path.clone())),
        };
        if entry.kind == AssetKind::Folder {
            accept_file(&response, &entry.path, actions);
        }
        if let Some(dragged) = dragged.filter(|_| response.drag_started()) {
            response.dnd_set_drag_payload(dragged);
        }
    }
}

/// The response of the tile or row of `entry` over `rect`, with its accessible name: the
/// file's name with its extension.
pub(super) fn entry_response(ui: &Ui, rect: Rect, entry: &Entry, selected: bool) -> EntryResponse {
    let sense = if entry.kind != AssetKind::Folder && is_asset(&entry.path) {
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

/// Lets a file be dropped on `response`, which shows `folder`: it moves there. The folder has an
/// outline while a file from elsewhere is over it.
pub(super) fn accept_file(response: &egui::Response, folder: &Path, actions: &mut Vec<Action>) {
    let is_elsewhere = |file: &DraggedAsset| file.path().parent() != Some(folder);
    let hovered = response.dnd_hover_payload::<DraggedAsset>();
    if hovered.as_deref().is_some_and(is_elsewhere) {
        let ring = egui::Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        let painter = response.ctx.layer_painter(response.layer_id);
        let painter = painter.with_clip_rect(response.interact_rect);
        let inside = egui::StrokeKind::Inside;
        painter.rect_stroke(response.rect, tokens::RADIUS_FIELD, ring, inside);
    }
    let dropped = response.dnd_release_payload::<DraggedAsset>();
    if let Some(file) = dropped.filter(|file| is_elsewhere(file)) {
        let request = AssetRequest::Into(file.path().to_owned(), folder.to_owned());
        actions.push(Action::Ask(request));
    }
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
pub(super) fn entry_menu(ui: &mut Ui, entry: &Entry, actions: &mut Vec<Action>) {
    if matches!(entry.kind, AssetKind::Folder | AssetKind::Scene) && ui.button("Open").clicked() {
        actions.push(Action::Open(entry.clone()));
    }
    if entry.kind == AssetKind::Folder {
        new_folder_item(ui, &entry.path, actions);
    }
    if entry.kind != AssetKind::Folder && is_asset(&entry.path) {
        let rename = egui::Button::new("Rename...").shortcut_text("F2");
        if ui.add(rename).clicked() {
            let request = AssetRequest::Rename(entry.path.clone());
            actions.push(Action::Ask(request));
        }
        if item(ui, "Duplicate", MenuAction::Duplicate) {
            actions.push(Action::Duplicate(entry.path.clone()));
        }
        if crate::trash::IS_SUPPORTED && item(ui, "Delete...", MenuAction::Delete) {
            let request = AssetRequest::Delete(entry.path.clone());
            actions.push(Action::Ask(request));
        }
    }
    if ui.button("Copy Path").clicked() {
        actions.push(Action::CopyPath(entry.path.clone()));
    }
    if ui.button("Show in File Manager").clicked() {
        let folder = scan::file_manager_folder(&entry.path, entry.kind);
        actions.push(Action::ShowInFileManager(folder));
    }
}

/// The item that makes a new folder in `parent`.
pub(super) fn new_folder_item(ui: &mut Ui, parent: &Path, actions: &mut Vec<Action>) {
    if ui.button("New Folder...").clicked() {
        let request = AssetRequest::NewFolder(parent.to_owned());
        actions.push(Action::Ask(request));
    }
}

/// An item of the menu that `action` of the menu bar does too for the file that is selected.
/// Shows its key, and gives whether the item was clicked.
fn item(ui: &mut Ui, text: &str, action: MenuAction) -> bool {
    let shortcut = action.shortcut();
    let shortcut = shortcut.map(|shortcut| ui.ctx().format_shortcut(&shortcut));
    let button = egui::Button::new(text).shortcut_text(shortcut.unwrap_or_default());
    ui.add(button).clicked()
}
