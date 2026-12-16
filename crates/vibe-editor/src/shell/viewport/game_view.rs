//! The Viewport while Play shows the game in it (REQ-EDITOR-250, REQ-EDITOR-253): the last
//! frame of the game that it took, with the statistics and a pill that says whether the game or
//! the editor has the input, and how to change it. While the editor has it, the pill gives the
//! input to the game when it is clicked, and the editor's tools work on the picture
//! ([`super::game_tools`], REQ-EDITOR-273).

use egui::{Align2, Pos2, Rect, Ui};

use crate::session::EditorSession;
use crate::shell::icons;
use crate::shell::theme::tokens::{
    BG_ACTIVE, BG_BASE, BG_HOVER, RADIUS_FIELD, RADIUS_MENU, SCRIM, SPACE_4, SPACE_6, STATE_PLAY,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::shell::theme::{self, BODY_SIZE, SMALL_SIZE};
use crate::shell::ViewportLink;

use super::controls::{GAP, MARGIN};
use super::stats;

/// The padding inside the pill of the input.
const PADDING: egui::Vec2 = egui::vec2(10.0, 5.0);
/// How soon the editor looks for the next frame of the game.
const FRAME_WATCH: std::time::Duration = std::time::Duration::from_millis(1);
/// The size of the icon of the pill.
const ICON_SIZE: f32 = 14.0;

/// What the pill of the input says: who has the input, the keys that change it, if keys do,
/// and how.
#[must_use]
pub(super) fn input_text(session: &EditorSession) -> (&'static str, Option<String>, &'static str) {
    let keys = session.preferences.play.release_shortcut();
    let keys = keys.format(&egui::ModifierNames::NAMES, false);
    if session.game_has_input() {
        ("The game has the input", Some(keys), "gives it back")
    } else {
        (
            "The editor has the input",
            Some(keys),
            "or a click here gives it to the game",
        )
    }
}

/// Draws the game into the pane `rect`, and tells the game the size of the pane.
pub(super) fn show(ui: &mut Ui, rect: Rect, session: &mut EditorSession, link: &ViewportLink) {
    let scale = ui.ctx().pixels_per_point();
    session.set_game_view(link.size_px, scale);
    let texture = link.game_texture.filter(|_| session.game_frame_shown());
    match texture {
        Some(texture) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter_at(rect)
                .image(texture, rect, uv, egui::Color32::WHITE);
        }
        None => {
            ui.painter_at(rect).rect_filled(rect, 0.0, BG_BASE);
        }
    }
    // The editor looks for a new frame of the game as often as it can draw; the display
    // paces its frames.
    ui.ctx().request_repaint_after(FRAME_WATCH);
    if session.show_stats {
        let lines = stats::game_lines(&link.game_stats, &link.stats, link.size_px);
        stats::show(ui, rect, &lines);
    }
}

/// A text of the pill: laid out, with its font and colour, and whether it is in a key cap.
type Part = (
    std::sync::Arc<egui::Galley>,
    egui::FontId,
    egui::Color32,
    bool,
);

/// The pill at the top centre of the pane that says who has the input (REQ-EDITOR-253).
/// While the editor has the input, a click on it gives the input to the game. It keeps clear
/// of the editor's `tools` at the top left.
pub(super) fn indicator(ui: &mut Ui, rect: Rect, session: &mut EditorSession, tools: Option<Rect>) {
    let game = session.game_has_input();
    let parts = pill_parts(ui, session);
    let gap = SPACE_6;
    let widths: f32 = parts
        .iter()
        .map(|(galley, _, _, cap)| galley.size().x + gap + cap_room(*cap))
        .sum();
    let height = parts
        .iter()
        .map(|(galley, ..)| galley.size().y)
        .fold(ICON_SIZE, f32::max);
    let size = egui::vec2(ICON_SIZE + widths, height) + 2.0 * PADDING;
    let pill = place(rect, size, tools);
    let hovered = !game && press_plays(ui, pill, session);
    let painter = ui.painter_at(rect);
    painter.rect_filled(pill, RADIUS_MENU, if hovered { BG_HOVER } else { SCRIM });
    let middle = pill.center().y;
    let (glyph, colour) = if game {
        (icons::CONTROLLER, STATE_PLAY)
    } else {
        (icons::SELECT_TOOL, TEXT_SECONDARY)
    };
    let mut x = pill.left() + PADDING.x;
    let icon_at = Pos2::new(x + ICON_SIZE / 2.0, middle);
    let icon_font = theme::icon_font(ICON_SIZE, game);
    painter.text(icon_at, Align2::CENTER_CENTER, glyph, icon_font, colour);
    x += ICON_SIZE + gap;
    for (galley, font, colour, cap) in parts {
        x += cap_room(cap) / 2.0;
        let place =
            Rect::from_min_size(Pos2::new(x, middle - galley.size().y / 2.0), galley.size());
        if cap {
            let key_cap = place.expand2(egui::vec2(SPACE_4, 1.0));
            painter.rect_filled(key_cap, RADIUS_FIELD, BG_ACTIVE);
        }
        // Labels, so that assistive technology, and the tests, can read the pill.
        let text = egui::RichText::new(galley.text()).font(font).color(colour);
        ui.put(place, egui::Label::new(text).selectable(false));
        x += galley.size().x + gap + cap_room(cap) / 2.0;
    }
}

/// Where the pill of `size` goes in the pane `rect`: at the top centre, moved to the right of
/// the `tools` when they would be under it, and under them when the row has no room.
fn place(rect: Rect, size: egui::Vec2, tools: Option<Rect>) -> Rect {
    let centred = Pos2::new(rect.center().x - size.x / 2.0, rect.top() + MARGIN);
    let Some(tools) = tools else {
        return Rect::from_min_size(centred, size);
    };
    let beside = Pos2::new(centred.x.max(tools.right() + GAP), centred.y);
    if beside.x + size.x <= rect.right() - MARGIN {
        return Rect::from_min_size(beside, size);
    }
    let under = Pos2::new(centred.x, tools.bottom() + GAP);
    Rect::from_min_size(under, size)
}

/// Makes the pill a button that gives the input to the game. Returns whether the pointer is
/// over it.
fn press_plays(ui: &mut Ui, pill: Rect, session: &mut EditorSession) -> bool {
    let id = egui::Id::unique("viewport_give_input_to_game");
    let response = ui
        .interact(pill, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Give the input to the game");
    if response.clicked() {
        session.set_game_input(true);
    }
    response.hovered()
}

/// The texts of the pill, laid out: who has the input, the keys in a key cap, and the hint.
fn pill_parts(ui: &Ui, session: &EditorSession) -> Vec<Part> {
    let (title, keys, hint) = input_text(session);
    let title_font = egui::FontId::new(BODY_SIZE, theme::medium());
    let small = egui::FontId::proportional(SMALL_SIZE);
    let parts = [
        (Some(title.to_owned()), title_font, TEXT_PRIMARY, false),
        (keys, small.clone(), TEXT_PRIMARY, true),
        (Some(hint.to_owned()), small, TEXT_SECONDARY, false),
    ];
    let painter = ui.painter();
    parts
        .into_iter()
        .filter_map(|(text, font, colour, cap)| {
            let galley = painter.layout_no_wrap(text?, font.clone(), colour);
            Some((galley, font, colour, cap))
        })
        .collect()
}

/// The room that the key cap around a text takes beside it.
fn cap_room(cap: bool) -> f32 {
    if cap {
        2.0 * SPACE_4
    } else {
        0.0
    }
}
