//! What can be added to an app as a system.

use super::order::OrderedSystems;
use super::World;
use bevy_ecs::schedule::{IntoSystemConfigs, SystemConfigs};
use bevy_ecs::system::IntoSystem as LibraryIntoSystem;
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
        // The system keeps the name of the function, and not that of this closure.
        LibraryIntoSystem::into_system(move |world: &mut LibraryWorld| {
            self(World::wrap_mut(world));
        })
        .with_name(std::any::type_name::<F>())
        .into_configs()
    }
}

/// Makes a function of the whole world into a system that can state an order.
///
/// `add_system` takes a function of the world as it is. This is for the case where the
/// function has to run before or after another system:
///
/// ```
/// use vibe_core::ecs::*;
/// use vibe_core::App;
///
/// fn save(world: &mut World) {
///     # let _ = world;
/// }
/// fn count_score() {}
///
/// let mut app = App::new();
/// app.add_system(world_system(save).after(count_score));
/// app.add_system(count_score);
/// app.update();
/// ```
///
/// Another system states an order to a function of the world through a group
/// ([`system_group!`](crate::system_group)) that the function is put in.
pub fn world_system<F>(system: F) -> OrderedSystems
where
    F: FnMut(&mut World) + Send + Sync + 'static,
{
    OrderedSystems(IntoSystem::<OfWorld>::into_library_systems(system))
}
