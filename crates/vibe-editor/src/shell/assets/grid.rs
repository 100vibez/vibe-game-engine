//! The grid of the Assets pane: one tile per folder or file. A tile has a thumbnail card on
//! the inset colour with a strip of the kind's colour at its bottom, the name on up to two
//! lines and the kind in small text; a folder is a large folder icon without a card.

use egui::{Align2, Rect, Sense, Ui};

use super::interact::{entry_response, EntryResponse};
use super::kind::{describe, AssetKind};
use super::name_fit::fit_two_lines;
use super::scan::Entry;
use super::thumbnails::Thumbnails;
use super::{Action, Listing};
use crate::shell::theme::{self, tokens};

/// The space between tiles, in points.
const GAP: f32 = tokens::SPACE_4;
/// The space around the card inside a tile, in points.
const PADDING: f32 = tokens::SPACE_6;
/// The height of the strip of the kind's colour under a thumbnail, in points.
const STRIP: f32 = 2.0;
/// The size of a kind's icon on a card, as a share of the card.
const KIND_ICON_SHARE: f32 = 0.4;
/// The size of a folder's icon, as a share of the card.
const FOLDER_ICON_SHARE: f32 = 0.86;
/// The margin of a model's picture inside its card, as a share of the card.
const MODEL_INSET_SHARE: f32 = 0.06;

/// The sizes of a tile whose card is `card` points square.
#[derive(Clone, Copy)]
struct Metrics {
    card: f32,
    name_row: f32,
    kind_row: f32,
}

impl Metrics {
    fn new(ui: &Ui, card: f32) -> Self {
        let body = egui::TextStyle::Body.resolve(ui.style());
        let small = egui::TextStyle::Small.resolve(ui.style());
        let (name_row, kind_row) = ui.fonts_mut(|f| (f.row_height(&body), f.row_height(&small)));
        Self {
            card,
            name_row,
            kind_row,
        }
    }

    fn size(self) -> egui::Vec2 {
        let words = 2.0 * self.name_row + self.kind_row;
        let height = 2.0 * PADDING + self.card + tokens::SPACE_4 + words;
        egui::vec2(self.card + 2.0 * PADDING, height)
    }
}

/// Draws the tiles of `listing` from the top of `ui`, in as many columns as fit. Returns the
/// rectangle they take.
pub(super) fn show(
    ui: &mut Ui,
    listing: &Listing<'_>,
    thumbnails: &mut Thumbnails,
    actions: &mut Vec<Action>,
) -> Rect {
    let metrics = Metrics::new(ui, listing.card);
    let tile = metrics.size();
    let width = ui.available_width();
    let columns = (((width + GAP) / (tile.x + GAP)).floor() as usize).max(1);
    let rows = listing.entries.len().div_ceil(columns);
    let height = rows as f32 * (tile.y + GAP);
    let origin = ui.cursor().min;
    for (index, entry) in listing.entries.iter().enumerate() {
        let (row, column) = (index / columns, index % columns);
        let offset = egui::vec2(column as f32 * (tile.x + GAP), row as f32 * (tile.y + GAP));
        let rect = Rect::from_min_size(origin + offset, tile);
        let selected = listing.selected == Some(entry.path.as_path());
        let response = entry_response(ui, rect, entry, selected);
        if listing.reveal == Some(entry.path.as_path()) {
            response.reveal();
        }
        if ui.is_rect_visible(rect) {
            paint(ui, rect, entry, metrics, selected, &response, thumbnails);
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
    let rect = Rect::from_min_size(origin, egui::vec2(width, height));
    ui.allocate_rect(rect, Sense::hover());
    rect
}

/// Paints one tile.
fn paint(
    ui: &mut Ui,
    rect: Rect,
    entry: &Entry,
    metrics: Metrics,
    selected: bool,
    response: &EntryResponse,
    thumbnails: &mut Thumbnails,
) {
    if selected {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_MENU, tokens::SELECTION);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_MENU, tokens::BG_HOVER);
    }
    let card = Rect::from_min_size(
        rect.min + egui::vec2(PADDING, PADDING),
        egui::Vec2::splat(metrics.card),
    );
    if entry.kind == AssetKind::Folder {
        ui.painter().text(
            card.center(),
            Align2::CENTER_CENTER,
            entry.kind.icon(),
            theme::icon_font(metrics.card * FOLDER_ICON_SHARE, true),
            tokens::KIND_FOLDER,
        );
    } else {
        paint_card(ui, card, entry, thumbnails);
    }
    paint_words(ui, rect, card.bottom() + tokens::SPACE_4, entry, metrics);
}

/// The card of a file: its picture, or its kind's icon, and the strip of its kind's colour.
fn paint_card(ui: &mut Ui, card: Rect, entry: &Entry, thumbnails: &mut Thumbnails) {
    ui.painter()
        .rect_filled(card, tokens::RADIUS_FIELD, tokens::BG_INPUT);
    match picture(ui, entry, thumbnails) {
        Some(texture) => {
            let space = if entry.kind == AssetKind::Scene {
                card.with_max_y(card.bottom() - STRIP)
            } else if entry.kind == AssetKind::Model {
                card.shrink(card.width() * MODEL_INSET_SHARE)
            } else {
                card
            };
            let place = fit(texture.resolution_vec2(), space);
            let image = egui::Image::from_texture(&texture)
                .fit_to_exact_size(place.size())
                .corner_radius(tokens::RADIUS_FIELD)
                .alt_text(format!("Thumbnail of {}", entry.name));
            ui.put(place, image);
        }
        None => {
            ui.painter().text(
                card.center(),
                Align2::CENTER_CENTER,
                entry.kind.icon(),
                theme::icon_font(card.width() * KIND_ICON_SHARE, false),
                entry.kind.colour(),
            );
        }
    }
    let strip = Rect::from_min_max(egui::pos2(card.left(), card.bottom() - STRIP), card.max);
    let corners = egui::CornerRadius {
        sw: tokens::RADIUS_FIELD,
        se: tokens::RADIUS_FIELD,
        ..Default::default()
    };
    ui.painter()
        .rect_filled(strip, corners, entry.kind.colour());
}

/// The picture of an image or a model, once it is ready. Asks for it otherwise.
pub(super) fn picture(
    ui: &Ui,
    entry: &Entry,
    thumbnails: &mut Thumbnails,
) -> Option<egui::TextureHandle> {
    match entry.kind {
        AssetKind::Texture => thumbnails.texture(ui.ctx(), &entry.path).cloned(),
        AssetKind::Scene => thumbnails.scenes.picture(ui.ctx(), &entry.path).cloned(),
        AssetKind::Model => thumbnails.model_texture(ui.ctx(), &entry.path).cloned(),
        _ => None,
    }
}

/// The largest rectangle of the proportions of `size` centred in `space`.
pub(super) fn fit(size: egui::Vec2, space: Rect) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return space;
    }
    let scale = (space.width() / size.x).min(space.height() / size.y);
    Rect::from_center_size(space.center(), size * scale)
}

/// The name, on up to two lines, and the kind under it, centred in the tile from `top`.
fn paint_words(ui: &Ui, rect: Rect, top: f32, entry: &Entry, metrics: Metrics) {
    let width = rect.width() - 2.0 * tokens::SPACE_4;
    let body = egui::TextStyle::Body.resolve(ui.style());
    let lines = ui.fonts_mut(|fonts| {
        fit_two_lines(entry.display_name(), width, |c| fonts.glyph_width(&body, c))
    });
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let mut y = top;
    for line in &lines {
        painter.text(
            egui::pos2(rect.center().x, y),
            Align2::CENTER_TOP,
            line,
            body.clone(),
            tokens::TEXT_PRIMARY,
        );
        y += metrics.name_row;
    }
    painter.text(
        egui::pos2(rect.center().x, y),
        Align2::CENTER_TOP,
        describe(&entry.path, entry.kind),
        egui::TextStyle::Small.resolve(ui.style()),
        tokens::TEXT_SECONDARY,
    );
}
