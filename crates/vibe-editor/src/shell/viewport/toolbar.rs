//! The toolbar at the top of the Viewport pane: the transform tools, Focus, the grid and the
//! play controls.

use crate::session::{EditorSession, GizmoMode, GizmoSpace, PlayState};
use crate::shell::task_paint::{spinner, ACCENT, SUCCESS};

/// The tools, in the order of the toolbar.
const TOOLS: [GizmoMode; 4] = [
    GizmoMode::Select,
    GizmoMode::Translate,
    GizmoMode::Rotate,
    GizmoMode::Scale,
];

/// Draws the toolbar and applies what was clicked.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession) {
    ui.horizontal(|ui| {
        tools(ui, session);
        ui.separator();
        local_axes(ui, session);
        ui.separator();
        let focus = egui::Button::new("Focus");
        let focus = ui
            .add_enabled(!session.selection().is_empty(), focus)
            .on_hover_text("Move the camera to the selection")
            .accessible_name("Focus on selection");
        if focus.clicked() {
            session.focus_on_selection();
        }
        grid(ui, session);
        ui.separator();
        play_controls(ui, session);
    });
    ui.separator();
}

/// One button per tool; the active one is shown selected.
fn tools(ui: &mut egui::Ui, session: &mut EditorSession) {
    for tool in TOOLS {
        let name = tool.display_name();
        let button = egui::Button::selectable(session.gizmo_mode == tool, name);
        let response = ui.add(button).accessible_name(format!("{name} tool"));
        if response.clicked() {
            session.gizmo_mode = tool;
        }
    }
}

/// The button Local: while it is on, the handles follow the rotation of the entity.
fn local_axes(ui: &mut egui::Ui, session: &mut EditorSession) {
    let local = session.gizmo_space == GizmoSpace::Local;
    let response = ui
        .add(egui::Button::selectable(local, "Local"))
        .on_hover_text("Handles along the axes of the entity, not of the world")
        .accessible_name("Local axes");
    if response.clicked() {
        session.gizmo_space = if local {
            GizmoSpace::World
        } else {
            GizmoSpace::Local
        };
    }
}

/// The button Grid: while it is on, the picture has the grid on the ground.
fn grid(ui: &mut egui::Ui, session: &mut EditorSession) {
    let response = ui
        .add(egui::Button::selectable(session.show_grid, "Grid"))
        .on_hover_text("Lines on the ground, one unit apart")
        .accessible_name("Show grid");
    if response.clicked() {
        session.show_grid = !session.show_grid;
    }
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
