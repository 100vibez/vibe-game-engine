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
        ui.separator();
    }
    action
}

/// The tab of one scene: its name, which activates it, and a button that closes it.
fn show_tab(ui: &mut egui::Ui, tab: &crate::scene::TabInfo, is_unsaved: bool) -> Option<TabAction> {
    let name = &tab.name;
    let (text, described) = if is_unsaved {
        (
            format!("{name} {UNSAVED_MARK}"),
            format!("Scene {name}, unsaved changes"),
        )
    } else {
        (name.clone(), format!("Scene {name}"))
    };
    let mut action = None;
    let button = egui::Button::selectable(tab.active, text);
    if ui.add(button).accessible_name(described).clicked() {
        action = Some(TabAction::Activate(tab.tab_id));
    }
    let close = egui::Button::new("\u{00d7}").frame(false).small();
    let close = ui.add(close).on_hover_text("Close the scene");
    if close.accessible_name(format!("Close {name}")).clicked() {
        action = Some(TabAction::Close(tab.tab_id));
    }
    action
}
