//! Where an entity is in the world, read from the `Transform`s of it and of its parents.
//!
//! Physics runs in the fixed step, before the frame computes `GlobalTransform`. An entity
//! made in this frame has no world transform yet, so physics computes the one it needs.

use glam::{Mat4, Quat, Vec3};
use vibe_core::components::{Parent, Transform};
use vibe_core::ecs::{Entity, Query};

/// What a walk up the parents reads of an entity: its own matrix, when it has one, and the
/// entity over it.
pub(crate) type Node = (Option<Mat4>, Option<Entity>);

/// The components the walk reads.
pub(crate) type Nodes<'w, 's> =
    Query<'w, 's, (Option<&'static Transform>, Option<&'static Parent>)>;

/// Position, rotation and scale of an entity in the world.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Place {
    pub(crate) fn of(matrix: Mat4) -> Self {
        let (scale, rotation, position) = matrix.to_scale_rotation_translation();
        Self {
            position,
            rotation,
            scale,
        }
    }
}

/// The place of an entity, from its `Transform` and those of the entities over it.
pub(crate) fn place_of(entity: Entity, nodes: &Nodes) -> Place {
    Place::of(world_matrix(entity, |entity| {
        let (transform, parent) = nodes.get(entity)?;
        Some((
            transform.map(Transform::to_matrix),
            parent.map(|parent| parent.0),
        ))
    }))
}

/// The world matrix of an entity. `node` says what the walk reads of an entity, `None`
/// for one that does not exist.
///
/// An entity without a matrix moves nothing, as in the world transforms of the frame. A
/// chain of parents that comes back to an entity it passed is cut there.
pub(crate) fn world_matrix(entity: Entity, node: impl Fn(Entity) -> Option<Node>) -> Mat4 {
    let mut passed: Vec<Entity> = Vec::new();
    let mut world = Mat4::IDENTITY;
    let mut current = Some(entity);
    while let Some(entity) = current {
        if passed.contains(&entity) {
            break;
        }
        passed.push(entity);
        let Some((local, parent)) = node(entity) else {
            break;
        };
        if let Some(local) = local {
            world = local * world;
        }
        current = parent;
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::ecs::World;

    fn walk(world: &World, entity: Entity) -> Mat4 {
        world_matrix(entity, |entity| {
            let transform = world.get::<Transform>(entity);
            let parent = world.get::<Parent>(entity);
            Some((
                transform.map(Transform::to_matrix),
                parent.map(|parent| parent.0),
            ))
        })
    }

    #[test]
    fn req_phys_005_the_place_of_a_child_includes_its_parents() {
        let mut world = World::default();
        let top = world.spawn(Transform::from_xyz(10.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)));
        // An entity without a transform moves nothing.
        let middle = world.spawn(Parent(top));
        let child = world.spawn((Transform::from_xyz(1.0, 2.0, 3.0), Parent(middle)));

        let place = Place::of(walk(&world, child));

        assert!(place.position.abs_diff_eq(Vec3::new(12.0, 4.0, 6.0), 1e-5));
        assert!(place.scale.abs_diff_eq(Vec3::splat(2.0), 1e-5));
    }

    #[test]
    fn req_phys_005_a_cycle_of_parents_ends_the_walk() {
        let mut world = World::default();
        let a = world.spawn(Transform::from_xyz(1.0, 0.0, 0.0));
        let b = world.spawn((Transform::from_xyz(0.0, 1.0, 0.0), Parent(a)));
        world.insert(a, Parent(b));

        let place = Place::of(walk(&world, b));

        assert!(place.position.is_finite());
    }
}
