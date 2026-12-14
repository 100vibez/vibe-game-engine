//! The system parameters that read and send an event (REQ-CORE-014).

use bevy_ecs::event::Event;
use bevy_ecs::system::SystemParam;

/// Reads the events of the type `E`. Each reader gets each event once.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Hit(u32);
/// event!(Hit);
///
/// fn count(mut hits: EventReader<Hit>) {
///     for hit in hits.read() {
///         println!("{}", hit.0);
///     }
/// }
/// ```
///
/// The type is added to the app with `App::add_event`.
#[derive(SystemParam)]
pub struct EventReader<'w, 's, E: Event> {
    inner: bevy_ecs::event::EventReader<'w, 's, E>,
}

impl<E: Event> EventReader<'_, '_, E> {
    /// Gives each event that was sent since the system last read, in the order it was
    /// sent.
    pub fn read(&mut self) -> impl Iterator<Item = &E> + '_ {
        self.inner.read()
    }

    /// Says whether no event waits to be read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// Sends events of the type `E`.
///
/// ```
/// use vibe_core::ecs::*;
///
/// struct Hit(u32);
/// event!(Hit);
///
/// fn hit(mut hits: EventWriter<Hit>) {
///     hits.send(Hit(3));
/// }
/// ```
#[derive(SystemParam)]
pub struct EventWriter<'w, E: Event> {
    inner: bevy_ecs::event::EventWriter<'w, E>,
}

impl<E: Event> EventWriter<'_, E> {
    /// Sends one event.
    pub fn send(&mut self, event: E) {
        self.inner.write(event);
    }
}
