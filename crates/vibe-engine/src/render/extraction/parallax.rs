//! Layers that follow the camera by a part (REQ-RND-070, ADR-0111).
//!
//! The move of each layer is found from the camera of the frame, after the systems of the game
//! have run, so a layer is drawn where the camera sees it in the same frame. Sprites take it
//! into their rows; a tile layer keeps its blocks and gives it to the shader.

use std::collections::{HashMap, HashSet};

use glam::{DVec3, Mat4, Vec3};
use vibe_core::ecs::{Active, Entity, World};
use vibe_core::{Children, Parent};

use super::CameraData;
use crate::parallax::Parallax;

/// What layers follow: the place in the world of the camera that the frame is drawn from,
/// between two steps of physics if it moves with them, and before it is put on whole pixels of
/// the art. Its right and its up are those of the view of the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Followed(Vec3);

impl Followed {
    /// The camera at `place`, a matrix from the camera to the world.
    pub(crate) fn new(place: &Mat4) -> Self {
        Self(place.w_axis.truncate())
    }

    /// How far a layer with this factor is drawn from its place, along the right and the up of
    /// `camera`, the camera of the frame.
    pub(crate) fn shift(&self, camera: &CameraData, [x, y]: [f32; 2]) -> Vec3 {
        let turn = camera.view.transpose();
        let seen = [turn.x_axis, turn.y_axis].map(|axis| axis.truncate().as_dvec3());
        let [right, up] = camera.art_grid.map_or(seen, |grid| grid.axes());
        let position = self.0.as_dvec3();
        let along = |factor: f32, axis: DVec3| (1.0 - f64::from(factor)) * position.dot(axis);
        let along = [along(x, right), along(y, up)];
        let shift = match &camera.art_grid {
            Some(grid) => grid.whole_move(along),
            None => right * along[0] + up * along[1],
        };
        shift.as_vec3()
    }
}

/// How far each entity under a [`Parallax`] is drawn from its place in this frame.
#[derive(Default)]
pub(super) struct LayerShifts {
    by_entity: HashMap<Entity, Vec3>,
    /// The layers whose factor means nothing, which the log named.
    wrong: HashSet<Entity>,
}
vibe_core::resource!(LayerShifts);

impl LayerShifts {
    /// The shifts of this frame. `None` when nothing is drawn elsewhere.
    pub(super) fn of(world: &World) -> Option<&Self> {
        let shifts = world.get_resource::<Self>();
        shifts.filter(|shifts| !shifts.by_entity.is_empty())
    }

    /// How far an entity is drawn from its place.
    pub(super) fn shift_of(shifts: Option<&Self>, entity: Entity) -> Vec3 {
        let shift = shifts.and_then(|shifts| shifts.by_entity.get(&entity));
        shift.copied().unwrap_or(Vec3::ZERO)
    }
}

/// Finds the shifts of this frame from the camera that the frame is drawn from. Without one,
/// as in the view of the editor, nothing is shifted.
pub(super) fn find_layer_shifts(world: &mut World, camera: &CameraData) {
    let followed = camera.followed.as_ref();
    let mut query = world.query_filtered::<(Entity, &Parallax), Active>();
    let roots: Vec<(Entity, Parallax)> = match followed {
        Some(_) => query.iter(world).map(|(e, p)| (e, *p)).collect(),
        None => Vec::new(),
    };
    let Some(followed) = followed.filter(|_| !roots.is_empty()) else {
        world.remove_resource::<LayerShifts>();
        return;
    };
    let mut shifts = world.remove_resource::<LayerShifts>().unwrap_or_default();
    shifts.by_entity.clear();
    let wrong_before = std::mem::take(&mut shifts.wrong);
    for (entity, parallax) in roots {
        if !parallax.factor.iter().all(|factor| factor.is_finite()) {
            if !wrong_before.contains(&entity) {
                log::warn!(
                    "The `Parallax` of entity {entity:?} moves nothing: each number of `factor` \
                     has to be finite"
                );
            }
            shifts.wrong.insert(entity);
            continue;
        }
        let shift = followed.shift(camera, parallax.factor);
        shift_with_children(world, entity, shift, &mut shifts.by_entity);
    }
    world.insert_resource(shifts);
}

/// Writes the shift of an entity and of everything under it, down to an entity with a
/// `Parallax` of its own.
fn shift_with_children(
    world: &World,
    root: Entity,
    shift: Vec3,
    shifts: &mut HashMap<Entity, Vec3>,
) {
    let mut open = vec![root];
    while let Some(entity) = open.pop() {
        if shifts.insert(entity, shift).is_some() {
            // The parents of the entity form a cycle.
            continue;
        }
        let Some(children) = world.get::<Children>(entity) else {
            continue;
        };
        open.extend(children.iter().copied().filter(|&child| {
            let parent = world.get::<Parent>(child);
            let is_child = parent.is_some_and(|parent| parent.0 == entity);
            is_child && world.is_active(child) && world.get::<Parallax>(child).is_none()
        }));
    }
}

#[cfg(test)]
mod tests;
