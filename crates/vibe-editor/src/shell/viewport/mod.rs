//! The Viewport pane: the rendered scene with its controls floating over it, the camera
//! controls, picking, the transform gizmos, the context menu and the drop of an asset.
//!
//! The scene is rendered elsewhere ([`crate::window`]) into the texture of [`ViewportLink`].
//! This pane paints that texture, draws the markers and the gizmo over it with the egui
//! painter and turns the pointer into operations of the session, so it needs no GPU device.

mod axis_gizmo;
mod camera;
mod collider_outline;
mod controls;
mod game_tools;
mod game_view;
mod gizmo;
mod gizmo_2d;
mod gizmos_menu;
mod input_strip;
mod markers;
mod menu;
mod menus;
mod pick;
mod sprite_outline;
mod stats;
mod widgets;

pub use markers::{DrawnMarker, MarkerLink};
pub use stats::ViewportStats;

use glam::{Vec2, Vec3};
use vibe_renderer::{CameraView, Ray};

use crate::session::{EditorSession, GizmoMode};

use super::assets::DraggedAsset;
use super::ViewportLink;

/// The colour that marks what is selected: the outline around a mesh, and a marker.
pub(crate) const SELECTION_COLOUR: egui::Color32 = super::theme::tokens::VIEWPORT_SELECTION;

/// What the Viewport pane remembers between frames.
#[derive(Default)]
pub(super) struct ViewportState {
    pub(super) focus_picture: bool,
    pub(super) chooser: markers::Chooser,
    gizmo: gizmo::GizmoState,
    menu: menu::MenuState,
    controls: controls::ControlsState,
}

/// Keep the pane intact for the play frame. Only the picture determines the
/// size sent to the game and the bounds of pointer input and editor tools.
fn picture(
    ui: &mut egui::Ui,
    session: &mut EditorSession,
    link: &mut ViewportLink,
    focus: bool,
) -> egui::Response {
    let mut rect = ui.available_rect_before_wrap();
    let strip = input_strip::Strip::layout(ui, rect, session);
    if let Some(strip) = &strip {
        rect.min.y = strip.bottom();
    }
    let scale = ui.ctx().pixels_per_point();
    link.rect = rect;
    // A pane with no area asks for 0, and the picture keeps its last size. A negative size
    // turns into 0 too.
    link.size_px = pixels(rect, scale);
    let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
    input_strip::show(ui, &response, session, strip, focus);
    response
}

fn pixels(rect: egui::Rect, scale: f32) -> [u32; 2] {
    [
        (rect.width() * scale).round() as u32,
        (rect.height() * scale).round() as u32,
    ]
}

/// Draws the Viewport pane.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &mut EditorSession,
    link: &mut ViewportLink,
    state: &mut ViewportState,
) {
    let response = picture(ui, session, link, std::mem::take(&mut state.focus_picture));
    let rect = response.rect;
    if session.game_in_viewport() {
        link.markers.drawn.clear();
        show_game(ui, &response, session, link, state);
        return;
    }
    paint_scene(ui, rect, link.texture);

    // The camera of the mode of the active scene (REQ-EDITOR-148).
    session.follow_view_mode();
    let enabled = !state.chooser.active();
    let can_click = enabled && navigate(ui, &response, session, state);
    let start = next_shape(ui);
    let controls = overlays(ui, rect, session, link, state);
    let view = View::new(rect, session);
    let controls_end = next_shape(ui);
    let frame = markers::Frame::new(&view, session, &mut link.markers, &controls);
    frame.paint(ui, &response, session);
    if !frame.interact(&response, session, state, can_click) {
        if can_click && response.clicked() {
            click(ui, &response, (&view, &link.markers), session);
        }
        state.menu.show(&response, (&view, &link.markers), session);
        drop_asset(&response, &view, session);
    }
    sprite_outline::paint(&ui.painter_at(rect), &view, session);
    collider_outline::paint(&ui.painter_at(rect), &view, session);
    state.gizmo.paint(&ui.painter_at(rect), &view, session);
    controls_on_top(ui, start..controls_end);
}

fn next_shape(ui: &egui::Ui) -> usize {
    ui.ctx()
        .graphics_mut(|g| g.entry(ui.layer_id()).next_idx().0)
}

/// Measure the live controls once, then move their clipped shapes above the scene
/// tools. Popups live on other layers. Keep the clips and per-shape transforms.
fn controls_on_top(ui: &egui::Ui, controls: std::ops::Range<usize>) {
    use egui::{layers::ShapeIdx, Shape};
    ui.ctx().graphics_mut(|g| {
        let layer = g.entry(ui.layer_id());
        if layer.next_idx().0 == controls.end {
            return;
        }
        for i in controls {
            let placeholder = egui::epaint::ClippedShape::new(egui::Rect::NOTHING, Shape::Noop);
            let mut slot = placeholder;
            layer.mutate_shape(ShapeIdx(i), |s| std::mem::swap(s, &mut slot));
            let top = layer.add(egui::Rect::NOTHING, Shape::Noop);
            layer.mutate_shape(top, |s| *s = slot);
        }
    });
}

fn navigate(
    ui: &egui::Ui,
    response: &egui::Response,
    session: &mut EditorSession,
    state: &mut ViewportState,
) -> bool {
    let rect = response.rect;
    let alt = ui.input(|input| input.modifiers.alt);
    let view = View::new(rect, session);
    let on_handle = state.gizmo.interact(ui, response, &view, session, alt);
    let two_d = session.camera.two_d;
    let flying = !two_d && camera::fly(ui, response, &mut session.camera);
    let busy = state.gizmo.is_dragging() || flying;
    if !busy && two_d {
        camera::input_2d(ui, response, &view, &mut session.camera);
    } else if !busy {
        camera::input(ui, response, &mut session.camera);
    }
    if response.hovered() && !flying && !ui.ctx().text_edit_focused() {
        keys(ui, session);
    }
    !alt && !on_handle && !busy && !response.drag_stopped()
}

fn primary_click(response: &egui::Response) -> bool {
    // egui also accepts a click just outside a widget within its interaction radius.
    // Require both endpoints inside, even for a short movement across the edge.
    let id = response.id.with("pressed_inside");
    let mut pressed = response
        .ctx
        .data(|d| d.get_temp::<bool>(id).unwrap_or_default());
    let mut complete = false;
    response.ctx.input(|input| {
        for event in &input.events {
            if let egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: down,
                ..
            } = event
            {
                complete = !down && pressed && response.rect.contains(*pos);
                pressed = *down && response.rect.contains(*pos);
            }
        }
    });
    response.ctx.data_mut(|d| d.insert_temp(id, pressed));
    complete && response.clicked_by(egui::PointerButton::Primary)
}

/// Draws the game that plays in the pane of `response`. While the game has the pointer and
/// the keys of the pane, the editor's tools wait; otherwise they work on the game's picture
/// (REQ-EDITOR-273).
fn show_game(
    ui: &mut egui::Ui,
    response: &egui::Response,
    session: &mut EditorSession,
    link: &mut ViewportLink,
    state: &mut ViewportState,
) {
    let rect = response.rect;
    let clip = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(rect));
    game_view::show(ui, rect, session, link);
    if let Some(asset) = response.dnd_release_payload::<DraggedAsset>() {
        if let DraggedAsset::Model(path) = asset.as_ref() {
            let at = response.ctx.input(|input| input.pointer.interact_pos());
            let view = View::of_game(rect, session);
            let ray = at.zip(view).map(|(p, v)| (v.ray(p), v.camera_position));
            session.drop_in_game(path.clone(), ray);
        }
    }
    if session.game_has_input() || link.size_px.contains(&0) {
        state.gizmo.stop(session);
    } else {
        game_tools::show(ui, response, session, state);
    }
    ui.set_clip_rect(clip);
}

/// What floats over the picture: the controls, the axis gizmo, the statistics and the
/// messages (REQ-EDITOR-140).
fn overlays(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    session: &mut EditorSession,
    link: &ViewportLink,
    state: &mut ViewportState,
) -> Vec<egui::Rect> {
    if session.active_document().is_none() {
        stats::message(ui, rect, "No scene is open", None);
        return vec![];
    }
    let mut areas = controls::show(ui, rect, session, &mut state.controls).to_vec();
    // The camera of the 2D mode does not turn (REQ-EDITOR-148).
    if !session.camera.two_d {
        areas.extend(axis_gizmo::show(ui, rect, session));
    }
    let mut covered = None;
    if session.show_stats {
        let lines = stats::lines(&link.stats, session, link.size_px);
        covered = Some(stats::show(ui, rect, &lines));
        // The frame rate is that of the editor at work, not of an idle window.
        ui.ctx().request_repaint();
    }
    // What the picture does not show, and render settings that are not those of the
    // project (REQ-EDITOR-070, REQ-EDITOR-095), in one message.
    let notes = [session.viewport_render().1, session.left_out_text()];
    let notes: Vec<String> = notes.into_iter().flatten().collect();
    if !notes.is_empty() {
        areas.push(stats::message(ui, rect, &notes.join(". "), covered));
    }
    areas.extend(covered);
    areas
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
                .rect_filled(rect, 0.0, super::theme::tokens::BG_PANEL);
        }
    }
}

/// A click selects the entity under the pointer, or clears the selection when there is none.
/// With Ctrl (Cmd on macOS) it adds the entity to the selection or removes it, and leaves the
/// selection as it is when there is none.
fn click(
    ui: &egui::Ui,
    response: &egui::Response,
    (view, markers): (&View, &markers::MarkerLink),
    session: &mut EditorSession,
) {
    let Some(position) = response.interact_pointer_pos() else {
        return;
    };
    if session.active_document().is_none() {
        return;
    }
    let hit = pick::entity_at(position, view, session, markers);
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
    tool_keys(ui, session);
    if pressed(Key::F) {
        session.focus_on_selection();
    }
    if pressed(Key::Home) {
        session.camera.reset();
    }
}

/// Q, W, E and R choose the tool.
fn tool_keys(ui: &egui::Ui, session: &mut EditorSession) {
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
}

/// An asset dropped from the Assets pane: a model becomes an entity at the point of the
/// surface under the pointer, and a scene is opened.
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
            session.drop_model(path, &ray, view.camera_position, session.alignment, None);
        }
        DraggedAsset::Scene(path) => {
            session.open_scene(path);
        }
        DraggedAsset::Other(_) => {}
    }
}

/// How the camera maps the scene to the pane: rays from points of the pane, and points of
/// the scene to the pane.
struct View {
    rect: egui::Rect,
    camera: CameraView,
    camera_position: Vec3,
    /// The distance of the focus point while the projection is orthographic, where sizes on
    /// the screen do not follow the distance.
    orthographic_distance: Option<f32>,
    /// The units of `camera` to a point of the pane, across and down: 1 for the editor's
    /// camera, the pixels of the frame to a point for the camera of a game, whose frame is
    /// stretched over the pane (ADR-0130).
    scale: Vec2,
}

impl View {
    fn new(rect: egui::Rect, session: &EditorSession) -> Self {
        Self {
            rect,
            camera: session.camera.view(Vec2::new(rect.width(), rect.height())),
            camera_position: session.camera.position(),
            orthographic_distance: session
                .camera
                .orthographic
                .then_some(session.camera.distance),
            scale: Vec2::ONE,
        }
    }

    /// The view of the camera of the game in the frame that the pane shows, stretched over
    /// the pane; `None` while the game says none (ADR-0130).
    fn of_game(rect: egui::Rect, session: &EditorSession) -> Option<Self> {
        let (camera, [width, height]) = session.game_camera()?;
        let scale = Vec2::new(width as f32 / rect.width(), height as f32 / rect.height());
        (scale.is_finite() && scale.min_element() > 0.0).then(|| Self {
            rect,
            camera,
            camera_position: camera.position(),
            orthographic_distance: None,
            scale,
        })
    }

    /// The distance that sets how large something at `point` is drawn: from the camera, or
    /// in orthographic projection that of the focus point, the same everywhere.
    fn size_distance(&self, point: Vec3) -> f32 {
        self.orthographic_distance
            .unwrap_or_else(|| self.camera_position.distance(point))
    }

    /// The ray of what the pane shows at a point of it.
    fn ray(&self, point: egui::Pos2) -> Ray {
        let local = point - self.rect.min;
        self.camera.ray(Vec2::new(local.x, local.y) * self.scale)
    }

    /// Where a point of the scene appears in the pane; `None` when it is behind the camera.
    fn project(&self, point: Vec3) -> Option<egui::Pos2> {
        let local = self.camera.point_of(point)? / self.scale;
        Some(self.rect.min + egui::vec2(local.x, local.y))
    }
}
