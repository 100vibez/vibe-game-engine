//! The grid of the Assets pane: one tile per folder or file, with its context menu. Model
//! and scene tiles can be dragged to the Viewport pane.

use std::path::Path;

use super::scan::{self, AssetKind, Entry, TypeFilter};
use super::thumbnails::Thumbnails;
use super::{Action, Content, DraggedAsset};

/// The size of a tile, in points.
const TILE_SIZE: egui::Vec2 = egui::vec2(88.0, 96.0);
/// The size of the picture or the coloured square of a tile, in points.
const ICON_SIZE: f32 = 64.0;
/// The space around the icon and the name inside a tile, in points.
const TILE_PADDING: f32 = 4.0;

/// What the grid shows besides the content folder.
pub(super) struct View<'a> {
    /// The search text.
    pub search: &'a str,
    /// The type filter.
    pub filter: TypeFilter,
    /// The selected asset.
    pub selected: Option<&'a Path>,
}

impl View<'_> {
    /// Whether the grid shows the matching files of the whole content folder.
    fn is_searching(&self) -> bool {
        !self.search.is_empty() || self.filter != TypeFilter::All
    }
}

/// Draws a line that says what the grid shows, then the tiles.
pub(super) fn show(
    ui: &mut egui::Ui,
    content: &mut Content,
    view: &View,
    actions: &mut Vec<Action>,
) {
    let tree = &content.tree;
    let thumbnails = &mut content.thumbnails;
    let current = &content.current;
    let root = &tree.entry.path;
    let entries = if view.is_searching() {
        let found = tree.search(view.search, view.filter);
        ui.label(format!("{} found in {}", found.len(), tree.entry.name));
        found
    } else {
        let folder = tree.find(current).unwrap_or(tree);
        ui.label(location(root, &folder.entry.path, &tree.entry.name));
        folder.contents()
    };

    egui::ScrollArea::vertical()
        .id_salt("assets_grid")
        .auto_shrink(false)
        .show(ui, |ui| {
            if entries.is_empty() {
                ui.weak(if view.is_searching() {
                    "No assets match"
                } else {
                    "This folder is empty"
                });
            }
            ui.horizontal_wrapped(|ui| {
                for entry in &entries {
                    tile(ui, entry, root, view, thumbnails, actions);
                }
            });
            empty_area(ui, current, actions);
        });
}

/// The folder's path from the content folder, as "Content / Models / Props".
fn location(root: &Path, folder: &Path, root_name: &str) -> String {
    let relative = folder.strip_prefix(root).unwrap_or(folder);
    let mut parts = vec![root_name.to_string()];
    parts.extend(
        relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join(" / ")
}

fn tile(
    ui: &mut egui::Ui,
    entry: &Entry,
    root: &Path,
    view: &View,
    thumbnails: &mut Thumbnails,
    actions: &mut Vec<Action>,
) {
    let selected = view.selected == Some(entry.path.as_path());
    let dragged = match entry.kind {
        AssetKind::Model => Some(DraggedAsset::Model(entry.path.clone())),
        AssetKind::Scene => Some(DraggedAsset::Scene(entry.path.clone())),
        AssetKind::Folder | AssetKind::Image | AssetKind::Other => None,
    };
    let sense = if dragged.is_some() {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(TILE_SIZE, sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, &entry.name)
    });
    if ui.is_rect_visible(rect) {
        paint_tile(ui, rect, entry, selected, &response, thumbnails);
    }
    let relative = entry.path.strip_prefix(root).unwrap_or(&entry.path);
    let response = response.on_hover_text(relative.display().to_string());

    let is_file = entry.kind != AssetKind::Folder;
    if response.double_clicked() {
        actions.push(Action::Open(entry.clone()));
    } else if response.clicked() && is_file {
        actions.push(Action::Select(entry.path.clone()));
    }
    if response.secondary_clicked() && is_file && !selected {
        actions.push(Action::Select(entry.path.clone()));
    }
    response.context_menu(|ui| tile_menu(ui, entry, actions));
    if let Some(dragged) = dragged.filter(|_| response.drag_started()) {
        response.dnd_set_drag_payload(dragged);
    }
}

fn paint_tile(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    entry: &Entry,
    selected: bool,
    response: &egui::Response,
    thumbnails: &mut Thumbnails,
) {
    let visuals = ui.style().interact_selectable(response, selected);
    if selected || response.hovered() {
        ui.painter().rect_filled(rect, 4.0, visuals.weak_bg_fill);
    }
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + TILE_PADDING + ICON_SIZE / 2.0),
        egui::Vec2::splat(ICON_SIZE),
    );
    let picture = match entry.kind {
        AssetKind::Image => thumbnails.texture(ui.ctx(), &entry.path).cloned(),
        AssetKind::Model => thumbnails.model_texture(ui.ctx(), &entry.path).cloned(),
        _ => None,
    };
    match picture {
        Some(texture) => {
            let image = egui::Image::from_texture(&texture)
                .fit_to_exact_size(icon.size())
                .alt_text(format!("Thumbnail of {}", entry.name));
            ui.put(icon, image);
        }
        None => paint_kind(ui, icon, entry.kind),
    }
    let width = rect.width() - 2.0 * TILE_PADDING;
    let galley = egui::WidgetText::from(entry.name.as_str()).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    );
    let top = icon.bottom() + TILE_PADDING;
    let position = egui::pos2(rect.center().x - galley.size().x / 2.0, top);
    ui.painter().galley(position, galley, visuals.text_color());
}

/// A square in the colour of the kind of file, with its name.
fn paint_kind(ui: &egui::Ui, rect: egui::Rect, kind: AssetKind) {
    let colour = match kind {
        AssetKind::Folder => egui::Color32::from_rgb(176, 138, 58),
        AssetKind::Model => egui::Color32::from_rgb(64, 112, 176),
        AssetKind::Image => egui::Color32::from_rgb(64, 144, 96),
        AssetKind::Scene => egui::Color32::from_rgb(140, 84, 160),
        AssetKind::Other => egui::Color32::from_gray(96),
    };
    ui.painter().rect_filled(rect.shrink(4.0), 6.0, colour);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        kind.label(),
        egui::FontId::proportional(13.0),
        egui::Color32::WHITE,
    );
}

/// The context menu of a tile. Open is offered for what can be opened: scenes and folders.
fn tile_menu(ui: &mut egui::Ui, entry: &Entry, actions: &mut Vec<Action>) {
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

/// The space under the tiles: a click selects no asset, and a right click opens the menu of
/// the folder shown.
fn empty_area(ui: &mut egui::Ui, current: &Path, actions: &mut Vec<Action>) {
    let size = ui.available_size().max(egui::vec2(0.0, TILE_SIZE.y / 2.0));
    let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        actions.push(Action::ClearSelection);
    }
    response.context_menu(|ui| {
        if ui.button("Refresh").clicked() {
            actions.push(Action::Refresh);
        }
        if ui.button("Show in File Manager").clicked() {
            actions.push(Action::ShowInFileManager(current.to_path_buf()));
        }
    });
}
