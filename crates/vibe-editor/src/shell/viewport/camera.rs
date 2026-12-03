//! The camera controls of the old interface: Alt and a drag with the left, middle or right
//! button orbits, pans or zooms; the wheel zooms.

use crate::viewport::OrbitCamera;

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

/// Moves `camera` by the drag and the wheel of this frame over the viewport.
pub(super) fn input(ui: &egui::Ui, response: &egui::Response, camera: &mut OrbitCamera) {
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
