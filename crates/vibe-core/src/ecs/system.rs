//! What can be added to an app as a system.

use super::World;
use bevy_ecs::schedule::{IntoSystemConfigs, SystemConfigs};
use bevy_ecs::world::World as LibraryWorld;

/// A function that can be a system: one with system parameters, such as
/// `fn(Query<&Health>, Res<Time>)`, or one of the whole world, `fn(&mut World)`.
///
/// A game does not implement this. It writes the function and adds it to the app.
pub trait IntoSystem<Marker> {
    /// For the engine only.
    #[doc(hidden)]
    fn into_library_systems(self) -> SystemConfigs;
}

/// Marks a function with system parameters.
#[doc(hidden)]
pub struct WithParameters<Marker>(std::marker::PhantomData<Marker>);

/// Marks a function of the whole world.
#[doc(hidden)]
pub struct OfWorld;

impl<Marker, S: IntoSystemConfigs<Marker>> IntoSystem<WithParameters<Marker>> for S {
    fn into_library_systems(self) -> SystemConfigs {
        self.into_configs()
    }
}

impl<F: FnMut(&mut World) + Send + Sync + 'static> IntoSystem<OfWorld> for F {
    fn into_library_systems(mut self) -> SystemConfigs {
        (move |world: &mut LibraryWorld| self(World::wrap_mut(world))).into_configs()
    }
}
