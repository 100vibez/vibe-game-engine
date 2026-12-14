//! The tabs of the open scenes, between the menu bar and the panes.

use crate::session::EditorSession;

/// What the user asked for in the tab bar.
pub(super) enum TabAction {
    /// Make the scene with this tab id the active one.
    Activate(u64),
    /// Close the scene with this tab id.
    Close(u64),
}

/// The mark after the name of a scene that would lose changes if it were closed.
const UNSAVED_MARK: &str = "\u{2022}";

/// Draws one tab per open scene, in the order they were opened. The tab of the active
/// scene is shown selected. The tabs are disabled in play mode.
pub(super) fn show(ui: &mut egui::Ui, session: &EditorSession) -> Option<TabAction> {
    let unsaved: Vec<u64> = session
        .unsaved_scenes()
        .iter()
        .map(|scene| scene.tab_id)
        .collect();
    let mut action = None;
    ui.add_enabled_ui(session.play_state().is_editing(), |ui| {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| action = show_tabs(ui, session, &unsaved));
        });
    });
    action
}

/// Draws the tabs in a row and returns what the user asked for; `unsaved` holds the tab ids
/// of the scenes with unsaved changes.
fn show_tabs(ui: &mut egui::Ui, session: &EditorSession, unsaved: &[u64]) -> Option<TabAction> {
    let mut action = None;
    for tab in session.scenes.tab_info() {
        let is_unsaved = unsaved.contains(&tab.tab_id);
        action = show_tab(ui, &tab, is_unsaved).or(action);
    }
    action
}

/// The tab of one scene: its name, which activates it, and a button that closes it.
fn show_tab(ui: &mut egui::Ui, tab: &crate::scene::TabInfo, is_unsaved: bool) -> Option<TabAction> {
    use super::theme::{self, ic};
    let name = &tab.name;
    let font = egui::FontId::proportional(12.5);
    let text_colour = if tab.active {
        theme::TEXT
    } else {
        theme::TEXT_2
    };
    let galley = ui.painter().layout_no_wrap(name.clone(), font, text_colour);
    let width = galley.size().x + 64.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 30.0), egui::Sense::click());
    let fill = if tab.active {
        theme::BG_PANEL
    } else if response.hovered() {
        theme::BG_RAISED
    } else {
        egui::Color32::TRANSPARENT
    };
    let top = egui::CornerRadius {
        nw: 6,
        ne: 6,
        sw: 0,
        se: 0,
    };
    ui.painter().rect_filled(
        rect.shrink2(egui::vec2(0.0, 0.0))
            .with_min_y(rect.top() + 3.0),
        top,
        fill,
    );
    if tab.active {
        let line = egui::Rect::from_min_size(
            rect.min + egui::vec2(6.0, 3.0),
            egui::vec2(rect.width() - 12.0, 2.0),
        );
        ui.painter().rect_filled(line, 1, theme::ACCENT);
    }
    let mid = rect.center().y + 1.5;
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, mid),
        egui::Align2::LEFT_CENTER,
        ic::SCENE.to_string(),
        egui::FontId::new(13.0, theme::icons()),
        theme::TEXT_2,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 30.0, mid - galley.size().y / 2.0),
        galley,
        text_colour,
    );
    let (mark, family) = if is_unsaved {
        ("\u{25cf}".to_string(), egui::FontFamily::Proportional)
    } else {
        (ic::CLOSE.to_string(), theme::icons())
    };
    ui.painter().text(
        egui::pos2(rect.right() - 12.0, mid),
        egui::Align2::CENTER_CENTER,
        mark,
        egui::FontId::new(11.0, family),
        theme::TEXT_3,
    );
    let mut action = None;
    if response.clicked() {
        action = Some(TabAction::Activate(tab.tab_id));
    }
    action
}
