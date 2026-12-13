//! The event lists of an app (REQ-CORE-012).

use crate::ecs::{Event, Events, World};
use crate::App;

/// The event types of an app, and when their lists are next emptied.
///
/// A list keeps the events of two rounds, and every reader remembers how far it has read,
/// so a reader that runs at least once in a round gets each event once. A round ends at the
/// start of a frame, and only when the fixed step has run since the last round: a system
/// of the fixed step does not run in every frame, and it must not lose events for that.
#[derive(Default)]
pub(crate) struct EventLists {
    /// One function for each event type, which ends a round of its list.
    end_round: Vec<fn(&mut World)>,
    fixed_step_ran: bool,
}
crate::resource!(EventLists);

impl EventLists {
    /// Adds an event type to the world. Does nothing when the type is there already.
    pub(crate) fn add<E: Event>(world: &mut World) {
        if world.contains_resource::<Events<E>>() {
            return;
        }
        world.init_resource::<Events<E>>();
        world
            .resource_mut::<EventLists>()
            .end_round
            .push(|world| world.resource_mut::<Events<E>>().update());
    }

    pub(crate) fn note_fixed_step(world: &mut World) {
        world.resource_mut::<EventLists>().fixed_step_ran = true;
    }
}

/// The system of the phase `Input` that drops the events that every reader has had, and
/// with them the records of removed components (REQ-CORE-009), which are read in the same
/// way and kept for the same two rounds.
pub(crate) fn drop_read_events(world: &mut World) {
    let mut lists = world.resource_mut::<EventLists>();
    if !lists.fixed_step_ran {
        return;
    }
    lists.fixed_step_ran = false;
    let end_round = lists.end_round.clone();
    for end in end_round {
        end(world);
    }
    world.end_round_of_removals();
}

#[cfg(test)]
mod tests;

impl App {
    /// Adds an event type to the app, so that systems can send it with an `EventWriter`
    /// and read it with an `EventReader`. Adding a type twice is the same as adding it once.
    ///
    /// Every system that reads the type gets each event once, whichever phase it is in and
    /// whether it runs before or after the sender. An event is dropped when every reader
    /// has had its turn, at most two frames in which the fixed step ran after it was sent.
    ///
    /// ```
    /// use vibe_core::ecs::*;
    /// use vibe_core::App;
    ///
    /// struct Scored(u32);
    /// event!(Scored);
    ///
    /// fn score(mut scored: EventWriter<Scored>) {
    ///     scored.send(Scored(10));
    /// }
    ///
    /// fn show(mut scored: EventReader<Scored>) {
    ///     for event in scored.read() {
    ///         println!("{} points", event.0);
    ///     }
    /// }
    ///
    /// let mut app = App::new();
    /// app.add_event::<Scored>();
    /// app.add_system(score).add_system(show);
    /// app.update();
    /// ```
    pub fn add_event<E: Event>(&mut self) -> &mut Self {
        EventLists::add::<E>(self.world_mut());
        self
    }
}
