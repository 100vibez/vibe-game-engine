//! What a type of a game can be to a world: a component or a resource.
//!
//! The two traits are the engine's. The library asks, in the type, whether a component
//! can be changed in place; every component and every resource of the engine can, and
//! these traits say so once, so that no signature of the engine has to.

use bevy_ecs::component::Mutable;

/// Data that an entity can have. A type becomes one with [`component!`](crate::component).
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Health(u32);
/// component!(Health);
///
/// fn heal<T: Component>(world: &mut World, entity: Entity) -> bool {
///     world.get_mut::<T>(entity).is_some()
/// }
///
/// let mut world = World::new();
/// let hero = world.spawn(Health(10));
/// assert!(heal::<Health>(&mut world, hero));
/// ```
pub trait Component: bevy_ecs::component::Component<Mutability = Mutable> {}

/// Data that a world has one of. A type becomes one with [`resource!`](crate::resource).
///
/// ```
/// use vibe_core::ecs::*;
///
/// #[derive(Default)]
/// struct Score(u32);
/// resource!(Score);
///
/// fn reset<T: Resource + Default>(world: &mut World) {
///     *world.resource_mut::<T>() = T::default();
/// }
///
/// let mut world = World::new();
/// world.insert_resource(Score(7));
/// reset::<Score>(&mut world);
/// assert_eq!(world.resource::<Score>().0, 0);
/// ```
pub trait Resource: bevy_ecs::resource::Resource<Mutability = Mutable> {}
