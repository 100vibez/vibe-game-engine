//! The row above the picture of the Viewport pane, which holds the play controls until they
//! move to the top bar (issue #664). The tools and the choices of the view float over the
//! picture ([`super::controls`]).

use crate::session::{EditorSession, PlayState};
use crate::shell::task_paint::{spinner, ACCENT, SUCCESS};

/// Draws the row and applies what was clicked.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession) {
    ui.horizontal(|ui| {
        play_controls(ui, session);
    });
    ui.separator();
}

/// Play, Pause (Resume while paused) and Stop, each enabled when it can act, and the state.
/// Play starts the program of the game, which cannot be paused, and Stop ends any program
/// of the game, also one that writes the component types (ADR-0033). While the game is
/// built and started, Play says so and cannot be pressed (REQ-EDITOR-086).
fn play_controls(ui: &mut egui::Ui, session: &mut EditorSession) {
    let state = session.play_state();
    let running = session.game_running();
    let starting = session.game_starting() && state.is_play_mode();
    if starting {
        starting_button(ui);
    } else {
        let can_play = state.is_editing() && !running && session.active_document().is_some();
        if ui
            .add_enabled(can_play, egui::Button::new("Play"))
            .on_hover_text("F5")
            .clicked()
        {
            session.play();
        }
    }
    let pause_label = if state.is_paused() { "Resume" } else { "Pause" };
    let pause = egui::Button::new(pause_label);
    let pause = ui.add_enabled(state.is_play_mode() && !running, pause);
    if pause.on_hover_text("F6").clicked() {
        if state.is_paused() {
            session.resume();
        } else {
            session.pause();
        }
    }
    if ui
        .add_enabled(state.is_play_mode() || running, egui::Button::new("Stop"))
        .on_hover_text("Shift+F5")
        .clicked()
    {
        session.stop();
    }
    let (text, colour) = match state {
        _ if starting => ("Starting", ACCENT),
        PlayState::Editing => ("Editing", ui.visuals().weak_text_color()),
        PlayState::Playing => ("Playing", SUCCESS),
        PlayState::Paused => ("Paused", crate::shell::theme::tokens::STATE_WARNING),
    };
    ui.colored_label(colour, text);
}

/// The Play button while the game is built and started: selected, with a spinner, and not
/// pressable, so that Play cannot start a second game.
fn starting_button(ui: &mut egui::Ui) {
    let id = egui::IdSalt::new("play_spinner");
    let atoms = (egui::Atom::custom(id, egui::vec2(12.0, 12.0)), "Starting…");
    let button = egui::Button::new(atoms)
        .selected(true)
        .sense(egui::Sense::hover());
    let shown = button.atom_ui(ui);
    if let Some(rect) = shown.rect(id) {
        spinner(ui, rect, ACCENT);
    }
    let response = shown
        .response
        .on_hover_text("The game is being built and started. Stop cancels it.");
    // For assistive tools it is the Play button, not available.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, "Play"));
}
