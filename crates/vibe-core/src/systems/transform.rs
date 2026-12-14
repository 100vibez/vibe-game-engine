//! The world transform of every entity, computed for what changed (REQ-CORE-016).

use crate::components::{Children, GlobalTransform, Parent, Transform};
use crate::ecs::{Changed, Entity, Query, RemovedComponents, World};
use glam::Mat4;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use vibe_ecs::engine::EngineWorld;

/// What the walk reads of an entity.
type Node = (
    Option<&'static Transform>,
    Option<&'static Parent>,
    Option<&'static Children>,
);

/// Writes the `GlobalTransform` of every entity whose place in the world changed.
///
/// - An entity without a `Parent` gets its `Transform`.
/// - An entity with a `Parent` gets the world transform of the parent multiplied by its
///   `Transform`. A parent without a `Transform` moves nothing.
///
/// The place of an entity is computed again only when its `Transform` or its `Parent`
/// changed, or that of an entity above it. In a frame in which nothing of that happened,
/// nothing is computed and no `GlobalTransform` counts as changed.
///
/// It runs in the phase `Derive`, after the logic of the game and before the picture
/// (REQ-CORE-001).
#[allow(clippy::needless_pass_by_value)]
pub fn propagate_transforms(
    moved: Query<(Entity, &Transform, Option<&Parent>, Option<&Children>), Changed<Transform>>,
    linked: Query<Entity, Changed<Parent>>,
    mut unlinked: RemovedComponents<Parent>,
    mut without: RemovedComponents<Transform>,
    nodes: Query<Node>,
    mut globals: Query<&mut GlobalTransform>,
) {
    let mut walk = Walk {
        nodes: &nodes,
        globals: &mut globals,
        done: EntitySet::default(),
        open: Vec::new(),
        reported: false,
    };
    // `for_each`, and not a `for` loop: the rows that did not change are then passed over
    // table by table, which is what takes the time when little moved.
    moved
        .iter()
        .for_each(|(entity, transform, parent, children)| {
            // The common case, without a walk: nothing above the entity and nothing under it.
            if parent.is_none() && children.is_none() {
                walk.write(entity, Some(transform.to_matrix()));
            } else {
                walk.start(entity);
            }
        });
    linked.iter().for_each(|entity| walk.start(entity));
    for entity in unlinked.read().chain(without.read()) {
        walk.start(entity);
    }
}

/// Computes the world transforms of a world that has no frame, as [`propagate_transforms`]
/// does in one. It sees what changed since it was called last on this world.
pub fn compute_global_transforms(world: &mut World) {
    world.run_kept(propagate_transforms);
}

/// One run of the system.
struct Walk<'a, 'wn, 'sn, 'wg, 'sg> {
    nodes: &'a Query<'wn, 'sn, Node>,
    globals: &'a mut Query<'wg, 'sg, &'static mut GlobalTransform>,
    /// The entities with a parent that were computed in this run. Each is computed once,
    /// so the run ends for any contents of `Parent` and `Children` (REQ-CORE-005).
    done: EntitySet,
    /// The entities that a walk down has still to compute: the entity, the world matrix
    /// of what is over it, and the parent whose list named it.
    open: Vec<(Entity, Option<Mat4>, Option<Entity>)>,
    /// Whether a cycle was written to the log in this run.
    reported: bool,
}

impl Walk<'_, '_, '_, '_, '_> {
    /// Computes an entity that changed, and every entity under it.
    fn start(&mut self, entity: Entity) {
        let Some((_, parent, _)) = self.nodes.get(entity) else {
            return;
        };
        let above = match parent {
            Some(_) if !self.done.insert(entity) => return,
            Some(parent) => self.world_of(parent.0, entity),
            None => None,
        };
        self.descend(entity, above);
    }

    /// The world matrix of `parent`, from the `Transform`s of it and of the entities above
    /// it. `None` when none of them has a `Transform`. A chain of parents that comes back
    /// to `below` or to an entity it passed is cut there.
    fn world_of(&mut self, parent: Entity, below: Entity) -> Option<Mat4> {
        // The common case: the parent is under no entity.
        if let Some((transform, None, _)) = self.nodes.get(parent) {
            return transform.map(Transform::to_matrix);
        }
        let mut passed = EntitySet::default();
        passed.insert(below);
        let mut locals = Vec::new();
        let mut current = Some(parent);
        while let Some(entity) = current {
            if !passed.insert(entity) {
                self.report(below);
                break;
            }
            let Some((transform, parent, _)) = self.nodes.get(entity) else {
                break;
            };
            locals.extend(transform.map(Transform::to_matrix));
            current = parent.map(|parent| parent.0);
        }
        // From the top down, so that the result is the same as that of a walk down.
        locals
            .into_iter()
            .rev()
            .reduce(|above, local| above * local)
    }

    /// Writes the world transform of `top` and of every entity under it. `above` is the
    /// world matrix of what is over `top`, `None` when nothing there moves it.
    fn descend(&mut self, top: Entity, above: Option<Mat4>) {
        self.open.push((top, above, None));
        while let Some((entity, above, listed_by)) = self.open.pop() {
            let Some((transform, parent, children)) = self.nodes.get(entity) else {
                continue;
            };
            if listed_by.is_some() && !self.first_time_under(entity, parent, listed_by) {
                continue;
            }
            let matrix = match (above, transform) {
                (Some(above), Some(transform)) => Some(above * transform.to_matrix()),
                (None, Some(transform)) => Some(transform.to_matrix()),
                (above, None) => above,
            };
            if transform.is_some() {
                self.write(entity, matrix);
            }
            let listed = children.into_iter().flat_map(Children::iter);
            self.open
                .extend(listed.map(|&child| (child, matrix, Some(entity))));
        }
    }

    /// Says whether an entity that a list of children named is to be computed now. It is
    /// not when its `Parent` names another entity than the owner of the list, because it
    /// is `Parent` that counts, and when it was computed in this run already.
    fn first_time_under(
        &mut self,
        entity: Entity,
        parent: Option<&Parent>,
        listed_by: Option<Entity>,
    ) -> bool {
        parent.map(|parent| parent.0) == listed_by && self.done.insert(entity)
    }

    fn write(&mut self, entity: Entity, matrix: Option<Mat4>) {
        if let (Some(mut global), Some(matrix)) = (self.globals.get_mut(entity), matrix) {
            *global = GlobalTransform::from_matrix(matrix);
        }
    }

    /// Writes to the log, once in a run, that the parents of an entity form a cycle.
    fn report(&mut self, entity: Entity) {
        if !self.reported {
            self.reported = true;
            log::error!(
                "the parents of the entity {entity:?} form a cycle; its world transform is \
                 computed once. Other such entities of this frame are not reported"
            );
        }
    }
}

/// A set of entities. An entity is a number already, so its hash is one multiplication.
type EntitySet = HashSet<Entity, BuildHasherDefault<EntityHasher>>;

/// A map from entities, with the same hash.
pub(crate) type EntityMap<V> = HashMap<Entity, V, BuildHasherDefault<EntityHasher>>;

#[derive(Default)]
pub(crate) struct EntityHasher(u64);

impl Hasher for EntityHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use glam::{Quat, Vec3};
    use vibe_ecs::engine::children_by_hand;

    #[test]
    fn test_propagate_transforms_root_entity() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();

        // Create a root entity with just a Transform
        let position = Vec3::new(1.0, 2.0, 3.0);
        let entity = world.spawn((
            Transform::from_position(position),
            GlobalTransform::default(),
        ));

        // Run the system
        app.update();
        let world = app.world();

        // Check that GlobalTransform was updated
        let global_transform = world.get::<GlobalTransform>(entity).unwrap();
        assert_eq!(global_transform.position(), position);
    }

    #[test]
    fn test_propagate_transforms_with_parent() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();

        // Create a parent at (10, 0, 0)
        let parent = world.spawn((
            Transform::from_position(Vec3::new(10.0, 0.0, 0.0)),
            GlobalTransform::default(),
        ));

        // Create a child at (5, 0, 0) relative to parent
        let child = world.spawn((
            Transform::from_position(Vec3::new(5.0, 0.0, 0.0)),
            GlobalTransform::default(),
            Parent::new(parent),
        ));

        // Run the system
        app.update();
        let world = app.world();

        // Check parent's GlobalTransform
        let parent_global = world.get::<GlobalTransform>(parent).unwrap();
        assert_eq!(parent_global.position(), Vec3::new(10.0, 0.0, 0.0));

        // Check child's GlobalTransform (should be parent + child = 15, 0, 0)
        let child_global = world.get::<GlobalTransform>(child).unwrap();
        assert_eq!(child_global.position(), Vec3::new(15.0, 0.0, 0.0));
    }

    #[test]
    fn test_propagate_transforms_nested_hierarchy() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();

        // Create root at (10, 0, 0)
        let root = world.spawn((
            Transform::from_position(Vec3::new(10.0, 0.0, 0.0)),
            GlobalTransform::default(),
        ));

        // Create child at (5, 0, 0) relative to root
        let child = world.spawn((
            Transform::from_position(Vec3::new(5.0, 0.0, 0.0)),
            GlobalTransform::default(),
            Parent::new(root),
        ));

        // Create grandchild at (3, 0, 0) relative to child
        let grandchild = world.spawn((
            Transform::from_position(Vec3::new(3.0, 0.0, 0.0)),
            GlobalTransform::default(),
            Parent::new(child),
        ));

        // Run the system
        app.update();
        let world = app.world();

        // Check positions
        let root_global = world.get::<GlobalTransform>(root).unwrap();
        assert_eq!(root_global.position(), Vec3::new(10.0, 0.0, 0.0));

        let child_global = world.get::<GlobalTransform>(child).unwrap();
        assert_eq!(child_global.position(), Vec3::new(15.0, 0.0, 0.0));

        let grandchild_global = world.get::<GlobalTransform>(grandchild).unwrap();
        assert_eq!(grandchild_global.position(), Vec3::new(18.0, 0.0, 0.0));
    }

    #[test]
    fn test_propagate_transforms_with_rotation() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();

        // Create parent with 90-degree rotation around Y axis
        let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let parent = world.spawn((
            Transform::from_rotation(rotation),
            GlobalTransform::default(),
        ));

        // Create child at (1, 0, 0) relative to parent
        // After rotation, this should be at approximately (0, 0, -1) in world space
        let child = world.spawn((
            Transform::from_position(Vec3::new(1.0, 0.0, 0.0)),
            GlobalTransform::default(),
            Parent::new(parent),
        ));

        // Run the system
        app.update();
        let world = app.world();

        // Check child's position (should be rotated)
        let child_global = world.get::<GlobalTransform>(child).unwrap();
        let pos = child_global.position();

        // Due to floating point precision, we check with epsilon
        assert!((pos.x - 0.0).abs() < 0.001);
        assert!((pos.y - 0.0).abs() < 0.001);
        assert!((pos.z - (-1.0)).abs() < 0.001);
    }

    #[test]
    fn req_core_005_a_children_list_that_names_its_own_entity_is_walked_once() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();
        let root = world.spawn((
            Transform::from_xyz(0.0, 0.0, 5.0),
            GlobalTransform::default(),
        ));
        let child = world.spawn((
            Transform::from_xyz(1.0, 0.0, 0.0),
            GlobalTransform::default(),
            Parent(root),
        ));
        // Only the engine writes this list. A cycle in it is made by hand here.
        world.insert(child, children_by_hand(vec![child, root]));
        world.insert(root, children_by_hand(vec![child, child]));

        app.update();

        let place = app.world().get::<GlobalTransform>(child).unwrap();
        assert_eq!(place.position(), Vec3::new(1.0, 0.0, 5.0));
    }

    #[test]
    fn req_core_005_a_child_in_the_list_that_does_not_exist_is_skipped() {
        let mut app = App::new();
        app.add_system(propagate_transforms);
        let world = app.world_mut();
        let gone = world.spawn_empty();
        world.despawn(gone);
        let root = world.spawn((
            Transform::from_xyz(0.0, 2.0, 0.0),
            GlobalTransform::default(),
        ));
        let child = world.spawn((
            Transform::default(),
            GlobalTransform::default(),
            Parent(root),
        ));
        world.insert(root, children_by_hand(vec![gone, child]));

        app.update();

        let place = app.world().get::<GlobalTransform>(child).unwrap();
        assert_eq!(place.position(), Vec3::new(0.0, 2.0, 0.0));
    }
}
