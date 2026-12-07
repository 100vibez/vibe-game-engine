//! The systems of one phase, for the frame of the engine.

use super::World;
use bevy_ecs::schedule::{
    LogLevel, Schedule, ScheduleBuildError, ScheduleBuildSettings, SystemConfigs,
};

/// The systems of one phase of the frame, with their order.
#[derive(Default)]
pub(crate) struct Systems {
    schedule: Schedule,
    /// Whether a system was added since the order was last worked out.
    changed: bool,
    /// The systems that change the same data with no order between them, as text.
    unordered: Option<String>,
}

impl Systems {
    pub(crate) fn add(&mut self, systems: SystemConfigs) {
        self.schedule.add_systems(systems);
        self.changed = true;
    }

    /// Works out the order of the systems, if one was added since the last time.
    ///
    /// With `find_unordered`, it also finds the systems that change the same data with no
    /// order between them. The error is the text for a set of orders that cannot be kept.
    pub(crate) fn prepare(
        &mut self,
        world: &mut World,
        find_unordered: bool,
    ) -> Result<(), String> {
        if !self.changed {
            return Ok(());
        }
        self.unordered = None;
        if find_unordered {
            self.schedule.set_build_settings(settings(LogLevel::Error));
            match self.schedule.initialize(world.library_mut()) {
                Err(ScheduleBuildError::Ambiguity(pairs)) => self.unordered = Some(pairs),
                Err(error) => return Err(error.to_string()),
                Ok(()) => {}
            }
            self.schedule.set_build_settings(settings(LogLevel::Ignore));
        }
        self.schedule
            .initialize(world.library_mut())
            .map_err(|error| error.to_string())?;
        self.changed = false;
        Ok(())
    }

    /// Runs the systems. [`Self::prepare`] comes first.
    pub(crate) fn run(&mut self, world: &mut World) {
        self.schedule.run(world.library_mut());
    }

    /// The names of the systems, in the order in which they run. Empty before
    /// [`Self::prepare`].
    pub(crate) fn names(&self) -> Vec<String> {
        let Ok(systems) = self.schedule.systems() else {
            return Vec::new();
        };
        systems
            .map(|(_, system)| system.name().into_owned())
            .filter(|name| !name.starts_with("bevy_ecs::"))
            .collect()
    }

    pub(crate) fn unordered(&self) -> Option<&str> {
        self.unordered.as_deref()
    }
}

fn settings(ambiguity_detection: LogLevel) -> ScheduleBuildSettings {
    ScheduleBuildSettings {
        ambiguity_detection,
        ..ScheduleBuildSettings::default()
    }
}
