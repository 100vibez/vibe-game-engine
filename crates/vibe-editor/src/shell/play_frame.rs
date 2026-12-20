//! The frame of play mode around the Viewport (REQ-EDITOR-102): a line of the play colour
//! around the pane and, on its top edge at the right, a tab that says what the game does,
//! and whether changes of the scene reach it (REQ-EDITOR-261), or why no game runs
//! (REQ-EDITOR-277).
//! The rest of the editor keeps its colours: a tint would change the colours that the user
//! judges.

use egui::{vec2, Align2, CornerRadius, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

use crate::session::EditorSession;

use super::icons;
use super::theme::{self, tokens};

/// The width of the frame, in points (`docs/editor/design.md`, "Top bar and play controls").
pub(super) const FRAME_WIDTH: f32 = 2.0;

/// The space between the content of the tab and its sides, in points.
const TAB_PADDING: egui::Vec2 = vec2(tokens::SPACE_8, 3.0);

/// The size of the icon of the tab, in points.
const ICON_SIZE: f32 = 10.0;

/// What the tab of the frame says in play mode, or `None` while the scene is edited.
#[must_use]
pub(super) fn text(session: &EditorSession) -> Option<&'static str> {
    let state = session.play_state();
    if !state.is_play_mode() {
        return None;
    }
    if let Some(reason) = session.no_game() {
        return Some(if state.is_paused() {
            reason.paused_tab()
        } else {
            reason.tab()
        });
    }
    // A program of the game cannot be paused: only play mode without a game can.
    Some(if session.game_starting() {
        "Starting the game"
    } else if session.game_in_viewport() {
        "Playing · Edits reach the game"
    } else if session.game_running() {
        "Playing in the game's window"
    } else {
        "Playing"
    })
}

/// What the tab says when the pointer is over it: what happens to the changes of the scene.
fn hover_text(session: &EditorSession) -> Option<&'static str> {
    if session.edits_reach_game() {
        Some(if session.preferences.play.keep_edits {
            "Changes of the scene reach the running game. Stop keeps them; Edit > Undo \
             Changes Made During Play takes them back"
        } else {
            "Changes of the scene reach the running game. Stop puts the scene back as it was \
             before Play (Settings > Keep Edits Made During Play is off)"
        })
    } else if session.plays_in_window() {
        Some(
            "The game plays in its own window: changes of the scene reach only a game in the \
             Viewport, so the scene is locked until Stop",
        )
    } else {
        None
    }
}

/// Draws the frame around `pane`, the rectangle of the body of the Viewport pane, and its tab
/// above the right end of the frame, in the pane's tab strip, in play mode.
pub(super) fn show(ui: &mut Ui, pane: Rect, session: &EditorSession) {
    let Some(text) = text(session) else {
        return;
    };
    let line = Stroke::new(FRAME_WIDTH, tokens::STATE_PLAY);
    ui.painter_at(pane)
        .rect_stroke(pane, 0, line, StrokeKind::Inside);

    let font = egui::FontId::new(theme::SMALL_SIZE, theme::medium());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, tokens::TEXT_ON_KIND);
    let icon_width = ICON_SIZE + tokens::SPACE_4;
    let size = vec2(galley.size().x + icon_width, galley.size().y) + 2.0 * TAB_PADDING;
    let tab = Rect::from_min_max(pane.right_top() - size, pane.right_top());
    let corners = CornerRadius {
        nw: tokens::RADIUS_FIELD,
        ne: tokens::RADIUS_FIELD,
        sw: 0,
        se: 0,
    };
    // Over the tab strip, which is outside the pane's clip.
    let painter = egui::Painter::new(ui.ctx().clone(), ui.layer_id(), tab.union(pane));
    painter.rect_filled(tab, corners, tokens::STATE_PLAY);
    let left = tab.left() + TAB_PADDING.x;
    let glyph = if session.play_state().is_paused() {
        icons::PAUSE
    } else {
        icons::PLAY
    };
    painter.text(
        egui::pos2(left + ICON_SIZE / 2.0, tab.center().y),
        Align2::CENTER_CENTER,
        glyph,
        theme::icon_font(ICON_SIZE, true),
        tokens::TEXT_ON_KIND,
    );
    let at = egui::pos2(left + icon_width, tab.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, tokens::TEXT_ON_KIND);
    let response = ui.interact(tab, ui.make_persistent_id("play_frame_tab"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if let Some(hover) = hover_text(session) {
        response.on_hover_text(hover);
    }
}
