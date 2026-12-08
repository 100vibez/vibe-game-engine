//! Transform propagation system for hierarchical transforms.

use crate::components::{Children, GlobalTransform, Parent, Transform};
use crate::ecs::{Entity, Query, With, Without};
use std::collections::HashSet;

/// System that propagates transforms through the hierarchy.
///
/// This system updates `GlobalTransform` components based on the hierarchy:
/// - For entities without a `Parent`, `GlobalTransform = Transform`
/// - For entities with a `Parent`, `GlobalTransform = parent's GlobalTransform * local Transform`
///
/// This ensures that child entities move with their parents and maintain their
/// relative positions, rotations, and scales.
#[allow(clippy::needless_pass_by_value)]
pub fn propagate_transforms(
    // Root entities (no parent)
    root_query: Query<(Entity, &Transform, Option<&Children>), Without<Parent>>,
    // Child entities - we'll access these through the recursive helper
    child_query: Query<(&Transform, Option<&Children>), With<Parent>>,
    // All GlobalTransforms for writing
    mut global_transforms: Query<&mut GlobalTransform>,
) {
    let mut walk = Walk {
        child_query: &child_query,
        global_transforms: &mut global_transforms,
        visited: HashSet::new(),
        reported: false,
    };
    // Process all root entities (entities without a parent)
    for (entity, transform, children) in root_query.iter() {
        // For root entities, GlobalTransform = Transform
        let matrix = transform.to_matrix();
        if let Some(mut global_transform) = walk.global_transforms.get_mut(entity) {
            *global_transform = GlobalTransform::from_matrix(matrix);
        }
        if let Some(children) = children {
            walk.descend(matrix, children);
        }
    }
}

/// One walk down the hierarchy, from the roots.
struct Walk<'a, 'wc, 'sc, 'wg, 'sg> {
    child_query: &'a Query<'wc, 'sc, (&'static Transform, Option<&'static Children>), With<Parent>>,
    global_transforms: &'a mut Query<'wg, 'sg, &'static mut GlobalTransform>,
    /// The children that were reached. A child is computed once, so the walk ends for any
    /// contents of `Children` (REQ-CORE-005).
    visited: HashSet<Entity>,
    /// Whether a child that was reached twice was written to the log in this walk.
    reported: bool,
}

impl Walk<'_, '_, '_, '_, '_> {
    /// Writes the world transform of every entity under a parent whose world matrix is
    /// `parent_global`. A child that does not exist any more is skipped.
    fn descend(&mut self, parent_global: glam::Mat4, children: &Children) {
        for &child in children.iter() {
            if !self.visited.insert(child) {
                self.report(child);
                continue;
            }
            let Some((transform, grandchildren)) = self.child_query.get(child) else {
                continue;
            };
            let matrix = parent_global * transform.to_matrix();
            if let Some(mut global_transform) = self.global_transforms.get_mut(child) {
                *global_transform = GlobalTransform::from_matrix(matrix);
            }
            if let Some(grandchildren) = grandchildren {
                self.descend(matrix, grandchildren);
            }
        }
    }

    /// Writes to the log, once in a frame, that an entity is listed twice.
    fn report(&mut self, child: Entity) {
        if !self.reported {
            self.reported = true;
            log::error!(
                "the entity {child:?} is under two parents or under itself; its world \
                 transform is computed once. Other such entities of this frame are not reported"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use glam::{Quat, Vec3};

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
        world.insert(child, Children(vec![child, root]));
        world.get_mut::<Children>(root).unwrap().0.push(child);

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
        world.get_mut::<Children>(root).unwrap().0.insert(0, gone);

        app.update();

        let place = app.world().get::<GlobalTransform>(child).unwrap();
        assert_eq!(place.position(), Vec3::new(0.0, 2.0, 0.0));
    }
}
