//! What the registry gives an edit of a running scene (ADR-0120): the data of a component of
//! the world, and its removal by name.

use vibe_core::ecs::{Component, Entity, World};

use super::ComponentRegistry;

impl ComponentRegistry {
    /// The data of the component `name` of `entity`, as its type writes it. `None` when the
    /// entity does not have it, or when the type was registered with a spawner of its own
    /// ([`ComponentRegistry::register_spawner`]).
    #[must_use]
    pub fn component_value(
        &self,
        name: &str,
        world: &World,
        entity: Entity,
    ) -> Option<serde_json::Value> {
        let serializer = self.components.get(name)?.serializer.as_ref()?;
        serializer(world, entity)
    }

    /// Whether the component `name` can be read back from the world and removed by name: its
    /// type was registered with [`ComponentRegistry::register`] or
    /// [`ComponentRegistry::register_with_defaults`].
    #[must_use]
    pub fn is_writable(&self, name: &str) -> bool {
        self.components
            .get(name)
            .is_some_and(|info| info.serializer.is_some() && info.remover.is_some())
    }

    /// Takes the component `name` from `entity`. Says whether the registry knows how: see
    /// [`ComponentRegistry::is_writable`].
    pub fn remove_component(&self, name: &str, world: &mut World, entity: Entity) -> bool {
        let remover = self.components.get(name).and_then(|info| info.remover);
        if let Some(remove) = remover {
            remove(world, entity);
        }
        remover.is_some()
    }
}

/// Takes the component of type `T` from `entity`.
pub(super) fn remove<T: Component>(world: &mut World, entity: Entity) {
    world.remove::<T>(entity);
}
