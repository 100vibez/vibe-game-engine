//! The transform gizmo projects [`crate::gizmo`] handles into the scene pane.
//! It follows the first of [`EditorSession::gizmo_entities`] in world or local
//! axes ([`GizmoSpace`]). Drags map world motion back through the parent
//! (REQ-EDITOR-069). Shift moves along surfaces in 3D edit mode (REQ-EDITOR-279).
//! Plane handles live in [`super::gizmo_2d`] (REQ-EDITOR-148).

use glam::{Mat4, Quat, Vec3};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_renderer::Ray;

use crate::gizmo::{
    pick_axis, snap_move, snap_scale, snap_turn, GizmoAxis, GizmoDragState, GizmoMode,
};
use crate::session::{EditorSession, GizmoSpace};
use crate::world_transform::rotation_of;

use super::{gizmo_2d, View};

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

/// What the gizmo remembers between frames.
#[derive(Default)]
pub(super) struct GizmoState {
    /// The handle under the pointer.
    hovered: GizmoAxis,
    /// The drag in progress.
    drag: Option<Drag>,
}

/// A drag in progress: the old gizmo's drag, worked out in the frame of the handles. Its
/// start position is the world position of the entity; its rotation and scale are the
/// entity's own.
struct Drag {
    surface: Option<crate::session::Alignment>,
    state: GizmoDragState,
    /// The rotation of the handles when the drag began.
    frame: Quat,
    /// The entity's own transform when the drag began.
    start: Transform,
    /// The world matrix of the entity's parent, which the drag does not change.
    parent: Mat4,
}

/// The gizmo of this frame: the active tool on the first of the entities that a drag changes.
struct Gizmo {
    mode: GizmoMode,
    entity: Uuid,
    /// The entity's own transform, relative to its parent.
    transform: Transform,
    /// The world matrix of the entity's parent: the identity when it has none.
    parent: Mat4,
    /// The rotation of the handles: none for the axes of the world, the entity's world
    /// rotation for its own.
    frame: Quat,
    /// Whether the viewport is in the 2D mode.
    two_d: bool,
}

impl Gizmo {
    /// `None` when no gizmo is shown: with the Select tool, with no selection, while the
    /// scene cannot be changed ([`EditorSession::scene_editable`]), and while a game in the
    /// Viewport does not say where it draws the entity.
    ///
    /// The gizmo is where the picture shows the entity: in the game's picture where the game
    /// draws it ([`EditorSession::gizmo_place`], REQ-EDITOR-273).
    fn current(session: &EditorSession) -> Option<Self> {
        let mode = session.gizmo_mode;
        if mode == GizmoMode::Select || !session.scene_editable() {
            return None;
        }
        let entity = *session.gizmo_entities().first()?;
        let (transform, parent) = session.gizmo_place(entity)?;
        let frame = match session.gizmo_space {
            GizmoSpace::World => Quat::IDENTITY,
            GizmoSpace::Local => (rotation_of(parent) * transform.rotation).normalize(),
        };
        Some(Self {
            mode,
            entity,
            transform,
            parent,
            frame,
            two_d: session.camera.two_d,
        })
    }

    /// The world position of the entity.
    fn position(&self) -> Vec3 {
        self.parent.transform_point3(self.transform.position)
    }

    /// The length of a handle in the scene's units.
    fn size(&self, view: &View) -> f32 {
        view.size_distance(self.position()) * SIZE_PER_DISTANCE
    }

    /// The handle under a point of the pane, and where the ray through it meets the handle.
    fn hit(&self, view: &View, point: egui::Pos2) -> (GizmoAxis, Option<Vec3>) {
        let centre = gizmo_2d::has_centre(self.mode, self.two_d);
        let on_centre = centre.then(|| gizmo_2d::centre_hit(view, self.position(), point));
        if let Some(hit) = on_centre.flatten() {
            return hit;
        }
        let distance = view.size_distance(self.position());
        let ray = ray_in_frame(&view.ray(point), self.position(), self.frame);
        pick_axis(&ray, self.mode, self.position(), distance, self.axes())
    }

    /// The handles along axes.
    fn axes(&self) -> &'static [GizmoAxis] {
        gizmo_2d::axes(self.mode, self.two_d)
    }
}

impl GizmoState {
    /// Ends a drag in progress, as one undo step, and forgets the handle under the pointer:
    /// the pane no longer has the pointer for the gizmo.
    pub(super) fn stop(&mut self, session: &mut EditorSession) {
        self.hovered = GizmoAxis::None;
        if self.drag.take().is_some() {
            session.end_transform_drag();
        }
    }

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
        self.follow_or_end(response, view, session);
        self.drag.is_some() || self.hovered != GizmoAxis::None
    }

    /// Lets a drag in progress follow the pointer, and ends it when the button is up.
    fn follow_or_end(
        &mut self,
        response: &egui::Response,
        view: &View,
        session: &mut EditorSession,
    ) {
        let Some(drag) = &self.drag else {
            return;
        };
        // Include the release point even if there was no intervening move event.
        if let Some((alignment, p)) = drag.surface.zip(response.interact_pointer_pos()) {
            session.slide(&view.ray(p), view.camera_position, alignment);
        }
        if !response.dragged_by(egui::PointerButton::Primary) {
            self.drag = None;
            session.end_transform_drag();
            return;
        }
        if drag.surface.is_some() {
            return;
        }
        // Ctrl (Cmd on macOS) does the opposite of the switch of snapping.
        let inverted = response.ctx.input(|input| input.modifiers.command);
        let snap = session.snapping.on != inverted;
        if let Some(point) = response.interact_pointer_pos() {
            follow(drag, &view.ray(point), view, session, snap);
        }
    }

    /// Starts a drag when the button went down on a handle.
    fn start(&mut self, ui: &egui::Ui, view: &View, session: &mut EditorSession, gizmo: &Gizmo) {
        let Some(origin) = ui.input(|input| input.pointer.press_origin()) else {
            return;
        };
        let (axis, Some(point)) = gizmo.hit(view, origin) else {
            return;
        };
        if axis == GizmoAxis::None {
            return;
        }
        let surface = gizmo.mode == GizmoMode::Translate
            && !gizmo.two_d
            && !session.game_in_viewport()
            && ui.input(|i| i.modifiers.shift);
        let started = if surface {
            session.begin_slide(gizmo.entity)
        } else {
            session.begin_transform_drag(gizmo.entity)
        };
        if !started {
            return;
        }
        self.hovered = axis;
        self.drag = Some(Drag {
            surface: surface.then_some(session.alignment),
            state: GizmoDragState {
                axis,
                mode: gizmo.mode,
                start_position: gizmo.position(),
                start_rotation: gizmo.transform.rotation,
                start_scale: gizmo.transform.scale,
                start_world_point: point,
            },
            frame: gizmo.frame,
            start: gizmo.transform,
            parent: gizmo.parent,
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
        let active = self
            .drag
            .as_ref()
            .map_or(self.hovered, |drag| drag.state.axis);
        let size = gizmo.size(view);
        if gizmo_2d::has_centre(gizmo.mode, gizmo.two_d) {
            let axis = GizmoAxis::Plane;
            gizmo_2d::paint_centre(painter, centre, colour(axis, axis == active));
        }
        for &axis in gizmo.axes() {
            let colour = colour(axis, axis == active);
            let tip = gizmo.position() + gizmo.frame * axis.direction() * size;
            match gizmo.mode {
                GizmoMode::Translate => paint_arrow(painter, view, centre, tip, colour),
                GizmoMode::Rotate => {
                    paint_ring(painter, view, &gizmo, axis, size, colour);
                }
                GizmoMode::Scale => paint_scale_handle(painter, view, centre, tip, colour),
                GizmoMode::Select => {}
            }
        }
    }
}

/// Where the centre of the gizmo of this frame is in the pane, when one is shown.
pub(super) fn centre(view: &View, session: &EditorSession) -> Option<egui::Pos2> {
    view.project(Gizmo::current(session)?.position())
}

/// Project conservative bounds of the handle hit volumes used by pick_axis.
/// Subdivide shafts and rings so badges can still fit between handles.
pub(super) fn handle_bounds(view: &View, session: &EditorSession) -> Vec<egui::Rect> {
    let Some(g) = Gizmo::current(session) else {
        return vec![];
    };
    let size = g.size(view);
    let mut bounds = vec![];
    for axis in g.axes() {
        let d = axis.direction();
        if g.mode == GizmoMode::Rotate {
            let u = d.any_orthonormal_vector();
            let v = d.cross(u);
            for i in 0..RING_SEGMENTS {
                let t = std::f32::consts::TAU * i as f32 / RING_SEGMENTS as f32;
                // The pick band is 0.15 wide on each side. Another 0.05
                // covers the half interval to the neighbouring sample.
                let offset = (u * t.cos() + v * t.sin()) * RING_RADIUS;
                bounds.push(g.bounds(view, offset * size, 0.2 * size));
            }
        } else {
            // Eight segments, each with half length 1/16, plus the 0.15
            // picking radius. Include the scale box at the end.
            for i in 0..=8 {
                bounds.push(g.bounds(view, d * (size * i as f32 / 8.0), 0.2125 * size));
            }
        }
    }
    bounds
}

impl Gizmo {
    fn bounds(&self, view: &View, offset: Vec3, radius: f32) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        for i in 0..8 {
            let side = |bit| if i & bit == 0 { -radius } else { radius };
            let corner = offset + Vec3::new(side(1), side(2), side(4));
            let Some(p) = view.project(self.position() + self.frame * corner) else {
                return view.rect;
            };
            rect.extend_with(p);
        }
        rect
    }
}

/// Whether Escape was pressed in this frame; the key press is used up.
fn escape_pressed(ui: &egui::Ui) -> bool {
    ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// `ray` as seen from handles turned by `frame` around `centre`. In that frame the handles
/// point along the axes of the world, which is what the old gizmo's math expects.
fn ray_in_frame(ray: &Ray, centre: Vec3, frame: Quat) -> Ray {
    let inverse = frame.inverse();
    Ray {
        origin: centre + inverse * (ray.origin - centre),
        direction: inverse * ray.direction,
    }
}

/// Gives the entity of the gizmo the transform that puts the grabbed point under the pointer,
/// in whole steps when `snap` (REQ-EDITOR-141); the session gives the other dragged entities
/// the same change.
fn follow(drag: &Drag, ray: &Ray, view: &View, session: &mut EditorSession, snap: bool) {
    let (state, frame, start) = (&drag.state, drag.frame, drag.start);
    let steps = snap.then_some(session.snapping);
    if state.axis == GizmoAxis::Plane {
        let size = view.size_distance(state.start_position) * SIZE_PER_DISTANCE;
        let moved = gizmo_2d::follow_centre(state, (ray, size), (start, drag.parent), steps);
        if let Some(transform) = moved {
            session.drag_transform(transform);
        }
        return;
    }
    let at = state.start_position;
    let ray = ray_in_frame(ray, at, frame);
    let camera = at + frame.inverse() * (view.camera_position - at);
    let axis = state.axis.direction();
    let transform = match state.mode {
        GizmoMode::Translate => state
            .calculate_translate_delta(&ray, camera, at)
            .map(|position| {
                let mut world = at + frame * (position - at);
                if let Some(steps) = steps {
                    let on_grid = frame == Quat::IDENTITY;
                    world = snap_move(at, world, frame * axis, steps.move_step, on_grid);
                }
                let position = drag.parent.inverse().transform_point3(world);
                Transform { position, ..start }
            }),
        GizmoMode::Rotate => state
            .calculate_rotate_delta(&ray, camera, at)
            .map(|mut rotation| {
                if let Some(steps) = steps {
                    let turn = rotation * state.start_rotation.inverse();
                    rotation = snap_turn(turn, axis, steps.rotate_step) * state.start_rotation;
                }
                Transform {
                    rotation: turned(rotation, state.start_rotation, frame, drag.parent),
                    ..start
                }
            }),
        GizmoMode::Scale => state
            .calculate_scale_delta(&ray, camera, at)
            .map(|scale| match steps {
                Some(steps) => snap_scale(start.scale, scale, steps.scale_step),
                None => scale,
            })
            .map(|scale| Transform { scale, ..start }),
        GizmoMode::Select => None,
    };
    if let Some(transform) = transform {
        session.drag_transform(transform);
    }
}

/// The entity's own rotation after a rotate drag. `in_frame` is the answer of the old gizmo's
/// math, a turn around an axis of the frame before `start`; the turn is taken around the
/// handle's real axis in the world, and then into the space of the entity's `parent`.
fn turned(in_frame: Quat, start: Quat, frame: Quat, parent: Mat4) -> Quat {
    let parent = rotation_of(parent);
    if frame == Quat::IDENTITY && parent == Quat::IDENTITY {
        return in_frame;
    }
    let turn = in_frame * start.inverse();
    let in_world = frame * turn * frame.inverse();
    (parent.inverse() * in_world * parent * start).normalize()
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
    gizmo: &Gizmo,
    axis: GizmoAxis,
    size: f32,
    colour: egui::Color32,
) {
    let (u, v) = match axis {
        GizmoAxis::X => (Vec3::Y, Vec3::Z),
        GizmoAxis::Y => (Vec3::Z, Vec3::X),
        GizmoAxis::Z => (Vec3::X, Vec3::Y),
        GizmoAxis::None | GizmoAxis::Plane => return,
    };
    let (u, v) = (gizmo.frame * u, gizmo.frame * v);
    let centre = gizmo.position();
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
