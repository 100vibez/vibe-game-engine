//! Transform propagation system for hierarchical transforms.

use crate::components::{Children, GlobalTransform, Parent, Transform};
use crate::ecs::{Entity, Query, With, Without};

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
    // Process all root entities (entities without a parent)
    for (entity, transform, children) in root_query.iter() {
        // For root entities, GlobalTransform = Transform
        if let Ok(mut global_transform) = global_transforms.get_mut(entity) {
            *global_transform = GlobalTransform::from_matrix(transform.to_matrix());
        }

        // If this root has children, propagate to them
        if let Some(children) = children {
            let parent_global = transform.to_matrix();
            propagate_recursive(
                parent_global,
                children,
                &child_query,
                &mut global_transforms,
            );
        }
    }
}

/// Helper function for recursive transform propagation.
///
/// This function recursively propagates transforms to all descendants of a parent entity.
///
/// # Arguments
///
/// * `parent_global` - The world-space transformation matrix of the parent
/// * `children` - The children component containing child entity references
/// * `child_query` - Query to access child transforms and their children
/// * `global_transforms` - Query to write global transforms
fn propagate_recursive(
    parent_global: glam::Mat4,
    children: &Children,
    child_query: &Query<(&Transform, Option<&Children>), With<Parent>>,
    global_transforms: &mut Query<&mut GlobalTransform>,
) {
    for &child_entity in children.iter() {
        // Get the child's local transform and children (if any)
        if let Ok((child_transform, child_children)) = child_query.get(child_entity) {
            // Compute child's GlobalTransform = parent_global * child_transform
            let child_global_matrix = parent_global * child_transform.to_matrix();

            // Update the child's GlobalTransform
            if let Ok(mut child_global_transform) = global_transforms.get_mut(child_entity) {
                *child_global_transform = GlobalTransform::from_matrix(child_global_matrix);
            }

            // If this child has its own children, recursively propagate to them
            if let Some(grandchildren) = child_children {
                propagate_recursive(
                    child_global_matrix,
                    grandchildren,
                    child_query,
                    global_transforms,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::{Schedule, World};
    use glam::{Quat, Vec3};

    #[test]
    fn test_propagate_transforms_root_entity() {
        let mut world = World::new();

        // Create a root entity with just a Transform
        let position = Vec3::new(1.0, 2.0, 3.0);
        let entity = world
            .spawn((
                Transform::from_position(position),
                GlobalTransform::default(),
            ))
            .id();

        // Create the schedule with our system
        let mut schedule = Schedule::default();
        schedule.add_systems(propagate_transforms);

        // Run the system
        schedule.run(&mut world);

        // Check that GlobalTransform was updated
        let global_transform = world.get::<GlobalTransform>(entity).unwrap();
        assert_eq!(global_transform.position(), position);
    }

    #[test]
    fn test_propagate_transforms_with_parent() {
        let mut world = World::new();

        // Create a parent at (10, 0, 0)
        let parent = world
            .spawn((
                Transform::from_position(Vec3::new(10.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Children::empty(),
            ))
            .id();

        // Create a child at (5, 0, 0) relative to parent
        let child = world
            .spawn((
                Transform::from_position(Vec3::new(5.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Parent::new(parent),
            ))
            .id();

        // Add child to parent's children list
        world
            .entity_mut(parent)
            .get_mut::<Children>()
            .unwrap()
            .push(child);

        // Create the schedule with our system
        let mut schedule = Schedule::default();
        schedule.add_systems(propagate_transforms);

        // Run the system
        schedule.run(&mut world);

        // Check parent's GlobalTransform
        let parent_global = world.get::<GlobalTransform>(parent).unwrap();
        assert_eq!(parent_global.position(), Vec3::new(10.0, 0.0, 0.0));

        // Check child's GlobalTransform (should be parent + child = 15, 0, 0)
        let child_global = world.get::<GlobalTransform>(child).unwrap();
        assert_eq!(child_global.position(), Vec3::new(15.0, 0.0, 0.0));
    }

    #[test]
    fn test_propagate_transforms_nested_hierarchy() {
        let mut world = World::new();

        // Create root at (10, 0, 0)
        let root = world
            .spawn((
                Transform::from_position(Vec3::new(10.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Children::empty(),
            ))
            .id();

        // Create child at (5, 0, 0) relative to root
        let child = world
            .spawn((
                Transform::from_position(Vec3::new(5.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Parent::new(root),
                Children::empty(),
            ))
            .id();

        // Create grandchild at (3, 0, 0) relative to child
        let grandchild = world
            .spawn((
                Transform::from_position(Vec3::new(3.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Parent::new(child),
            ))
            .id();

        // Set up hierarchy
        world
            .entity_mut(root)
            .get_mut::<Children>()
            .unwrap()
            .push(child);
        world
            .entity_mut(child)
            .get_mut::<Children>()
            .unwrap()
            .push(grandchild);

        // Create the schedule with our system
        let mut schedule = Schedule::default();
        schedule.add_systems(propagate_transforms);

        // Run the system
        schedule.run(&mut world);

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
        let mut world = World::new();

        // Create parent with 90-degree rotation around Y axis
        let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let parent = world
            .spawn((
                Transform::from_rotation(rotation),
                GlobalTransform::default(),
                Children::empty(),
            ))
            .id();

        // Create child at (1, 0, 0) relative to parent
        // After rotation, this should be at approximately (0, 0, -1) in world space
        let child = world
            .spawn((
                Transform::from_position(Vec3::new(1.0, 0.0, 0.0)),
                GlobalTransform::default(),
                Parent::new(parent),
            ))
            .id();

        world
            .entity_mut(parent)
            .get_mut::<Children>()
            .unwrap()
            .push(child);

        // Create the schedule with our system
        let mut schedule = Schedule::default();
        schedule.add_systems(propagate_transforms);

        // Run the system
        schedule.run(&mut world);

        // Check child's position (should be rotated)
        let child_global = world.get::<GlobalTransform>(child).unwrap();
        let pos = child_global.position();

        // Due to floating point precision, we check with epsilon
        assert!((pos.x - 0.0).abs() < 0.001);
        assert!((pos.y - 0.0).abs() < 0.001);
        assert!((pos.z - (-1.0)).abs() < 0.001);
    }
}
