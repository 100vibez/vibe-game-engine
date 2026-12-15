//! The menus of the controls of the viewport: the steps of snapping (REQ-EDITOR-141), the
//! camera speed (REQ-EDITOR-142), the projection (REQ-EDITOR-144), the view mode
//! (REQ-EDITOR-145), and the View menu that holds all of the right side when the pane is
//! narrow (REQ-EDITOR-140).

use egui::{Popup, Response, RichText, Ui};
use vibe_renderer::RenderConfig;

use crate::gizmo::{step_text, MOVE_STEPS, ROTATE_STEPS, SCALE_STEPS};
use crate::session::{EditorSession, ViewMode};
use crate::shell::icons;
use crate::shell::theme::tokens::TEXT_SECONDARY;
use crate::shell::theme::{self, SMALL_SIZE};
use crate::viewport::{AxisView, SPEED_RANGE};

use super::widgets::{pill, Named};

/// The speeds offered as buttons in the menu of the camera speed, in m/s.
const PRESET_SPEEDS: [f32; 7] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
/// The width of the menus with rows of steps.
const STEPS_MENU_WIDTH: f32 = 300.0;

/// The render settings that the viewport draws with, before the view mode: those of the
/// project (REQ-EDITOR-095).
pub(super) fn render_config(session: &EditorSession) -> RenderConfig {
    session.viewport_render().0
}

/// A small heading of a part of a menu.
fn heading(ui: &mut Ui, text: &str) {
    let text = RichText::new(text).size(SMALL_SIZE).color(TEXT_SECONDARY);
    ui.add(egui::Label::new(text).selectable(false));
}

/// One row of steps to choose from; `chosen` is set to the one clicked.
fn step_row(ui: &mut Ui, steps: &[f32], chosen: &mut f32, unit: &str) {
    ui.horizontal_wrapped(|ui| {
        for &step in steps {
            let text = format!("{}{unit}", step_text(step));
            if ui.selectable_label(*chosen == step, text).clicked() {
                *chosen = step;
            }
        }
    });
}

/// The menu of the steps of snapping, under `response`.
pub(super) fn snapping_steps(response: &Response, session: &mut EditorSession) {
    Popup::menu(response)
        .width(STEPS_MENU_WIDTH)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| steps_contents(ui, session));
}

fn steps_contents(ui: &mut Ui, session: &mut EditorSession) {
    theme::check_box_text(ui, &mut session.snapping.on, "Snap to steps");
    ui.separator();
    let snapping = &mut session.snapping;
    heading(ui, "Move");
    step_row(ui, &MOVE_STEPS, &mut snapping.move_step, " m");
    heading(ui, "Rotate");
    step_row(ui, &ROTATE_STEPS, &mut snapping.rotate_step, "°");
    heading(ui, "Scale");
    step_row(ui, &SCALE_STEPS, &mut snapping.scale_step, "");
}

/// The camera speed in m/s as it is shown: two significant digits.
fn speed_text(speed: f32) -> String {
    if speed < 10.0 {
        format!("{} m/s", step_text((speed * 10.0).round() / 10.0))
    } else {
        format!("{speed:.0} m/s")
    }
}

/// The pill of the camera speed, and its menu.
pub(super) fn camera_speed(ui: &mut Ui, session: &mut EditorSession) {
    let named = Named {
        name: "Camera speed",
        tooltip: "Camera speed. Hold the right button and press W A S D Q E to fly; \
                  the wheel changes the speed while flying",
    };
    let label = speed_text(session.camera.speed);
    let response = pill(ui, Some(icons::CAMERA_SPEED), &label, true, named);
    Popup::menu(&response)
        .width(STEPS_MENU_WIDTH)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| speed_contents(ui, session));
}

fn speed_contents(ui: &mut Ui, session: &mut EditorSession) {
    heading(ui, "Camera speed (m/s)");
    let mut speed = session.camera.speed;
    let (slowest, fastest) = SPEED_RANGE;
    // The value is in the pill and in the row of speeds; the slider has no field of its own.
    let slider = egui::Slider::new(&mut speed, slowest..=fastest)
        .logarithmic(true)
        .show_value(false);
    ui.spacing_mut().slider_width = STEPS_MENU_WIDTH - 16.0;
    let response = ui.add(slider);
    response.widget_info(|| {
        egui::WidgetInfo::slider(true, f64::from(session.camera.speed), "Camera speed")
    });
    if response.changed() {
        session.camera.set_speed(speed);
    }
    let mut preset = session.camera.speed;
    step_row(ui, &PRESET_SPEEDS, &mut preset, "");
    if preset != session.camera.speed {
        session.camera.set_speed(preset);
    }
    heading(ui, "Fly with the right button held: W A S D, Q down, E up");
}

/// The name of the projection of the camera: the view along an axis, or the projection.
fn projection_name(session: &EditorSession) -> &'static str {
    let camera = &session.camera;
    match (camera.axis_view(), camera.orthographic) {
        (Some(view), _) => view.name(),
        (None, true) => "Orthographic",
        (None, false) => "Perspective",
    }
}

/// The pill of the projection, and its menu.
pub(super) fn projection(ui: &mut Ui, session: &mut EditorSession) {
    let named = Named {
        name: "Projection",
        tooltip: "Perspective, orthographic, or a view along an axis",
    };
    let response = pill(
        ui,
        Some(icons::PERSPECTIVE),
        projection_name(session),
        true,
        named,
    );
    Popup::menu(&response).show(|ui| projection_contents(ui, session));
}

fn projection_contents(ui: &mut Ui, session: &mut EditorSession) {
    let camera = &mut session.camera;
    let orthographic = camera.orthographic;
    if ui.selectable_label(!orthographic, "Perspective").clicked() {
        camera.orthographic = false;
    }
    if ui.selectable_label(orthographic, "Orthographic").clicked() {
        camera.orthographic = true;
    }
    ui.separator();
    let current = camera.axis_view();
    for view in AxisView::ALL {
        if ui
            .selectable_label(current == Some(view), view.name())
            .clicked()
        {
            camera.orthographic = true;
            camera.look_along(view);
        }
    }
}

/// The pill of the view mode, and its menu.
pub(super) fn view_mode(ui: &mut Ui, session: &mut EditorSession) {
    let named = Named {
        name: "View mode",
        tooltip: "What the picture shows",
    };
    let response = pill(ui, Some(icons::LIT), session.view_mode.name(), true, named);
    Popup::menu(&response).show(|ui| view_mode_contents(ui, session));
}

fn view_mode_contents(ui: &mut Ui, session: &mut EditorSession) {
    let config = render_config(session);
    for mode in ViewMode::ALL {
        let why = mode.unavailable(&config);
        let item = egui::Button::selectable(session.view_mode == mode, mode.name());
        let response = ui.add_enabled(why.is_none(), item);
        let response = response
            .on_hover_text(mode.hint())
            .on_disabled_hover_text(why.unwrap_or_default());
        if response.clicked() {
            session.view_mode = mode;
        }
    }
}

/// The View menu, which holds the right side of the controls when the pane is narrow.
pub(super) fn view_menu(ui: &mut Ui, session: &mut EditorSession) {
    let named = Named {
        name: "View",
        tooltip: "View mode, projection, camera speed, grid and statistics",
    };
    let response = pill(ui, Some(icons::VIEWPORT), "View", true, named);
    Popup::menu(&response)
        .width(STEPS_MENU_WIDTH)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            heading(ui, "View mode");
            view_mode_contents(ui, session);
            ui.separator();
            heading(ui, "Projection");
            projection_contents(ui, session);
            ui.separator();
            speed_contents(ui, session);
            ui.separator();
            theme::check_box_text(ui, &mut session.show_grid, "Grid");
            theme::check_box_text(ui, &mut session.show_stats, "Statistics");
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_142_the_speed_is_shown_with_two_digits() {
        assert_eq!(speed_text(4.0), "4 m/s");
        assert_eq!(speed_text(0.512), "0.5 m/s");
        assert_eq!(speed_text(6.25), "6.3 m/s");
        assert_eq!(speed_text(39.06), "39 m/s");
    }
}
