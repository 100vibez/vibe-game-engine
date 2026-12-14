//! The registered component types whose entities are always loaded in a world
//! (REQ-SCENE-035).

use std::any::TypeId;

use super::ComponentRegistry;

impl ComponentRegistry {
    /// Says that an entity with a component of the type `T` is always loaded when its
    /// scene is built as a world ([`WorldParts`](crate::WorldParts)), with every entity
    /// under it. It is for a type that reaches everywhere, wherever its entity is: the
    /// built-in registration says it for `DirectionalLight` and for `Skybox`.
    ///
    /// `T` has to be registered first, with [`ComponentRegistry::register`] or
    /// [`ComponentRegistry::register_with_defaults`]. For a type that is not, nothing is
    /// kept and a warning is written to the log.
    ///
    /// ```
    /// use serde::{Deserialize, Serialize};
    /// use vibe_scene::ComponentRegistry;
    ///
    /// #[derive(Serialize, Deserialize)]
    /// struct Weather {
    ///     rain: f32,
    /// }
    /// vibe_core::component!(Weather);
    ///
    /// let mut registry = ComponentRegistry::new();
    /// registry.register::<Weather>("Weather");
    /// registry.always_loaded::<Weather>();
    /// ```
    pub fn always_loaded<T: 'static>(&mut self) {
        let name = self.type_names.get(&TypeId::of::<T>());
        let Some(info) = name.and_then(|name| self.components.get_mut(name)) else {
            let name = std::any::type_name::<T>();
            log::warn!("The type {name} is not registered, so it makes no entity always loaded");
            return;
        };
        info.always_loaded = true;
    }

    /// Whether an entity with a component of this name is always loaded in a world, see
    /// [`Self::always_loaded`].
    #[must_use]
    pub fn is_always_loaded(&self, name: &str) -> bool {
        let says_so = |info: &super::ComponentInfo| info.always_loaded;
        self.components.get(name).is_some_and(says_so)
    }
}
