//! The controls that float over the picture of the viewport (REQ-EDITOR-140): the tools and
//! the choices of the gizmo at the top left, the choices of the view at the top right, folded
//! into one View menu when the pane is narrow.

use egui::{Align, Layout, Rect, Ui, UiBuilder};

use crate::session::{EditorSession, GizmoMode, GizmoSpace};
use crate::shell::icons;

use super::widgets::{group, icon_button, pill_in, Named, GROUP_HEIGHT};
use super::{gizmos_menu, menus};
use crate::shell::theme::tokens::{TEXT_PRIMARY, TEXT_SECONDARY};

/// How far the controls are from the edges of the pane, in points.
pub(super) const MARGIN: f32 = 8.0;
/// The room between the groups of a side, and between the two sides.
pub(super) const GAP: f32 = 6.0;

/// The tools, their icons, names and keys, in the order of the group.
const TOOLS: [(GizmoMode, char, &str, &str); 4] = [
    (
        GizmoMode::Select,
        icons::SELECT_TOOL,
        "Select tool",
        "Select (Q)",
    ),
    (
        GizmoMode::Translate,
        icons::MOVE_TOOL,
        "Move tool",
        "Move (W)",
    ),
    (
        GizmoMode::Rotate,
        icons::ROTATE_TOOL,
        "Rotate tool",
        "Rotate (E)",
    ),
    (
        GizmoMode::Scale,
        icons::SCALE_TOOL,
        "Scale tool",
        "Scale (R)",
    ),
];

/// What the controls remember between frames.
#[derive(Default)]
pub(super) struct ControlsState {
    /// The width of the right side when it was last shown unfolded.
    right_width: Option<f32>,
}

/// The rectangle of the row of controls in the pane `rect`.
pub(super) fn bar(rect: Rect) -> Rect {
    let size = egui::vec2((rect.width() - 2.0 * MARGIN).max(0.0), GROUP_HEIGHT);
    Rect::from_min_size(rect.min + egui::Vec2::splat(MARGIN), size)
}

/// Draws the controls over the pane `rect` and carries out what is chosen.
pub(super) fn show(
    ui: &mut Ui,
    rect: Rect,
    session: &mut EditorSession,
    state: &mut ControlsState,
) {
    let bar = bar(rect);
    let row = |layout| UiBuilder::new().max_rect(bar).layout(layout);
    let left = ui.scope_builder(row(Layout::left_to_right(Align::Center)), |ui| {
        left_side(ui, session, true);
    });
    let room = bar.width() - left.response.rect.width() - GAP;
    let folded = state.right_width.is_some_and(|width| width > room);
    let right = ui.scope_builder(row(Layout::right_to_left(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if folded {
            menus::view_menu(ui, session);
        } else {
            right_side(ui, session);
        }
    });
    if !folded {
        let first = state.right_width.is_none();
        state.right_width = Some(right.response.rect.width());
        if first {
            // The width was not known: this frame may overlap, so it is not shown.
            ui.ctx()
                .request_discard("the controls of the viewport were measured");
        }
    }
}

/// Draws the tools and the group of the space and snapping over the pane `rect`, without
/// Focus and the choices of the view: over the picture of a game, which the game's camera
/// draws (REQ-EDITOR-273).
pub(super) fn show_tools(ui: &mut Ui, rect: Rect, session: &mut EditorSession) {
    let row = UiBuilder::new()
        .max_rect(bar(rect))
        .layout(Layout::left_to_right(Align::Center));
    ui.scope_builder(row, |ui| left_side(ui, session, false));
}

/// The tools, and the group of the space, snapping and, with `focus`, Focus.
fn left_side(ui: &mut Ui, session: &mut EditorSession, focus: bool) {
    ui.spacing_mut().item_spacing.x = GAP;
    group(ui, |ui| {
        for (tool, icon, name, tooltip) in TOOLS {
            let on = session.gizmo_mode == tool;
            let named = Named { name, tooltip };
            if icon_button(ui, icon, on, Some(on), named).clicked() {
                session.gizmo_mode = tool;
            }
        }
    });
    group(ui, |ui| {
        space_button(ui, session);
        snapping(ui, session);
        let mode = session.alignment;
        let tip = format!(
            "{}. Click to cycle Off, Up and Front for drops and Shift moves",
            mode.label()
        );
        let named = Named {
            name: mode.label(),
            tooltip: &tip,
        };
        let active = mode != crate::session::Alignment::Off;
        if icon_button(ui, icons::PLACE, active, None, named).clicked() {
            session.alignment = mode.next();
        }
        if focus {
            focus_button(ui, session);
        }
    });
}

/// One button that shows the axes of the gizmo, the world's or the entity's, and switches.
fn space_button(ui: &mut Ui, session: &mut EditorSession) {
    let local = session.gizmo_space == GizmoSpace::Local;
    let (icon, tooltip) = if local {
        (
            icons::LOCAL_SPACE,
            "Axes of the entity. Click for the axes of the world",
        )
    } else {
        (
            icons::WORLD_SPACE,
            "Axes of the world. Click for the axes of the entity",
        )
    };
    let named = Named {
        name: "Local axes",
        tooltip,
    };
    // Reported as on while local; drawn by its icon, as it is a choice of two.
    let response = icon_button(ui, icon, false, Some(local), named);
    if response.clicked() {
        session.gizmo_space = if local {
            GizmoSpace::World
        } else {
            GizmoSpace::Local
        };
    }
}

/// Snapping on or off, and the step of the active tool, which opens the menu of the steps
/// (REQ-EDITOR-141).
fn snapping(ui: &mut Ui, session: &mut EditorSession) {
    let on = session.snapping.on;
    let named = Named {
        name: "Snapping",
        tooltip: "Snap to steps. Ctrl (Cmd) while dragging does the opposite",
    };
    if icon_button(ui, icons::SNAP, on, Some(on), named).clicked() {
        session.snapping.on = !on;
    }
    let label = session.snapping.label(session.gizmo_mode);
    let named = Named {
        name: "Snapping steps",
        tooltip: "The steps of moving, rotating and scaling",
    };
    let colour = if on { TEXT_PRIMARY } else { TEXT_SECONDARY };
    let response = pill_in(ui, (None, &label, colour), false, named);
    menus::snapping_steps(&response, session);
}

/// Focus: moves the camera to the selection (REQ-EDITOR-028).
fn focus_button(ui: &mut Ui, session: &mut EditorSession) {
    let enabled = !session.selection().is_empty();
    let named = Named {
        name: "Focus on selection",
        tooltip: "Focus on the selection (F)",
    };
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            icon_button(ui, icons::FOCUS, false, None, named)
        })
        .inner;
    if response.clicked() {
        session.focus_on_selection();
    }
}

/// The view mode, the projection, the camera speed (not in the 2D mode), and the Gizmos menu
/// (REQ-EDITOR-158), the grid and the statistics, from right to left.
fn right_side(ui: &mut Ui, session: &mut EditorSession) {
    group(ui, |ui| {
        // Right to left: the statistics are the last.
        let named = Named {
            name: "Show statistics",
            tooltip: "Statistics of the frames",
        };
        let stats = session.show_stats;
        if icon_button(ui, icons::STATISTICS, stats, Some(stats), named).clicked() {
            session.show_stats = !stats;
        }
        let named = Named {
            name: "Show grid",
            tooltip: "Lines on the ground, one unit apart",
        };
        let grid = session.show_grid;
        if icon_button(ui, icons::GRID, grid, Some(grid), named).clicked() {
            session.show_grid = !grid;
        }
        gizmos_menu::button(ui, session);
    });
    // The camera of the 2D mode does not fly (REQ-EDITOR-148).
    if !session.is_2d() {
        menus::camera_speed(ui, session);
    }
    menus::projection(ui, session);
    menus::view_mode(ui, session);
}
