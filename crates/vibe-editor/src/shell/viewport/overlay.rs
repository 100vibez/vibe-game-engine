//! PROTOTYPE (issue #661): the controls that float over the picture of the viewport.

use egui::{Align, Color32, FontId, Layout, Pos2, Rect, Stroke, Ui, UiBuilder};

use crate::session::{EditorSession, GizmoMode, GizmoSpace};
use crate::shell::proto;
use crate::shell::theme::{self, ic};

const MARGIN: f32 = 8.0;

pub(super) fn show(ui: &mut Ui, rect: Rect, session: &mut EditorSession) {
    let bar = Rect::from_min_size(
        rect.min + egui::vec2(MARGIN, MARGIN),
        egui::vec2(rect.width() - 2.0 * MARGIN, 30.0),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(bar)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| left(ui, session),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(bar)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| right(ui, session),
    );
    axis_gizmo(ui, rect, session);
    stats(ui, rect, session);
}

fn left(ui: &mut Ui, session: &mut EditorSession) {
    ui.spacing_mut().item_spacing.x = 6.0;
    proto::segmented(ui, |ui| {
        for (mode, glyph, tip) in [
            (GizmoMode::Select, ic::SELECT_TOOL, "Select (Q)"),
            (GizmoMode::Translate, ic::MOVE_TOOL, "Move (W)"),
            (GizmoMode::Rotate, ic::ROTATE_TOOL, "Rotate (E)"),
            (GizmoMode::Scale, ic::SCALE_TOOL, "Scale (R)"),
        ] {
            if proto::icon_button(ui, glyph, session.gizmo_mode == mode, tip).clicked() {
                session.gizmo_mode = mode;
            }
        }
    });
    proto::segmented(ui, |ui| {
        let local = session.gizmo_space == GizmoSpace::Local;
        let (glyph, tip) = if local {
            (ic::MESH, "Local axes (X to switch)")
        } else {
            (ic::WORLD_SPACE, "World axes (X to switch)")
        };
        if proto::icon_button(ui, glyph, false, tip).clicked() {
            session.gizmo_space = if local {
                GizmoSpace::World
            } else {
                GizmoSpace::Local
            };
        }
        proto::icon_button(ui, ic::SNAP, true, "Snap to the grid");
        ui.label(
            egui::RichText::new("0.25 m")
                .size(11.5)
                .color(theme::TEXT_2),
        );
        ui.add_space(4.0);
    });
}

fn right(ui: &mut Ui, session: &mut EditorSession) {
    ui.spacing_mut().item_spacing.x = 6.0;
    proto::segmented(ui, |ui| {
        if proto::icon_button(ui, ic::GRID, session.show_grid, "Grid").clicked() {
            session.show_grid = !session.show_grid;
        }
        proto::icon_button(ui, ic::STATISTICS, true, "Statistics");
    });
    proto::pill(ui, ic::CAMERA_SPEED, "1.0", true)
        .on_hover_text("Camera speed (scroll while flying)");
    proto::pill(ui, ic::PERSPECTIVE, "Perspective", true);
    proto::pill(ui, ic::DIRECTIONAL_LIGHT, "Lit", true).on_hover_text("View mode");
}

/// The axes of the view in a corner; a click on an end looks along that axis (mock).
fn axis_gizmo(ui: &mut Ui, rect: Rect, session: &EditorSession) {
    let centre = Pos2::new(rect.right() - 52.0, rect.top() + 84.0);
    let painter = ui.painter_at(rect);
    painter.circle_filled(centre, 40.0, Color32::from_black_alpha(60));
    let view = session.camera.view_matrix();
    let mut ends: Vec<(f32, egui::Vec2, &str, Color32, bool)> = Vec::new();
    for (axis, name, colour) in [
        (glam::Vec3::X, "X", theme::AXIS_X),
        (glam::Vec3::Y, "Y", theme::AXIS_Y),
        (glam::Vec3::Z, "Z", theme::AXIS_Z),
    ] {
        for sign in [1.0, -1.0] {
            let v = view.transform_vector3(axis * sign);
            ends.push((v.z, egui::vec2(v.x, -v.y) * 28.0, name, colour, sign > 0.0));
        }
    }
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, d, name, colour, positive) in ends {
        let end = centre + d;
        if positive {
            painter.line_segment([centre, end], Stroke::new(2.0, colour));
            painter.circle_filled(end, 8.0, colour);
            painter.text(
                end,
                egui::Align2::CENTER_CENTER,
                name,
                FontId::new(10.5, theme::semibold()),
                theme::BG_BASE,
            );
        } else {
            painter.circle_filled(end, 6.0, colour.gamma_multiply(0.35));
            painter.circle_stroke(end, 6.0, Stroke::new(1.0, colour));
        }
    }
}

/// Frame time and counts in the lower left corner.
fn stats(ui: &mut Ui, rect: Rect, session: &EditorSession) {
    let dt = ui.input(|i| i.stable_dt).max(1e-4);
    let entities = session.active_document().map_or(0, |d| d.entities.len());
    let lines = [
        format!("{:>5.1} fps  {:>5.2} ms", 1.0 / dt, dt * 1000.0),
        format!(
            "{entities} entities  ·  {} drawn",
            entities.saturating_sub(4)
        ),
        "1600 × 1000  ·  Metal".to_string(),
    ];
    let painter = ui.painter_at(rect);
    let font = FontId::monospace(11.0);
    let mut y = rect.bottom() - MARGIN - 3.0 * 15.0 - 8.0;
    let bg = Rect::from_min_size(
        Pos2::new(rect.left() + MARGIN, y - 6.0),
        egui::vec2(190.0, 3.0 * 15.0 + 10.0),
    );
    painter.rect_filled(bg, 6, Color32::from_black_alpha(140));
    for line in lines {
        painter.text(
            Pos2::new(rect.left() + MARGIN + 10.0, y),
            egui::Align2::LEFT_TOP,
            line,
            font.clone(),
            theme::TEXT,
        );
        y += 15.0;
    }
}
