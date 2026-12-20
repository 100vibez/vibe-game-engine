//! The displayed frame fills the picture below the input strip (REQ-EDITOR-250, 278).

use egui::{Pos2, Rect, Ui};

use crate::session::EditorSession;
use crate::shell::theme::tokens::BG_BASE;
use crate::shell::ViewportLink;

use super::stats;

/// How soon the editor looks for the next frame of the game.
const FRAME_WATCH: std::time::Duration = std::time::Duration::from_millis(1);

/// Draws the game at its current bounds, even while the next size is in flight.
pub(super) fn show(ui: &mut Ui, rect: Rect, session: &mut EditorSession, link: &ViewportLink) {
    if link.size_px.contains(&0) {
        return;
    }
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
