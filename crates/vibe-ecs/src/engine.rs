//! What the core of the engine needs to run a world.
//!
//! `vibe_core::ecs` does not show this module, so a game and the other crates of the engine
//! do not get it: they add systems and events to an `App`, which works through it.

use crate::{Children, Entity, Event, World};
use bevy_ecs::message::Messages;
use bevy_ecs::world::World as LibraryWorld;

pub use crate::schedule::Systems;

/// Closes the construction window of one phase or fixed step.
pub fn end_construction(world: &mut World) {
    world.end_construction();
}

/// Locks activation until the end of Draw.
pub fn running_frame(world: &mut World, running: bool) {
    world.running_frame(running);
}

/// The parts of a [`World`] that only the core of the engine uses.
pub trait EngineWorld {
    /// Runs a system on this world now. The system keeps what it knows between two calls,
    /// so it sees what changed since the call before.
    fn run_kept<M, S>(&mut self, system: S)
    where
        S: bevy_ecs::system::IntoSystem<(), (), M> + 'static;

    /// Ends a round of the records of removed components: the records of the round before
    /// the last one are dropped (REQ-CORE-009). What counts as changed for code that reads
    /// the world outside a system stays as it was.
    fn end_round_of_removals(&mut self);

    /// The records of removed components that the world keeps, of all component types.
    fn records_of_removals(&self) -> usize;

    /// Whether the world has a list for the events of type `E`.
    fn has_event_list<E: Event>(&self) -> bool;

    /// Gives the world a list for the events of type `E`, if it has none.
    fn add_event_list<E: Event>(&mut self);

    /// Ends a round of the events of type `E`: the events of the round before the last
    /// one are dropped (REQ-CORE-012).
    ///
    /// # Panics
    ///
    /// When the world has no list for `E`.
    fn end_round_of_events<E: Event>(&mut self);
}

impl EngineWorld for World {
    fn run_kept<M, S>(&mut self, system: S)
    where
        S: bevy_ecs::system::IntoSystem<(), (), M> + 'static,
    {
        if let Err(error) = self.library_mut().run_system_cached(system) {
            log::error!("a system could not run on the world: {error}");
        }
    }

    fn end_round_of_removals(&mut self) {
        // The library drops the records only together with a new start for the changes
        // that the world itself sees, so the old start is put back.
        let world = self.library_mut();
        let start = world.last_change_tick();
        world.last_change_tick_scope(start, LibraryWorld::clear_trackers);
    }

    fn records_of_removals(&self) -> usize {
        let lists = self.library().removed_components().iter();
        lists.map(|(_, records)| records.len()).sum()
    }

    fn has_event_list<E: Event>(&self) -> bool {
        self.library().contains_resource::<Messages<E>>()
    }

    fn add_event_list<E: Event>(&mut self) {
        self.library_mut().init_resource::<Messages<E>>();
    }

    fn end_round_of_events<E: Event>(&mut self) {
        self.library_mut().resource_mut::<Messages<E>>().update();
    }
}

/// A list of children with exactly these entities, in this order.
///
/// Only the engine writes this list (REQ-CORE-004). This is for a test that needs a list
/// that the engine would not write, such as one with a cycle or with an entity that is gone.
#[must_use]
pub fn children_by_hand(children: Vec<Entity>) -> Children {
    Children::from_list(children)
}
