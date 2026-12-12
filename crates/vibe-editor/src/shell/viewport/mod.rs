//! The Viewport pane: the rendered scene under a toolbar, with the camera controls, picking,
//! the transform gizmos, the context menu and the drop of an asset.
//!
//! The scene is rendered elsewhere ([`crate::window`]) into the texture of [`ViewportLink`].
//! This pane paints that texture, draws the markers and the gizmo over it with the egui
//! painter and turns the pointer into operations of the session, so it needs no GPU device.

mod camera;
mod gizmo;
mod markers;
mod menu;
mod pick;
mod toolbar;

use glam::{Mat4, Vec3, Vec4Swizzles};

use crate::picking::{self, Ray};
use crate::session::{EditorSession, GizmoMode};

use super::assets::DraggedAsset;
use super::ViewportLink;

/// The colour that marks what is selected: the outline around a mesh, and a marker.
pub(crate) const SELECTION_COLOUR: egui::Color32 = egui::Color32::from_rgb(255, 160, 40);
/// How far a message is from the edges of the pane, in points.
const MESSAGE_MARGIN: f32 = 8.0;

/// What the Viewport pane remembers between frames.
#[derive(Default)]
pub(super) struct ViewportState {
    gizmo: gizmo::GizmoState,
    menu: menu::MenuState,
}

/// Draws the Viewport pane.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &mut EditorSession,
    link: &mut ViewportLink,
    state: &mut ViewportState,
) {
    toolbar::show(ui, session);
    let rect = ui.available_rect_before_wrap();
    let scale = ui.ctx().pixels_per_point();
    link.rect = rect;
    // A pane with no area asks for 0, and the picture keeps its last size. A negative size
    // turns into 0 too.
    link.size_px = [
        (rect.width() * scale).round() as u32,
        (rect.height() * scale).round() as u32,
    ];
    let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
    paint_scene(ui, rect, link.texture);

    let alt = ui.input(|input| input.modifiers.alt);
    let view = View::new(rect, session);
    let on_handle = state.gizmo.interact(ui, &response, &view, session, alt);
    if !state.gizmo.is_dragging() {
        camera::input(ui, &response, &mut session.camera);
    }
    if response.clicked() && !alt && !on_handle {
        click(ui, &response, &view, session);
    }
    state.menu.show(&response, &view, session);
    drop_asset(&response, &view, session);
    if response.hovered() && !ui.ctx().text_edit_focused() {
        keys(ui, session);
    }

    let view = View::new(rect, session);
    markers::paint(&ui.painter_at(rect), &view, session);
    state.gizmo.paint(&ui.painter_at(rect), &view, session);
    if let Some(text) = session.left_out_text() {
        missing(ui, rect, text);
    }
    if session.active_document().is_none() {
        ui.put(rect, egui::Label::new("No scene is open"));
    }
}

/// Says in a corner of the pane what the picture does not show.
fn missing(ui: &mut egui::Ui, rect: egui::Rect, text: String) {
    let colour = ui.visuals().warn_fg_color;
    let text = egui::RichText::new(text).color(colour);
    let place = rect.shrink(MESSAGE_MARGIN);
    let place = place.with_max_y(place.top() + ui.spacing().interact_size.y);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let corner = egui::UiBuilder::new().max_rect(place).layout(layout);
    ui.scope_builder(corner, |ui| {
        let frame = egui::Frame::popup(ui.style());
        frame.show(ui, |ui| ui.add(egui::Label::new(text).selectable(false)));
    });
}

/// The texture of the rendered scene, or a dark area until a renderer is attached.
fn paint_scene(ui: &egui::Ui, rect: egui::Rect, texture: Option<egui::TextureId>) {
    match texture {
        Some(texture) => {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
        }
        None => {
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_gray(24));
        }
    }
}

/// A click selects the entity under the pointer, or clears the selection when there is none.
/// With Ctrl (Cmd on macOS) it adds the entity to the selection or removes it, and leaves the
/// selection as it is when there is none.
fn click(ui: &egui::Ui, response: &egui::Response, view: &View, session: &mut EditorSession) {
    let Some(position) = response.interact_pointer_pos() else {
        return;
    };
    if session.active_document().is_none() {
        return;
    }
    let hit = pick::entity_at(position, view, session);
    let toggle = ui.input(|input| input.modifiers.command);
    match (hit, toggle) {
        (Some(entity), true) => session.toggle_selection(entity),
        (Some(entity), false) => session.set_selection(vec![entity]),
        (None, true) => {}
        (None, false) => session.set_selection(Vec::new()),
    }
}

/// The keys of the viewport, which work while the pointer is over it and no text is being
/// typed: Q, W, E and R choose the tool, F moves the camera to the selection and Home puts
/// the camera back where it starts.
fn keys(ui: &egui::Ui, session: &mut EditorSession) {
    use egui::Key;
    let pressed = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
    for (key, tool) in [
        (Key::Q, GizmoMode::Select),
        (Key::W, GizmoMode::Translate),
        (Key::E, GizmoMode::Rotate),
        (Key::R, GizmoMode::Scale),
    ] {
        if pressed(key) {
            session.gizmo_mode = tool;
        }
    }
    if pressed(Key::F) {
        session.focus_on_selection();
    }
    if pressed(Key::Home) {
        session.camera.reset();
    }
}

/// An asset dropped from the Assets pane: a model becomes an entity at the point of the
/// ground under the pointer, and a scene is opened.
fn drop_asset(response: &egui::Response, view: &View, session: &mut EditorSession) {
    let Some(asset) = response.dnd_release_payload::<DraggedAsset>() else {
        return;
    };
    match asset.as_ref() {
        DraggedAsset::Model(path) => {
            // Not `hover_pos`: nothing counts as hovered while another widget is dragged.
            let Some(position) = response.ctx.input(|input| input.pointer.interact_pos()) else {
                return;
            };
            let ray = view.ray(position);
            session.add_model(path, pick::ground_point(&ray, view.camera_position));
        }
        DraggedAsset::Scene(path) => {
            session.open_scene(path);
        }
    }
}

/// How the camera maps the scene to the pane: rays from points of the pane, and points of
/// the scene to the pane.
struct View {
    rect: egui::Rect,
    view_projection: Mat4,
    camera_position: Vec3,
}

impl View {
    fn new(rect: egui::Rect, session: &EditorSession) -> Self {
        let aspect = rect.width() / rect.height().max(1.0);
        Self {
            rect,
            view_projection: session.camera.view_projection_matrix(aspect),
            camera_position: session.camera.position(),
        }
    }

    /// The ray from the camera through a point of the pane.
    fn ray(&self, point: egui::Pos2) -> Ray {
        let local = point - self.rect.min;
        picking::screen_to_ray(
            local.x,
            local.y,
            self.rect.width(),
            self.rect.height(),
            self.view_projection,
        )
    }

    /// Where a point of the scene appears in the pane; `None` when it is behind the camera.
    fn project(&self, point: Vec3) -> Option<egui::Pos2> {
        let clip = self.view_projection * point.extend(1.0);
        if clip.w <= f32::EPSILON {
            return None;
        }
        let ndc = clip.xy() / clip.w;
        Some(egui::pos2(
            self.rect.left() + (0.5 + ndc.x * 0.5) * self.rect.width(),
            self.rect.top() + (0.5 - ndc.y * 0.5) * self.rect.height(),
        ))
    }
}
