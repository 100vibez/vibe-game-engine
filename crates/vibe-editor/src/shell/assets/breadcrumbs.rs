//! The line over the grid: the path of the folder shown as breadcrumbs, each of which shows
//! its folder when clicked, and at the right the count of what the grid shows.

use std::path::{Path, PathBuf};

use egui::{Rect, Role, Sense, Ui, WidgetInfo};

use super::interact::accept_file;
use super::Action;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The size of the caret between two crumbs, in points.
const SEPARATOR_SIZE: f32 = 10.0;
/// The space at the left and the right of a crumb's name, in points.
const CRUMB_PADDING: f32 = tokens::SPACE_4;

/// What the line shows.
pub(super) enum Trail<'a> {
    /// The folder `folder`, inside the content folder `root` called `root_name`.
    Folder {
        root: &'a Path,
        root_name: &'a str,
        folder: &'a Path,
    },
    /// The results of a search of the content folder called `root_name`.
    Search { root: &'a Path, root_name: &'a str },
}

/// The folders from the content folder down to `folder`, each with its name.
fn crumbs(root: &Path, root_name: &str, folder: &Path) -> Vec<(String, PathBuf)> {
    let mut crumbs = vec![(root_name.to_string(), root.to_path_buf())];
    let relative = folder.strip_prefix(root).unwrap_or(Path::new(""));
    let mut path = root.to_path_buf();
    for part in relative.components() {
        path.push(part);
        let name = part.as_os_str().to_string_lossy().into_owned();
        crumbs.push((name, path.clone()));
    }
    crumbs
}

/// The path as words, as "Content / Textures / Walls", which a screen reader reads.
pub(super) fn spoken(crumbs: &[(String, PathBuf)]) -> String {
    let names: Vec<&str> = crumbs.iter().map(|(name, _)| name.as_str()).collect();
    names.join(" / ")
}

/// Draws the line `width` wide with `count`, the words at its right.
pub(super) fn show(ui: &mut Ui, trail: &Trail<'_>, count: &str, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.set_height(tokens::ROW_HEIGHT);
        ui.spacing_mut().item_spacing.x = tokens::SPACE_2;
        let start = ui.cursor().min;
        let (trail_crumbs, last) = match trail {
            Trail::Folder {
                root,
                root_name,
                folder,
            } => (crumbs(root, root_name, folder), None),
            Trail::Search { root, root_name } => {
                (crumbs(root, root_name, root), Some("Search results"))
            }
        };
        draw_crumbs(ui, &trail_crumbs, last, actions);
        // The path in words, for a screen reader; a single crumb says it already.
        if trail_crumbs.len() > 1 || last.is_some() {
            let words = match last {
                Some(last) => format!("{} / {last}", spoken(&trail_crumbs)),
                None => spoken(&trail_crumbs),
            };
            let rect = Rect::from_min_max(start, ui.cursor().left_bottom());
            let id = ui.scope_id().with("assets_trail");
            let response = ui.interact(rect, id, Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &words));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = egui::RichText::new(count).small();
            ui.label(words.color(tokens::TEXT_SECONDARY));
        });
    });
}

/// The crumbs, and `last` after them when the trail ends in something that is no folder. A
/// click on a crumb shows its folder, or ends the search.
fn draw_crumbs(
    ui: &mut Ui,
    trail_crumbs: &[(String, PathBuf)],
    last: Option<&str>,
    actions: &mut Vec<Action>,
) {
    let current = match last {
        Some(_) => None,
        None => Some(trail_crumbs.len() - 1),
    };
    for (index, (name, path)) in trail_crumbs.iter().enumerate() {
        if index > 0 {
            separator(ui);
        }
        let response = crumb(ui, name, current == Some(index));
        accept_file(&response, path, actions);
        if response.clicked() {
            actions.push(match last {
                Some(_) => Action::ClearSearch,
                None => Action::Navigate(path.clone()),
            });
        }
    }
    if let Some(last) = last {
        separator(ui);
        crumb(ui, last, true);
    }
}

/// The caret between two crumbs.
fn separator(ui: &mut Ui) {
    let size = egui::vec2(SEPARATOR_SIZE + tokens::SPACE_2, tokens::ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::EXPAND,
        theme::icon_font(SEPARATOR_SIZE, false),
        tokens::TEXT_DISABLED,
    );
}

/// One crumb: the name of a folder, which shows that folder when clicked. The last one, the
/// folder shown, is in the colour of text; the others are secondary until the pointer is on
/// them.
fn crumb(ui: &mut Ui, name: &str, current: bool) -> egui::Response {
    let font = if current {
        egui::FontId::new(theme::BODY_SIZE, theme::medium())
    } else {
        egui::TextStyle::Body.resolve(ui.style())
    };
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, tokens::TEXT_PRIMARY);
    let size = egui::vec2(
        galley.size().x + 2.0 * CRUMB_PADDING,
        tokens::ROW_HEIGHT - 4.0,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, name));
    if response.hovered() && !current {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
    }
    let colour = if current || response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(rect.left() + CRUMB_PADDING, top), galley, colour);
    response
}
