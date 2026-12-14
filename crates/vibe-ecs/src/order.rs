//! How a system states its order to others (REQ-CORE-015).

use super::system::SystemConfigs;
use super::system::{IntoSystem, ThisCrate};
use bevy_ecs::schedule::{IntoScheduleConfigs, IntoSystemSet, SystemSet};
use bevy_ecs::system::ScheduleSystem;

/// One or more systems with the order that was stated for them. It is what the methods of
/// [`SystemOrder`] and [`world_system`](super::world_system) give, and an app takes it
/// where it takes a system.
pub struct OrderedSystems(pub(super) SystemConfigs);

// For the library: this lets ordered systems stand in a tuple next to functions.
impl IntoScheduleConfigs<ScheduleSystem, ()> for OrderedSystems {
    fn into_configs(self) -> SystemConfigs {
        self.0
    }
}

/// What a system can state its order to: a system function, or a group declared with
/// [`system_group!`](crate::system_group).
///
/// A game does not implement this.
pub trait OrderTarget<Marker>: IntoSystemSet<Marker> {}

impl<Marker, T: IntoSystemSet<Marker>> OrderTarget<Marker> for T {}

/// A group of systems, declared with [`system_group!`](crate::system_group).
///
/// A game does not implement this.
pub trait SystemGroup: SystemSet {}

impl<T: SystemSet> SystemGroup for T {}

/// The order that a system, or several systems written together as a tuple, can state.
///
/// ```
/// use vibe_core::ecs::*;
/// use vibe_core::App;
///
/// #[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// struct Scoring;
/// system_group!(Scoring);
///
/// fn hit() {}
/// fn count() {}
/// fn show() {}
///
/// let mut app = App::new();
/// app.add_system((hit, count).chain().in_group(Scoring));
/// app.add_system(show.after(Scoring));
/// app.update();
/// ```
///
/// A game does not implement this: every system has it.
pub trait SystemOrder<Marker>: IntoSystem<Marker> + Sized {
    /// States that this runs before `other`.
    fn before<Target>(self, other: impl OrderTarget<Target>) -> OrderedSystems {
        OrderedSystems(IntoScheduleConfigs::before(
            self.into_library_systems(ThisCrate(())),
            other,
        ))
    }

    /// States that this runs after `other`.
    fn after<Target>(self, other: impl OrderTarget<Target>) -> OrderedSystems {
        OrderedSystems(IntoScheduleConfigs::after(
            self.into_library_systems(ThisCrate(())),
            other,
        ))
    }

    /// States that the systems written together run one after the other, in the order
    /// they are written.
    fn chain(self) -> OrderedSystems {
        OrderedSystems(IntoScheduleConfigs::chain(
            self.into_library_systems(ThisCrate(())),
        ))
    }

    /// Puts this in a group, so that other systems can state an order to the group.
    fn in_group(self, group: impl SystemGroup) -> OrderedSystems {
        OrderedSystems(IntoScheduleConfigs::in_set(
            self.into_library_systems(ThisCrate(())),
            group,
        ))
    }
}

impl<Marker, S: IntoSystem<Marker>> SystemOrder<Marker> for S {}
