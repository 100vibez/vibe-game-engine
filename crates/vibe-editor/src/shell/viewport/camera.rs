//! The camera controls: Alt and a drag with the left, middle or right button orbits, pans or
//! zooms, and the wheel zooms, as in the old interface (REQ-EDITOR-004); the right button
//! without Alt flies (REQ-EDITOR-142). In the 2D mode the camera does not turn or fly: the
//! drags that would turn it pan it in the plane, and the wheel zooms around the pointer
//! (REQ-EDITOR-148).

use glam::Vec2;

use crate::viewport::OrbitCamera;

use super::View;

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

/// Moves the camera of the 2D mode by the drag and the wheel of this frame over the viewport:
/// a drag with the middle or the right button, or with Alt and the left, pans, so that the
/// plane follows the pointer; Alt and the right button, and the wheel, zoom.
pub(super) fn input_2d(
    ui: &egui::Ui,
    response: &egui::Response,
    view: &View,
    camera: &mut OrbitCamera,
) {
    let delta = response.drag_delta();
    let alt = ui.input(|input| input.modifiers.alt);
    let pans = response.dragged_by(egui::PointerButton::Middle)
        || (response.dragged_by(egui::PointerButton::Secondary) && !alt)
        || (response.dragged_by(egui::PointerButton::Primary) && alt);
    if pans {
        camera.pan_in_plane(Vec2::new(delta.x, delta.y), view.rect.height());
    } else if alt && response.dragged_by(egui::PointerButton::Secondary) {
        camera.zoom(delta.y, DRAG_ZOOM_SENSITIVITY);
    }
    let Some(pointer) = response.hover_pos() else {
        return;
    };
    let scroll = ui.input(|input| input.smooth_scroll_delta.y);
    if scroll != 0.0 {
        let at = view.ray(pointer).origin.truncate();
        camera.zoom_in_plane(scroll / SCROLL_POINTS_PER_LINE, SCROLL_ZOOM_SENSITIVITY, at);
    }
}

/// The keys that fly the camera while the right button is held, and where each moves it:
/// along the view (forward and back), across it (right and left) and up and down the world.
const FLY_KEYS: [(egui::Key, [f32; 3]); 6] = [
    (egui::Key::W, [0.0, 0.0, 1.0]),
    (egui::Key::S, [0.0, 0.0, -1.0]),
    (egui::Key::D, [1.0, 0.0, 0.0]),
    (egui::Key::A, [-1.0, 0.0, 0.0]),
    (egui::Key::E, [0.0, 1.0, 0.0]),
    (egui::Key::Q, [0.0, -1.0, 0.0]),
];
/// The turn of the view per point of pointer movement while flying, in radians.
const LOOK_SENSITIVITY: f32 = 0.004;
/// The longest step of a frame while flying, so that a slow frame does not jump far.
const LONGEST_STEP: f32 = 0.1;

/// Flies `camera` while the right button is held over the viewport without Alt: the pointer
/// turns it, the keys move it at its speed and the wheel changes the speed (REQ-EDITOR-142).
/// Returns whether it is flying; the keys of flying are then used up.
pub(super) fn fly(ui: &egui::Ui, response: &egui::Response, camera: &mut OrbitCamera) -> bool {
    let held = ui.input(|input| input.pointer.secondary_down() && !input.modifiers.alt);
    if !held || !(response.is_pointer_button_down_on() || response.dragged()) {
        return false;
    }
    if response.dragged_by(egui::PointerButton::Secondary) {
        let delta = response.drag_delta();
        camera.look(delta.x, delta.y, LOOK_SENSITIVITY);
    }
    let step = ui.input(|input| input.stable_dt).min(LONGEST_STEP);
    let mut direction = glam::Vec3::ZERO;
    for (key, [right, up, forward]) in FLY_KEYS {
        if ui.input(|input| input.key_down(key)) {
            direction += camera.right() * right + glam::Vec3::Y * up + camera.forward() * forward;
        }
        // Not a tool key while flying (REQ-EDITOR-043).
        ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
    }
    if direction != glam::Vec3::ZERO {
        camera.fly(direction.normalize() * camera.speed * step);
    }
    let scroll = ui.input(|input| input.smooth_scroll_delta.y);
    if scroll != 0.0 {
        camera.change_speed(scroll / SCROLL_POINTS_PER_LINE);
    }
    // The keys move the camera while they are held, also when no event comes.
    ui.ctx().request_repaint();
    true
}
