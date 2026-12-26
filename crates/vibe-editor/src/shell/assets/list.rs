//! The list of the Assets pane: one row of 24 points per folder or file, in the columns Name,
//! Kind, Size and Changed under a header. Narrow panes drop Changed, then Size.

use std::time::SystemTime;

use egui::{Align2, Rect, Sense, Ui};

use super::format;
use super::grid::{fit, picture};
use super::interact::entry_response;
use super::kind::{describe, AssetKind};
use super::scan::Entry;
use super::thumbnails::Thumbnails;
use super::widgets::paint_icon;
use super::{Action, Listing};
use crate::shell::theme::{self, tokens};

/// The width of the Kind column, in points.
const KIND_WIDTH: f32 = 96.0;
/// The width of the Size column, in points.
const SIZE_WIDTH: f32 = 72.0;
/// The width of the Changed column, in points.
const CHANGED_WIDTH: f32 = 96.0;
/// The narrowest the Name column becomes before a column is dropped, in points.
const MIN_NAME_WIDTH: f32 = 160.0;
/// The size of the small picture of an image or a model, in points.
const PICTURE_SIZE: f32 = 18.0;

/// The columns that fit in a list `width` wide: each with its left edge and width.
#[derive(Clone, Copy)]
struct Columns {
    name: (f32, f32),
    kind: (f32, f32),
    size: Option<(f32, f32)>,
    changed: Option<(f32, f32)>,
}

impl Columns {
    fn new(left: f32, width: f32) -> Self {
        let pad = tokens::SPACE_8;
        let fixed = |extra: f32| width - KIND_WIDTH - extra - pad;
        let with_size = fixed(SIZE_WIDTH) >= MIN_NAME_WIDTH;
        let with_changed = fixed(SIZE_WIDTH + CHANGED_WIDTH) >= MIN_NAME_WIDTH;
        let mut right = left + width - pad;
        let mut take = |w: f32| {
            right -= w;
            (right, w)
        };
        let changed = with_changed.then(|| {
            let (x, w) = take(CHANGED_WIDTH);
            (x + tokens::SPACE_12, w - tokens::SPACE_12)
        });
        let size = with_size.then(|| take(SIZE_WIDTH));
        let kind = take(KIND_WIDTH);
        let name = (left, (kind.0 - left).max(0.0));
        Self {
            name,
            kind,
            size,
            changed,
        }
    }
}

/// Draws the header and the rows of `listing`. Returns the rectangle they take.
pub(super) fn show(
    ui: &mut Ui,
    listing: &Listing<'_>,
    thumbnails: &mut Thumbnails,
    actions: &mut Vec<Action>,
) -> Rect {
    let width = ui.available_width();
    let origin = ui.cursor().min;
    let columns = Columns::new(origin.x, width);
    header(
        ui,
        Rect::from_min_size(origin, egui::vec2(width, tokens::ROW_HEIGHT)),
        columns,
    );
    let now = SystemTime::now();
    for (index, entry) in listing.entries.iter().enumerate() {
        let top = origin.y + tokens::ROW_HEIGHT * (index + 1) as f32;
        let rect = Rect::from_min_size(
            egui::pos2(origin.x, top),
            egui::vec2(width, tokens::ROW_HEIGHT),
        );
        let selected = listing.selected == Some(entry.path.as_path());
        let response = entry_response(ui, rect, entry, selected);
        if listing.reveal == Some(entry.path.as_path()) {
            response.reveal();
        }
        if ui.is_rect_visible(rect) {
            paint_background(ui, rect, index, selected, response.hovered());
            paint_row(ui, rect, entry, columns, now, thumbnails);
        }
        response.act(
            ui,
            entry,
            listing.root,
            selected,
            actions,
            thumbnails.scenes.reason(&entry.path),
        );
    }
    let height = tokens::ROW_HEIGHT * (listing.entries.len() + 1) as f32;
    let rect = Rect::from_min_size(origin, egui::vec2(width, height));
    ui.allocate_rect(rect, Sense::hover());
    rect
}

/// The names of the columns, with a line under them.
fn header(ui: &Ui, rect: Rect, columns: Columns) {
    let painter = ui.painter();
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, tokens::LINE_SUBTLE),
    );
    let font = egui::FontId::new(theme::SMALL_SIZE, theme::medium());
    let name_left = columns.name.0 + tokens::SPACE_8;
    let cells = [
        Some(("Name", name_left, Align2::LEFT_CENTER)),
        Some(("Kind", columns.kind.0, Align2::LEFT_CENTER)),
        columns
            .size
            .map(|(x, w)| ("Size", x + w - tokens::SPACE_8, Align2::RIGHT_CENTER)),
        columns
            .changed
            .map(|(x, _)| ("Changed", x, Align2::LEFT_CENTER)),
    ];
    for (title, x, align) in cells.into_iter().flatten() {
        painter.text(
            egui::pos2(x, rect.center().y),
            align,
            title,
            font.clone(),
            tokens::TEXT_SECONDARY,
        );
    }
}

/// The fill of a row: the selection with a bar of the accent, the hover fill, or every second
/// row's stripe.
fn paint_background(ui: &Ui, rect: Rect, index: usize, selected: bool, hovered: bool) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0, tokens::SELECTION);
        let bar = Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        painter.rect_filled(bar, 0, tokens::ACCENT);
    } else if hovered {
        painter.rect_filled(rect, 0, tokens::BG_HOVER);
    } else if index % 2 == 1 {
        painter.rect_filled(rect, 0, tokens::BG_STRIPE);
    }
}

/// The cells of one row.
fn paint_row(
    ui: &mut Ui,
    rect: Rect,
    entry: &Entry,
    columns: Columns,
    now: SystemTime,
    thumbnails: &mut Thumbnails,
) {
    let icon_centre = egui::pos2(
        columns.name.0 + tokens::SPACE_8 + tokens::ICON_SIZE / 2.0,
        rect.center().y,
    );
    paint_picture(ui, icon_centre, entry, thumbnails);
    let body = egui::TextStyle::Body.resolve(ui.style());
    let name_left = icon_centre.x + tokens::ICON_SIZE / 2.0 + tokens::SPACE_6;
    let name_clip =
        Rect::from_x_y_ranges(name_left..=columns.kind.0 - tokens::SPACE_8, rect.y_range());
    let (primary, secondary) = (tokens::TEXT_PRIMARY, tokens::TEXT_SECONDARY);
    let left = Align2::LEFT_CENTER;
    cell(ui, name_clip, entry.display_name(), &body, primary, left);
    let kind = describe(&entry.path, entry.kind);
    cell(ui, span(columns.kind, rect), &kind, &body, secondary, left);
    if let Some(size) = columns.size {
        let words = if entry.kind == AssetKind::Folder {
            format::items(entry.size as usize)
        } else {
            format::bytes(entry.size)
        };
        let place = span(size, rect).with_max_x(size.0 + size.1 - tokens::SPACE_8);
        cell(ui, place, &words, &body, secondary, Align2::RIGHT_CENTER);
    }
    if let Some(changed) = columns.changed {
        let words = format::changed(entry.modified, now);
        cell(ui, span(changed, rect), &words, &body, secondary, left);
    }
}

/// The small picture of an image or a model, or the icon of the entry's kind.
fn paint_picture(ui: &mut Ui, icon_centre: egui::Pos2, entry: &Entry, thumbnails: &mut Thumbnails) {
    match picture(ui, entry, thumbnails) {
        Some(texture) => {
            let space = Rect::from_center_size(icon_centre, egui::Vec2::splat(PICTURE_SIZE));
            let place = fit(texture.resolution_vec2(), space);
            let image = egui::Image::from_texture(&texture)
                .fit_to_exact_size(place.size())
                .corner_radius(2)
                .alt_text(format!("Thumbnail of {}", entry.name));
            ui.put(place, image);
        }
        None => {
            let fill = entry.kind == AssetKind::Folder;
            paint_icon(
                ui,
                icon_centre,
                entry.kind.icon(),
                entry.kind.colour(),
                fill,
            );
        }
    }
}

/// The rectangle of a column in a row.
fn span((left, width): (f32, f32), row: Rect) -> Rect {
    Rect::from_x_y_ranges(left..=left + width, row.y_range())
}

/// Text in a cell, with an ellipsis where it is too long for it.
fn cell(
    ui: &Ui,
    rect: Rect,
    text: &str,
    font: &egui::FontId,
    colour: egui::Color32,
    align: Align2,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    let x = match align {
        Align2::RIGHT_CENTER => rect.right() - galley.size().x,
        _ => rect.left(),
    };
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, top), galley, colour);
}
