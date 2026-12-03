//! What each pane draws.

use egui_tiles::{Behavior, SimplificationOptions, TileId, UiResponse};

use crate::session::{EditorSession, Notice, NoticeLevel};

use super::assets::{self, AssetsState};
use super::hierarchy::{self, HierarchyState};
use super::{Pane, ViewportLink};

/// Camera orbit per point of pointer movement, in radians.
const ORBIT_SENSITIVITY: f32 = 0.01;
/// Camera pan per point of pointer movement.
const PAN_SENSITIVITY: f32 = 0.05;
/// Camera zoom per point of pointer movement while dragging.
const DRAG_ZOOM_SENSITIVITY: f32 = 0.02;
/// Camera zoom per line of the scroll wheel.
const SCROLL_ZOOM_SENSITIVITY: f32 = 0.1;
/// How many points egui reports for one line of the scroll wheel.
const SCROLL_POINTS_PER_LINE: f32 = 50.0;

pub(super) struct PaneBehavior<'a> {
    pub session: &'a mut EditorSession,
    pub viewport: &'a mut ViewportLink,
    pub hierarchy: &'a mut HierarchyState,
    pub assets: &'a mut AssetsState,
    pub console: &'a [Notice],
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        match pane {
            Pane::Viewport => self.viewport(ui),
            Pane::Console => self.console(ui),
            Pane::Hierarchy => hierarchy::show(ui, self.session, self.hierarchy),
            Pane::Inspector => placeholder(ui, "The inspector is ported by issue #69."),
            Pane::Assets => assets::show(ui, self.session, self.assets),
        }
        UiResponse::None
    }

    /// Every pane keeps its tab, so that it has a title and a handle to drag it by.
    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }
}

/// A pane whose content is not ported yet.
fn placeholder(ui: &mut egui::Ui, text: &str) {
    ui.centered_and_justified(|ui| ui.weak(text));
}

impl PaneBehavior<'_> {
    /// The messages of the session, oldest first. The full console is issue #71.
    fn console(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for notice in self.console {
                    let level = match notice.level {
                        NoticeLevel::Info => "INFO",
                        NoticeLevel::Warn => "WARN",
                        NoticeLevel::Error => "ERROR",
                    };
                    ui.monospace(format!("[{level}] {}", notice.message));
                }
            });
    }

    /// The rendered scene, with the camera controls of the old interface: Alt and a drag
    /// with the left, middle or right button orbits, pans or zooms; the wheel zooms.
    fn viewport(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let scale = ui.ctx().pixels_per_point();
        self.viewport.rect = rect;
        self.viewport.size_px = [
            (rect.width() * scale).round().max(1.0) as u32,
            (rect.height() * scale).round().max(1.0) as u32,
        ];
        let response = ui.allocate_rect(rect, egui::Sense::drag());
        match self.viewport.texture {
            Some(texture) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
            }
            None => {
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_gray(24));
            }
        }
        if self.session.active_document().is_none() {
            ui.put(rect, egui::Label::new("No scene is open"));
        }
        self.camera_input(ui, &response);
    }

    fn camera_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let camera = &mut self.session.camera;
        let delta = response.drag_delta();
        if ui.input(|input| input.modifiers.alt) {
            if response.dragged_by(egui::PointerButton::Primary) {
                camera.orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
            } else if response.dragged_by(egui::PointerButton::Middle) {
                camera.pan(-delta.x, delta.y, PAN_SENSITIVITY);
            } else if response.dragged_by(egui::PointerButton::Secondary) {
                camera.zoom(delta.y, DRAG_ZOOM_SENSITIVITY);
            }
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                camera.zoom(scroll / SCROLL_POINTS_PER_LINE, SCROLL_ZOOM_SENSITIVITY);
            }
        }
    }
}
