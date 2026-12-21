//! Where the frame draws what physics moves: between the last two steps of the simulation
//! (REQ-PHYS-003, ADR-0022).
//!
//! `Transform` and `GlobalTransform` stay the pose after the last step. This module finds the
//! entities that are drawn at another place: the bodies that the last step moved, and what is
//! under them. In a world without physics it does nothing.

use std::collections::HashMap;

use glam::{Mat3, Mat4, Vec3, Vec4};
use vibe_core::ecs::{Entity, World};
use vibe_core::{Children, FixedTime, GlobalTransform, Parent, Pose, StepPoses, Transform};

/// The world matrices of the entities that are not drawn at their `GlobalTransform`.
#[derive(Default)]
pub(super) struct DrawnPlaces(HashMap<Entity, Mat4>);
vibe_core::resource!(DrawnPlaces);

impl DrawnPlaces {
    /// The places of this frame. `None` when every entity is drawn where it is.
    pub(super) fn of(world: &World) -> Option<&Self> {
        let places = world.get_resource::<Self>();
        places.filter(|places| !places.0.is_empty())
    }
}

/// The world matrix that an entity is drawn with. An entity without one is at the origin.
pub(super) fn drawn_place(places: Option<&DrawnPlaces>, world: &World, entity: Entity) -> Mat4 {
    place_of(places, entity, world.get::<GlobalTransform>(entity))
}

/// The same, for a caller that has read the world transform of the entity.
pub(super) fn place_of(
    places: Option<&DrawnPlaces>,
    entity: Entity,
    global: Option<&GlobalTransform>,
) -> Mat4 {
    if let Some(place) = places.and_then(|places| places.0.get(&entity)) {
        return *place;
    }
    global.map_or(Mat4::IDENTITY, GlobalTransform::matrix)
}

/// Finds the places for this frame. The cost follows what the last step moved.
pub(super) fn find_drawn_places(world: &mut World) {
    if !world.contains_resource::<StepPoses>() {
        return;
    }
    let mut places = world.remove_resource::<DrawnPlaces>().unwrap_or_default();
    places.0.clear();
    let poses = world.resource::<StepPoses>();
    let fixed = world.get_resource::<FixedTime>();
    let part = fixed.map_or(1.0, FixedTime::interpolation);
    let mut open = Vec::new();
    for entity in poses.entities() {
        if !world.is_active(entity) {
            continue;
        }
        if let Some(shift) = shift_of(world, poses, entity, part) {
            open.push(entity);
            place_with_children((world, poses), &mut open, &shift, &mut places);
        }
    }
    world.insert_resource(places);
}

/// How far an entity is drawn from its world transform. `None` when it is drawn there.
fn shift_of(world: &World, poses: &StepPoses, entity: Entity, part: f32) -> Option<Shift> {
    let transform = world.get::<Transform>(entity)?;
    let to = poses.drawn(entity, transform, part)?;
    let from = match poses.after(entity, transform) {
        Some(after) => after,
        None => pose_in_world(world, entity, transform)?,
    };
    (from != to).then(|| Shift::new(from, to))
}

/// The pose of an entity in the world, from its transforms. It is needed for a body whose
/// `Transform` is ahead of the simulation.
fn pose_in_world(world: &World, entity: Entity, transform: &Transform) -> Option<Pose> {
    if world.get::<Parent>(entity).is_none() {
        return Some(Pose::of(transform));
    }
    let global = world.get::<GlobalTransform>(entity)?;
    let (_, rotation, position) = global.matrix().to_scale_rotation_translation();
    Some(Pose { position, rotation })
}

/// Writes the places of the body in `open` and of everything under it.
///
/// What is under a body keeps its place relative to the body. Another body under it has poses
/// of its own, so the walk ends there.
fn place_with_children(
    (world, poses): (&World, &StepPoses),
    open: &mut Vec<Entity>,
    shift: &Shift,
    places: &mut DrawnPlaces,
) {
    while let Some(entity) = open.pop() {
        // An entity without a transform is at the origin, also under a body.
        let global = world.get::<GlobalTransform>(entity);
        let place = global.map_or(Mat4::IDENTITY, |global| shift.apply(global.matrix()));
        if places.0.insert(entity, place).is_some() {
            // The parents of the entity form a cycle.
            continue;
        }
        let Some(children) = world.get::<Children>(entity) else {
            continue;
        };
        open.extend(children.iter().copied().filter(|&child| {
            let parent = world.get::<Parent>(child);
            parent.is_some_and(|parent| parent.0 == entity)
                && world.is_active(child)
                && !poses.contains(child)
        }));
    }
}

/// The way from one pose to another, for everything that goes with it.
struct Shift {
    from: Vec3,
    to: Vec3,
    /// `None` when only the position differs, so that nothing is rounded.
    turn: Option<Mat3>,
}

impl Shift {
    fn new(from: Pose, to: Pose) -> Self {
        let turned = from.rotation != to.rotation;
        Self {
            from: from.position,
            to: to.position,
            turn: turned.then(|| Mat3::from_quat(to.rotation * from.rotation.inverse())),
        }
    }

    /// Moves and turns a world matrix about the place of the body. The scale stays.
    fn apply(&self, matrix: Mat4) -> Mat4 {
        let turn = |vector: Vec3| self.turn.map_or(vector, |turn| turn * vector);
        let axis = |axis: Vec4| turn(axis.truncate()).extend(axis.w);
        let position = self.to + turn(matrix.w_axis.truncate() - self.from);
        Mat4::from_cols(
            axis(matrix.x_axis),
            axis(matrix.y_axis),
            axis(matrix.z_axis),
            position.extend(1.0),
        )
    }
}

#[cfg(test)]
mod tests;
