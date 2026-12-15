//! Bringing a row of a list or a tree into view (REQ-EDITOR-111, REQ-EDITOR-134): with a row
//! of room around it, so that its neighbours, such as its first child, show too.

use egui::{Align, Rect, Ui};

use super::theme::tokens;

/// How a row that is not in view is brought into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reveal {
    /// The least scroll that shows it with a row of room: the keyboard moved to it.
    Near,
    /// Into the middle of the view: another pane chose it, so it may be far away.
    Middle,
}

/// Whether `row` shows in `visible` with a row of room above and below it.
#[must_use]
pub(super) fn in_view(row: Rect, visible: Rect) -> bool {
    let wanted = row.expand2(egui::vec2(0.0, tokens::ROW_HEIGHT));
    wanted.top() >= visible.top() && wanted.bottom() <= visible.bottom()
}

/// Scrolls the scroll area around `ui` so that `row` shows as `how` says, unless it shows
/// already with room around it.
pub(super) fn reveal(ui: &Ui, row: Rect, how: Reveal) {
    if in_view(row, ui.clip_rect()) {
        return;
    }
    match how {
        Reveal::Near => {
            let wanted = row.expand2(egui::vec2(0.0, tokens::ROW_HEIGHT));
            ui.scroll_to_rect(wanted, None);
        }
        Reveal::Middle => ui.scroll_to_rect(row, Some(Align::Center)),
    }
}

#[cfg(test)]
mod tests {
    use egui::{pos2, Rect};

    use super::in_view;

    #[test]
    fn req_editor_111_a_row_needs_room_around_it() {
        let visible = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 240.0));
        let row = |top: f32| Rect::from_min_max(pos2(0.0, top), pos2(100.0, top + 24.0));
        assert!(in_view(row(24.0), visible));
        assert!(in_view(row(192.0), visible));
        assert!(!in_view(row(0.0), visible), "no room above");
        assert!(!in_view(row(216.0), visible), "at the bottom edge");
        assert!(!in_view(row(400.0), visible), "out of view");
    }
}
