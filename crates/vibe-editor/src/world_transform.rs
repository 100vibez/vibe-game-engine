//! The world transform of the entities of a scene document (REQ-EDITOR-069).
//!
//! The transform of an entity is relative to its parent. A game places the entity at its
//! world transform: the transforms of its ancestors, from the top down, multiplied by its own
//! (`compute_global_transforms` in `vibe-core`). The viewport computes the same from the
//! document that the editor edits, so that the hit test, the gizmo and Focus need no GPU
//! device and no ECS world.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Quat};
use uuid::Uuid;
use vibe_scene::{EntityData, SceneDocument};

/// The world matrix of every entity of `document`, by id.
///
/// An entity whose parent is not in the document is placed as if it had no parent. A chain
/// of parents that comes back to an entity it passed is cut there, as in a game.
pub(crate) fn world_matrices(document: &SceneDocument) -> HashMap<Uuid, Mat4> {
    let by_id: HashMap<Uuid, &EntityData> = document
        .entities
        .iter()
        .map(|entity| (entity.id, entity))
        .collect();
    let mut world = HashMap::with_capacity(by_id.len());
    for entity in &document.entities {
        place(entity.id, &by_id, &mut world);
    }
    world
}

/// The world matrix of the entity `id` of `document`; `None` when it is not in it.
pub(crate) fn world_matrix(document: &SceneDocument, id: Uuid) -> Option<Mat4> {
    let entity = document.get_entity(id)?;
    let local = entity.transform.to_matrix();
    Some(match entity.parent {
        Some(_) => parent_matrix(document, id) * local,
        None => local,
    })
}

/// The world matrix of the parent of the entity `id`: the identity for an entity without a
/// parent, or whose parent is not in `document`.
pub(crate) fn parent_matrix(document: &SceneDocument, id: Uuid) -> Mat4 {
    let mut chain = Vec::new();
    let mut passed = HashSet::from([id]);
    let mut current = document.get_entity(id).and_then(|entity| entity.parent);
    while let Some(parent) = current.filter(|&parent| passed.insert(parent)) {
        let Some(entity) = document.get_entity(parent) else {
            break;
        };
        chain.push(entity.transform.to_matrix());
        current = entity.parent;
    }
    // From the top down, as a walk down the hierarchy multiplies them.
    chain
        .into_iter()
        .rev()
        .reduce(|above, local| above * local)
        .unwrap_or(Mat4::IDENTITY)
}

/// The rotation of a world matrix: the identity for the identity, so that an entity without
/// a parent keeps its values exactly.
pub(crate) fn rotation_of(matrix: Mat4) -> Quat {
    if matrix == Mat4::IDENTITY {
        return Quat::IDENTITY;
    }
    matrix.to_scale_rotation_translation().1.normalize()
}

/// Computes the world matrix of `id` and of the ancestors that `world` does not have yet.
fn place(id: Uuid, by_id: &HashMap<Uuid, &EntityData>, world: &mut HashMap<Uuid, Mat4>) {
    let mut chain = Vec::new();
    let mut passed = HashSet::new();
    let mut above = None;
    let mut current = Some(id);
    while let Some(at) = current {
        if let Some(&known) = world.get(&at) {
            above = Some(known);
            break;
        }
        let Some(entity) = by_id.get(&at).filter(|_| passed.insert(at)) else {
            break;
        };
        chain.push(*entity);
        current = entity.parent;
    }
    for entity in chain.into_iter().rev() {
        let local = entity.transform.to_matrix();
        let matrix = above.map_or(local, |above| above * local);
        world.insert(entity.id, matrix);
        above = Some(matrix);
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};
    use vibe_core::Transform;

    use super::*;

    /// Parent at (5, 0, 0), turned a quarter about Y and scaled 2, with Child at (1, 0, 0)
    /// and Grandchild at (0, 1, 0) under it.
    fn family() -> (SceneDocument, [Uuid; 3]) {
        let mut document = SceneDocument::new("Family");
        let parent = document.add_entity(EntityData::new("Parent").with_transform(Transform {
            position: Vec3::new(5.0, 0.0, 0.0),
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            scale: Vec3::splat(2.0),
        }));
        let child = document.add_entity(
            EntityData::new("Child")
                .with_parent(parent)
                .with_transform(Transform::from_xyz(1.0, 0.0, 0.0)),
        );
        let grandchild = document.add_entity(
            EntityData::new("Grandchild")
                .with_parent(child)
                .with_transform(Transform::from_xyz(0.0, 1.0, 0.0)),
        );
        (document, [parent, child, grandchild])
    }

    fn assert_near(actual: Vec3, expected: Vec3) {
        assert!(
            actual.distance(expected) < 1e-5,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn req_editor_069_a_child_is_placed_by_the_transforms_of_its_ancestors() {
        let (document, [parent, child, grandchild]) = family();
        let world = world_matrices(&document);

        assert_eq!(world[&parent].w_axis.truncate(), Vec3::new(5.0, 0.0, 0.0));
        // A quarter turn about Y takes X to -Z, and the scale doubles the distance.
        assert_near(world[&child].w_axis.truncate(), Vec3::new(5.0, 0.0, -2.0));
        assert_near(
            world[&grandchild].w_axis.truncate(),
            Vec3::new(5.0, 2.0, -2.0),
        );
        for id in [parent, child, grandchild] {
            assert_eq!(world_matrix(&document, id), Some(world[&id]));
        }
        assert_eq!(parent_matrix(&document, child), world[&parent]);
        assert_eq!(parent_matrix(&document, parent), Mat4::IDENTITY);
    }

    #[test]
    fn req_editor_069_an_entity_whose_parent_is_not_in_the_scene_has_no_parent() {
        let (mut document, [parent, child, _]) = family();
        document.remove_entity(parent);

        let local = document
            .get_entity(child)
            .expect("child")
            .transform
            .to_matrix();
        assert_eq!(world_matrices(&document)[&child], local);
        assert_eq!(world_matrix(&document, child), Some(local));
        assert_eq!(parent_matrix(&document, child), Mat4::IDENTITY);
    }

    #[test]
    fn req_editor_069_a_chain_of_parents_in_a_circle_ends() {
        let (mut document, [parent, _, grandchild]) = family();
        document.get_entity_mut(parent).expect("parent").parent = Some(grandchild);

        let world = world_matrices(&document);
        assert_eq!(world.len(), 3);
        assert!(world_matrix(&document, parent).is_some());
    }

    #[test]
    fn req_editor_069_the_editor_places_entities_where_a_game_does() {
        use vibe_core::systems::compute_global_transforms;
        use vibe_core::{GlobalTransform, World};
        use vibe_scene::{EntityIdMap, SceneSpawner};

        let (document, ids) = family();
        let mut world = World::new();
        SceneSpawner::spawn(&mut world, &document).expect("the scene spawns");
        let spawned = world.resource::<EntityIdMap>().clone();
        for id in ids {
            let entity = spawned.get_entity(id).expect("spawned");
            world.insert(entity, GlobalTransform::default());
        }
        compute_global_transforms(&mut world);

        let editor = world_matrices(&document);
        for id in ids {
            let entity = spawned.get_entity(id).expect("spawned");
            let game = world
                .get::<GlobalTransform>(entity)
                .expect("placed")
                .matrix();
            assert!(editor[&id].abs_diff_eq(game, 1e-5), "{id}");
        }
    }

    #[test]
    fn the_rotation_of_the_identity_is_exact() {
        assert_eq!(rotation_of(Mat4::IDENTITY), Quat::IDENTITY);
        let turn = Quat::from_rotation_y(1.0);
        let matrix = Mat4::from_scale_rotation_translation(Vec3::splat(2.0), turn, Vec3::X);
        assert!(rotation_of(matrix).angle_between(turn) < 1e-5);
    }
}
