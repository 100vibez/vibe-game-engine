//! The component types that a scene of a game can have.

use vibe_audio::{AudioListener, AudioSource};
use vibe_physics::{CharacterController, Collider, RigidBodyType};
use vibe_scene::ComponentRegistry;

/// The registry that a [`Game`](crate::Game) spawns its scenes with: the built-in components
/// of the scene crate, the physics components, the sound components and the menus.
///
/// | Name in a scene | Type |
/// |---|---|
/// | `RigidBody` | [`RigidBodyType`] |
/// | `Collider` | [`Collider`]; a field that is left out takes its default |
/// | `CharacterController` | [`CharacterController`]; a field that is left out takes its default |
/// | `Menu` | [`Menu`](crate::ui::Menu); a field that is left out takes its default |
/// | `AudioSource` | [`AudioSource`]; a field that is left out takes its default |
/// | `AudioListener` | [`AudioListener`], written `{}` |
///
/// A `Collider` adds the box of its shape to the box of its entity, when the boxes of a
/// world are computed ([`EntityBoxes`](vibe_scene::EntityBoxes)).
///
/// A program that spawns scenes without `Game` inserts this registry into its world as a
/// resource, or the spawner knows only the built-in components.
#[must_use]
pub fn component_registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<RigidBodyType>("RigidBody");
    registry.register_with_defaults::<Collider>("Collider");
    registry.register_with_defaults::<CharacterController>("CharacterController");
    registry.register::<crate::ui::Menu>("Menu");
    registry.extent::<Collider>(crate::world_boxes::extent_of_collider);
    registry.register_with_defaults::<AudioSource>("AudioSource");
    registry.register_with_defaults::<AudioListener>("AudioListener");
    registry
}
