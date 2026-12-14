//! The toolbar at the top of the Viewport pane: the transform tools, Focus and the grid. The
//! play controls are in the top bar (REQ-EDITOR-101).

use crate::session::{EditorSession, GizmoMode, GizmoSpace};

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
