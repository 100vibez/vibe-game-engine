//! The systems of one phase, for the frame of the engine.

use super::system::ThisCrate;
use super::{IntoSystem, World};
use bevy_ecs::component::ComponentId;
use bevy_ecs::schedule::{LogLevel, Schedule, ScheduleBuildError, ScheduleBuildSettings};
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
        let order =
            |error: ScheduleBuildError| format!("its systems cannot be put in order: {error}");
        if find_unordered {
            self.schedule.set_build_settings(settings(LogLevel::Error));
            match self.schedule.initialize(world.library_mut()) {
                Err(ScheduleBuildError::Ambiguity(pairs)) => self.unordered = Some(pairs),
                Err(error) => return Err(order(error)),
                Ok(()) => {}
            }
            self.schedule.set_build_settings(settings(LogLevel::Ignore));
        }
        self.schedule
            .initialize(world.library_mut())
            .map_err(order)?;
        self.changed = false;
        self.find_missing_events(world)
    }

    /// The error for the first system that reads or writes an event type that the world
    /// does not have.
    fn find_missing_events(&self, world: &mut World) -> Result<(), String> {
        let world = world.library_mut();
        let Ok(systems) = self.schedule.systems() else {
            return Ok(());
        };
        let missing = systems
            .flat_map(|(_, system)| {
                let resources = system.component_access().resource_reads_and_writes();
                resources.map(move |resource| (system.name(), resource))
            })
            .find_map(|(system, resource)| Some((system, missing_event(world, resource)?)));
        let Some((system, event)) = missing else {
            return Ok(());
        };
        Err(format!(
            "the system `{system}` reads or writes the event `{event}`, which was not added. \
             Add it with `App::add_event::<{event}>()`"
        ))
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
            .map(|(_, system)| system.name().into_owned())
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
    let list = std::any::type_name::<bevy_ecs::event::Events<bevy_ecs::world::OnAdd>>();
    let (list, _) = list.split_once('<')?;
    resource
        .strip_prefix(list)?
        .strip_prefix('<')?
        .strip_suffix('>')
}
