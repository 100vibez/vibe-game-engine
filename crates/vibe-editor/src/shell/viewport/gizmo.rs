//! The transform gizmo, drawn over the scene with the egui painter.
//!
//! Its handles and their hit tests are those of the old interface ([`crate::gizmo`]): three
//! arrows (Move), three rings (Rotate) or three lines ending in a box (Scale), along the world
//! axes, on the first of the entities that a drag changes
//! ([`EditorSession::gizmo_entities`]). The old gizmo is drawn with wgpu inside the scene;
//! here only its toolkit-free math is reused, and the handles are projected with the camera.

use glam::Vec3;
use uuid::Uuid;
use vibe_core::Transform;

use crate::gizmo::{pick_axis, GizmoAxis, GizmoDragState, GizmoMode};
use crate::picking::Ray;
use crate::session::EditorSession;

use super::View;

/// The length of a handle per unit of distance from the camera, as in
/// [`crate::gizmo::pick_axis`]: the gizmo keeps its size on screen.
const SIZE_PER_DISTANCE: f32 = 0.15;
/// The radius of a ring, as a share of the size of the gizmo (as in the hit test).
const RING_RADIUS: f32 = 0.8;
/// Where an arrow's head starts, as a share of its length.
const ARROW_HEAD_START: f32 = 0.75;
/// Half the width of an arrow's head, in points.
const ARROW_HEAD_HALF_WIDTH: f32 = 6.0;
/// Half the side of the box at the end of a scale handle, in points.
const SCALE_BOX_HALF_SIZE: f32 = 5.0;
/// The number of straight pieces a ring is drawn with.
const RING_SEGMENTS: usize = 64;
/// The width of a handle's line, in points.
const LINE_WIDTH: f32 = 2.5;
const AXES: [GizmoAxis; 3] = [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z];

/// What the gizmo remembers between frames.
#[derive(Default)]
pub(super) struct GizmoState {
    /// The handle under the pointer.
    hovered: GizmoAxis,
    /// The drag in progress.
    drag: Option<GizmoDragState>,
}

/// The gizmo of this frame: the active tool on the first of the entities that a drag changes.
struct Gizmo {
    mode: GizmoMode,
    entity: Uuid,
    transform: Transform,
}

impl Gizmo {
    /// `None` when no gizmo is shown: with the Select tool, with no selection, or in play mode.
    fn current(session: &EditorSession) -> Option<Self> {
        let mode = session.gizmo_mode;
        if mode == GizmoMode::Select || !session.play_state().is_editing() {
            return None;
        }
        let entity = *session.gizmo_entities().first()?;
        let transform = session.active_document()?.get_entity(entity)?.transform;
        Some(Self {
            mode,
            entity,
            transform,
        })
    }

    fn position(&self) -> Vec3 {
        self.transform.position
    }

    /// The length of a handle in the scene's units.
    fn size(&self, view: &View) -> f32 {
        view.camera_position.distance(self.position()) * SIZE_PER_DISTANCE
    }

    /// The handle under a point of the pane, and where the ray through it meets the handle.
    fn hit(&self, view: &View, point: egui::Pos2) -> (GizmoAxis, Option<Vec3>) {
        let distance = view.camera_position.distance(self.position());
        pick_axis(&view.ray(point), self.mode, self.position(), distance)
    }
}

impl GizmoState {
    /// Whether a handle is being dragged.
    pub(super) fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Follows the pointer: highlights the handle under it, starts a drag on a handle (not
    /// with Alt, which moves the camera), moves the entities while dragging and ends the drag
    /// as one undo step.
    ///
    /// Returns whether the pointer is on a handle or dragging one, so that the click is not
    /// taken as a selection.
    pub(super) fn interact(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        session: &mut EditorSession,
        alt: bool,
    ) -> bool {
        let Some(gizmo) = Gizmo::current(session) else {
            self.hovered = GizmoAxis::None;
            if self.drag.take().is_some() {
                session.end_transform_drag();
            }
            return false;
        };
        if self.drag.is_none() {
            let pointer = ui.input(|input| input.pointer.hover_pos());
            self.hovered = pointer
                .filter(|point| view.rect.contains(*point))
                .map_or(GizmoAxis::None, |point| gizmo.hit(view, point).0);
            if response.drag_started_by(egui::PointerButton::Primary) && !alt {
                self.start(ui, view, session, &gizmo);
            }
        }
        if self.drag.is_some() && escape_pressed(ui) {
            // The button is still down: nothing more happens until the next press.
            self.drag = None;
            session.cancel_transform_drag();
        }
        if let Some(drag) = &self.drag {
            if response.dragged_by(egui::PointerButton::Primary) {
                if let Some(point) = response.interact_pointer_pos() {
                    follow(drag, &view.ray(point), view, session);
                }
            } else {
                self.drag = None;
                session.end_transform_drag();
            }
        }
        self.drag.is_some() || self.hovered != GizmoAxis::None
    }

    /// Starts a drag when the button went down on a handle.
    fn start(&mut self, ui: &egui::Ui, view: &View, session: &mut EditorSession, gizmo: &Gizmo) {
        let Some(origin) = ui.input(|input| input.pointer.press_origin()) else {
            return;
        };
        let (axis, Some(point)) = gizmo.hit(view, origin) else {
            return;
        };
        if axis == GizmoAxis::None || !session.begin_transform_drag(gizmo.entity) {
            return;
        }
        self.hovered = axis;
        self.drag = Some(GizmoDragState {
            axis,
            mode: gizmo.mode,
            start_position: gizmo.transform.position,
            start_rotation: gizmo.transform.rotation,
            start_scale: gizmo.transform.scale,
            start_world_point: point,
        });
    }

    /// Draws the gizmo of this frame, the hovered or dragged handle brighter.
    pub(super) fn paint(&self, painter: &egui::Painter, view: &View, session: &EditorSession) {
        let Some(gizmo) = Gizmo::current(session) else {
            return;
        };
        let Some(centre) = view.project(gizmo.position()) else {
            return;
        };
        let active = self.drag.as_ref().map_or(self.hovered, |drag| drag.axis);
        let size = gizmo.size(view);
        for axis in AXES {
            let colour = colour(axis, axis == active);
            let tip = gizmo.position() + axis.direction() * size;
            match gizmo.mode {
                GizmoMode::Translate => paint_arrow(painter, view, centre, tip, colour),
                GizmoMode::Rotate => {
                    paint_ring(painter, view, gizmo.position(), axis, size, colour);
                }
                GizmoMode::Scale => paint_scale_handle(painter, view, centre, tip, colour),
                GizmoMode::Select => {}
            }
        }
    }
}

/// Whether Escape was pressed in this frame; the key press is used up.
fn escape_pressed(ui: &egui::Ui) -> bool {
    ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// Gives the entity of the gizmo the transform that puts the grabbed point under the pointer;
/// the session gives the other dragged entities the same change.
fn follow(drag: &GizmoDragState, ray: &Ray, view: &View, session: &mut EditorSession) {
    let camera = view.camera_position;
    let at = drag.start_position;
    let start = Transform {
        position: drag.start_position,
        rotation: drag.start_rotation,
        scale: drag.start_scale,
    };
    let transform = match drag.mode {
        GizmoMode::Translate => drag
            .calculate_translate_delta(ray, camera, at)
            .map(|position| Transform { position, ..start }),
        GizmoMode::Rotate => drag
            .calculate_rotate_delta(ray, camera, at)
            .map(|rotation| Transform { rotation, ..start }),
        GizmoMode::Scale => drag
            .calculate_scale_delta(ray, camera, at)
            .map(|scale| Transform { scale, ..start }),
        GizmoMode::Select => None,
    };
    if let Some(transform) = transform {
        session.drag_transform(transform);
    }
}

/// The colour of a handle: red, green or blue, brighter when it is hovered or dragged.
fn colour(axis: GizmoAxis, highlighted: bool) -> egui::Color32 {
    let [r, g, b, a] = axis
        .color(highlighted)
        .map(|channel| (channel * 255.0).round() as u8);
    let colour = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
    if highlighted {
        colour.lerp_to_gamma(egui::Color32::WHITE, 0.35)
    } else {
        colour
    }
}

fn paint_arrow(
    painter: &egui::Painter,
    view: &View,
    centre: egui::Pos2,
    tip: Vec3,
    colour: egui::Color32,
) {
    let Some(tip_point) = view.project(tip) else {
        return;
    };
    let base = centre + (tip_point - centre) * ARROW_HEAD_START;
    painter.line_segment([centre, base], (LINE_WIDTH, colour));
    let across = (tip_point - base).normalized().rot90() * ARROW_HEAD_HALF_WIDTH;
    let head = vec![tip_point, base + across, base - across];
    painter.add(egui::Shape::convex_polygon(
        head,
        colour,
        egui::Stroke::NONE,
    ));
}

fn paint_ring(
    painter: &egui::Painter,
    view: &View,
    centre: Vec3,
    axis: GizmoAxis,
    size: f32,
    colour: egui::Color32,
) {
    let (u, v) = match axis {
        GizmoAxis::X => (Vec3::Y, Vec3::Z),
        GizmoAxis::Y => (Vec3::Z, Vec3::X),
        GizmoAxis::Z => (Vec3::X, Vec3::Y),
        GizmoAxis::None => return,
    };
    let radius = size * RING_RADIUS;
    let points: Option<Vec<egui::Pos2>> = (0..=RING_SEGMENTS)
        .map(|i| {
            let angle = i as f32 / RING_SEGMENTS as f32 * std::f32::consts::TAU;
            view.project(centre + (u * angle.cos() + v * angle.sin()) * radius)
        })
        .collect();
    if let Some(points) = points {
        painter.line(points, (LINE_WIDTH, colour));
    }
}

fn paint_scale_handle(
    painter: &egui::Painter,
    view: &View,
    centre: egui::Pos2,
    tip: Vec3,
    colour: egui::Color32,
) {
    let Some(tip_point) = view.project(tip) else {
        return;
    };
    painter.line_segment([centre, tip_point], (LINE_WIDTH, colour));
    let square =
        egui::Rect::from_center_size(tip_point, egui::Vec2::splat(2.0 * SCALE_BOX_HALF_SIZE));
    painter.rect_filled(square, 0.0, colour);
}
