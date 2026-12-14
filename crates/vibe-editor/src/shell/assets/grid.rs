//! The grid of the Assets pane: one tile per folder or file, with its context menu. Model
//! and scene tiles can be dragged to the Viewport pane.

use std::path::Path;

use super::scan::{self, AssetKind, Entry, TypeFilter};
use super::thumbnails::Thumbnails;
use super::{Action, Content, DraggedAsset};

/// The size of a tile, in points.
const TILE_SIZE: egui::Vec2 = egui::vec2(104.0, 132.0);
/// The size of the picture or the coloured square of a tile, in points.
const ICON_SIZE: f32 = 88.0;
/// The space around the icon and the name inside a tile, in points.
const TILE_PADDING: f32 = 8.0;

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
        breadcrumbs(
            ui,
            &location(root, &folder.entry.path, &tree.entry.name),
            folder.contents().len(),
        );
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
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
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
    use crate::shell::theme::{self, ic};
    let card = rect;
    if selected {
        ui.painter().rect(
            card,
            6,
            theme::SELECTION,
            egui::Stroke::new(1.0, theme::ACCENT),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(card, 6, theme::BG_HOVER);
    }
    let icon = egui::Rect::from_min_size(
        card.min + egui::vec2(TILE_PADDING, TILE_PADDING),
        egui::vec2(card.width() - 2.0 * TILE_PADDING, ICON_SIZE - 8.0),
    );
    let (glyph, colour, kind) = kind_style(entry);
    let picture = match entry.kind {
        AssetKind::Image => thumbnails.texture(ui.ctx(), &entry.path).cloned(),
        AssetKind::Model => thumbnails.model_texture(ui.ctx(), &entry.path).cloned(),
        _ => None,
    };
    if entry.kind != AssetKind::Folder {
        ui.painter().rect_filled(icon, 4, theme::BG_INPUT);
        let strip =
            egui::Rect::from_min_max(egui::pos2(icon.left(), icon.bottom() - 2.0), icon.max);
        ui.painter().rect_filled(
            strip,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 4,
                se: 4,
            },
            colour,
        );
    }
    match picture {
        Some(texture) => {
            let side = icon.height() - 6.0;
            let place = egui::Rect::from_center_size(
                icon.center() - egui::vec2(0.0, 1.0),
                egui::Vec2::splat(side),
            );
            let image = egui::Image::from_texture(&texture)
                .fit_to_exact_size(place.size())
                .alt_text(format!("Thumbnail of {}", entry.name));
            ui.put(place, image);
        }
        None => {
            let size = if entry.kind == AssetKind::Folder {
                64.0
            } else {
                36.0
            };
            let family = if entry.kind == AssetKind::Folder {
                theme::icons_fill()
            } else {
                theme::icons()
            };
            ui.painter().text(
                icon.center(),
                egui::Align2::CENTER_CENTER,
                glyph.to_string(),
                egui::FontId::new(size, family),
                colour,
            );
        }
    }
    let width = rect.width() - 8.0;
    let galley = egui::WidgetText::from(egui::RichText::new(entry.name.as_str()).size(12.0))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width,
            egui::TextStyle::Body,
        );
    let top = icon.bottom() + 6.0;
    let position = egui::pos2(rect.center().x - galley.size().x / 2.0, top);
    ui.painter().galley(position, galley, theme::TEXT);
    ui.painter().text(
        egui::pos2(rect.center().x, top + 17.0),
        egui::Align2::CENTER_TOP,
        kind,
        egui::FontId::proportional(10.5),
        theme::TEXT_3,
    );
    let _ = ic::FILE;
}

/// PROTOTYPE (#661): the icon, the colour and the name of the kind of a file.
fn kind_style(entry: &Entry) -> (char, egui::Color32, &'static str) {
    use crate::shell::theme::{self, hex_pub, ic};
    let ext = entry
        .path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match entry.kind {
        AssetKind::Folder => (ic::FOLDER, theme::FOLDER, "Folder"),
        AssetKind::Model => (ic::MESH, hex_pub(0x7FB0FF), "Model"),
        AssetKind::Image => (ic::TEXTURE, theme::OK, "Texture"),
        AssetKind::Scene => (ic::SCENE, hex_pub(0xB48CF0), "Scene"),
        AssetKind::Other => match ext.as_str() {
            "ogg" | "wav" | "mp3" | "flac" => (ic::SOUND, hex_pub(0xF08C2E), "Sound"),
            "hdr" | "exr" => (ic::SKY, hex_pub(0x6CC4E8), "Sky"),
            "vmat" => (ic::MATERIAL, hex_pub(0xE88BC4), "Material"),
            _ => (ic::FILE, theme::TEXT_2, "File"),
        },
    }
}

/// PROTOTYPE (#661): the path of the folder as breadcrumbs, and the count of its items.
fn breadcrumbs(ui: &mut egui::Ui, path: &str, count: usize) {
    use crate::shell::theme::{self, ic};
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let parts: Vec<&str> = path.split(" / ").collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                ui.label(theme::icon(ic::EXPAND, 10.0, theme::TEXT_3));
            }
            let last = i + 1 == parts.len();
            let colour = if last { theme::TEXT } else { theme::TEXT_2 };
            let _ =
                ui.add(egui::Button::new(egui::RichText::new(*part).color(colour)).frame(false));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(format!("{count} items"))
                    .size(11.0)
                    .color(theme::TEXT_3),
            );
        });
    });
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
