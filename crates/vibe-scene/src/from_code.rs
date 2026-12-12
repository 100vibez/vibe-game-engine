//! A scene that a program spawns as an instance, any number of times (REQ-SCENE-024).

use uuid::Uuid;
use vibe_core::ecs::World;
use vibe_core::Transform;

use crate::entity_ref::{rename_ids, NewIds};
use crate::validate::validate;
use crate::{derived_id, EntityData, SceneDocument, SceneError, SceneHandle, SceneSpawner};

impl SceneSpawner {
    /// Spawns a scene as an instance with the given id, as [`SceneSpawner::spawn`] spawns
    /// a scene.
    ///
    /// The id of each entity is [`derived_id`] of the instance id and the id of the entity
    /// in the scene, so one scene is spawned into one world many times, each time with
    /// another instance id. The same instance id gives the same ids each time.
    ///
    /// An entity of the scene that has no parent is placed by `transform`: its own
    /// transform is taken as relative to it. No entity is made for the instance itself,
    /// and no entity has the instance id.
    ///
    /// The returned handle is that of [`SceneSpawner::spawn`]: the entities carry it, and
    /// [`SceneSpawner::despawn`] removes this instance alone.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn`]. [`SceneError::IdInWorld`] when an entity of the
    /// world has one of the derived ids already, as when the same scene is spawned two
    /// times with one instance id. Nothing is spawned then.
    pub fn spawn_instance(
        world: &mut World,
        scene: &SceneDocument,
        instance: Uuid,
        transform: Transform,
    ) -> Result<SceneHandle, SceneError> {
        validate(scene)?;
        Self::spawn(world, &as_instance(scene, instance, &transform))
    }

    /// Spawns a scene as an instance, as [`SceneSpawner::spawn_instance`] does, with a new
    /// random instance id each time.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn`].
    pub fn spawn_new_instance(
        world: &mut World,
        scene: &SceneDocument,
        transform: Transform,
    ) -> Result<SceneHandle, SceneError> {
        Self::spawn_instance(world, scene, Uuid::new_v4(), transform)
    }
}

/// The scene with the ids of an instance, and with its entities that have no parent placed
/// by the transform. An instance inside the scene gets a derived id here; the spawner then
/// derives the ids of its entities from that id, which is the rule for a scene inside a
/// scene inside a scene.
pub(crate) fn as_instance(
    scene: &SceneDocument,
    instance: Uuid,
    transform: &Transform,
) -> SceneDocument {
    let mut scene = scene.clone();
    let new_id = |entity: &EntityData| (entity.id, derived_id(instance, &[entity.id]));
    let new_ids: NewIds = scene.entities.iter().map(new_id).collect();
    for entity in &mut scene.entities {
        let own = entity.instance.as_mut();
        let own = own.map_or(&mut [][..], |own| &mut own.overrides[..]);
        rename_ids(&mut entity.components, own, &new_ids);
        entity.id = derived_id(instance, &[entity.id]);
        match entity.parent {
            Some(parent) => entity.parent = Some(derived_id(instance, &[parent])),
            None => entity.transform = placed(transform, &entity.transform),
        }
    }
    scene
}

/// The transform `local`, which is relative to `outer`, in the space that `outer` is in.
/// This is what an entity with `local` under a parent with `outer` would get, when the
/// scale of `outer` is the same on all axes or `local` is not rotated.
pub(crate) fn placed(outer: &Transform, local: &Transform) -> Transform {
    Transform {
        position: outer.position + outer.rotation * (outer.scale * local.position),
        rotation: outer.rotation * local.rotation,
        scale: outer.scale * local.scale,
    }
}
