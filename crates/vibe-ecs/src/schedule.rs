//! The systems of one phase, for the frame of the engine.

use super::system::ThisCrate;
use super::{IntoSystem, World};
use bevy_ecs::component::ComponentId;
use bevy_ecs::message::{Message, Messages};
use bevy_ecs::schedule::{
    LogLevel, Schedule, ScheduleBuildError, ScheduleBuildSettings, ScheduleBuildWarning,
};
use bevy_ecs::system::{System, SystemAccess};
use bevy_ecs::world::World as LibraryWorld;

/// The systems of one phase of the frame, with their order.
#[derive(Default)]
pub struct Systems {
    schedule: Schedule,
    /// Whether a system was added since the order was last worked out.
    changed: bool,
    /// The systems that change the same data with no order between them, as text.
    unordered: Option<String>,
}

impl Systems {
    /// Adds systems, which run in the order that they ask for.
    pub fn add<Marker>(&mut self, systems: impl IntoSystem<Marker>) {
        self.schedule
            .add_systems(systems.into_library_systems(ThisCrate(())));
        self.changed = true;
    }

    /// Works out the order of the systems, if one was added since the last time.
    ///
    /// With `find_unordered`, it also finds the systems that change the same data with no
    /// order between them. The error is the text for a set of orders that cannot be kept.
    pub fn prepare(&mut self, world: &mut World, find_unordered: bool) -> Result<(), String> {
        if !self.changed {
            return Ok(());
        }
        self.unordered = None;
        let world = world.library_mut();
        let missing = self.find_missing_event(world);
        if find_unordered {
            self.schedule.set_build_settings(settings(LogLevel::Error));
            match self.schedule.initialize(world) {
                Err(ScheduleBuildError::Elevated(pairs @ ScheduleBuildWarning::Ambiguity(_))) => {
                    self.unordered = Some(pairs.to_string(self.schedule.graph(), world));
                }
                Err(error) => return Err(self.no_order(&error, world)),
                Ok(_) => {}
            }
            self.schedule.set_build_settings(settings(LogLevel::Ignore));
        }
        if let Err(error) = self.schedule.initialize(world) {
            return Err(self.no_order(&error, world));
        }
        self.changed = false;
        missing.map_or(Ok(()), Err)
    }

    /// The text for a set of orders that cannot be kept, with the names of the systems.
    fn no_order(&self, error: &ScheduleBuildError, world: &LibraryWorld) -> String {
        let error = error.to_string(self.schedule.graph(), world);
        format!("its systems cannot be put in order: {error}")
    }

    /// The error for the first system, of those that have no place in the order yet,
    /// that reads or writes an event type that the world does not have.
    ///
    /// The library says what a system reads and writes only as the answer of making the
    /// system ready, so each such system is made ready here. The library makes it ready
    /// once more when it works out the order; a system that has not run yet is the same
    /// after that as after one time.
    fn find_missing_event(&mut self, world: &mut LibraryWorld) -> Option<String> {
        let systems = &mut self.schedule.graph_mut().systems;
        let waiting: Vec<_> = systems.iter().map(|(key, ..)| key).collect();
        for key in waiting {
            let Some(system) = systems.get_mut(key) else {
                continue;
            };
            let SystemAccess::Shared(access) = system.initialize(world) else {
                continue;
            };
            let Some(used) = access.combined_access().reads().as_finite_set() else {
                continue;
            };
            let Some(event) = used.iter().find_map(|data| missing_event(world, data)) else {
                continue;
            };
            let system = system.name();
            return Some(format!(
                "the system `{system}` reads or writes the event `{event}`, which was not \
                 added. Add it with `App::add_event::<{event}>()`"
            ));
        }
        None
    }

    /// Runs the systems. [`Self::prepare`] comes first.
    pub fn run(&mut self, world: &mut World) {
        self.schedule.run(world.library_mut());
    }

    /// The names of the systems, in the order in which they run. Empty before
    /// [`Self::prepare`].
    pub fn names(&self) -> Vec<String> {
        let Ok(systems) = self.schedule.systems() else {
            return Vec::new();
        };
        systems
            .map(|(_, system)| system.name().to_string())
            .filter(|name| !name.starts_with("bevy_ecs::"))
            .collect()
    }

    pub fn unordered(&self) -> Option<&str> {
        self.unordered.as_deref()
    }
}

fn settings(ambiguity_detection: LogLevel) -> ScheduleBuildSettings {
    ScheduleBuildSettings {
        ambiguity_detection,
        ..ScheduleBuildSettings::default()
    }
}

/// The event type of a resource, when the resource is the list of an event type and the
/// world does not have it.
fn missing_event(world: &LibraryWorld, resource: ComponentId) -> Option<String> {
    if world.contains_resource_by_id(resource) {
        return None;
    }
    let name = world.components().get_name(resource)?;
    event_type(&name).map(str::to_owned)
}

/// The event type of the resource that holds its list, from the name of the resource.
fn event_type(resource: &str) -> Option<&str> {
    let list = std::any::type_name::<Messages<AnyEvent>>();
    let (list, _) = list.split_once('<')?;
    resource
        .strip_prefix(list)?
        .strip_prefix('<')?
        .strip_suffix('>')
}

/// An event type, for the name of the type of the lists of events.
struct AnyEvent;

impl Message for AnyEvent {}
