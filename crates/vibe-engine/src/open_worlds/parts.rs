//! A part of an open world, its always loaded part or a cell, on its way into the running
//! world and out of it (REQ-SCENE-039). A scene that is loaded in the background goes the
//! same way (REQ-SCENE-044).

use std::collections::VecDeque;
use std::sync::Arc;

use vibe_core::ecs::World;

use super::reading::ReadId;
use uuid::Uuid;

use crate::scene::{EntityIdMap, RuntimeEntity, SceneError, SceneHandle, SceneSpawner};

/// How far a part of a world is, or a scene that is loaded in the background.
pub(super) enum Part {
    /// Nothing of it is in the running world, and nothing is being read.
    NotLoaded,
    /// The thread reads it.
    Reading(ReadId),
    /// It was read, and its units are put into the running world.
    Putting(Units),
    /// All of it is in the running world, as this spawn.
    Loaded(SceneHandle),
    Removing(SceneHandle),
    /// It could not be read or spawned.
    Failed(Arc<SceneError>),
}

/// The units of a part that are not in the running world yet, and the spawn of those that
/// are.
pub(super) struct Units {
    waiting: VecDeque<Vec<RuntimeEntity>>,
    spawn: Option<SceneHandle>,
}

impl Part {
    /// A part that was read, with the units that it was divided into.
    pub fn read(units: Vec<Vec<RuntimeEntity>>) -> Self {
        Self::Putting(Units {
            waiting: units.into(),
            spawn: None,
        })
    }

    /// Whether the part is on its way into the running world.
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Reading(_) | Self::Putting(_))
    }

    /// Puts the next unit of the part into the running world, whole. With its last unit
    /// the part is loaded. A unit that cannot be spawned fails the part, and what is there
    /// of it is removed.
    ///
    /// What a unit could not use is written to the log, for the `kind`, `World` or
    /// `Scene`, with the name `name`.
    pub fn put_next(&mut self, world: &mut World, kind: &str, name: &str) {
        self.put_next_into(world, kind, name, None);
    }

    /// Puts the next unit as [`Part::put_next`] does; with `staged`, its ids go into that map
    /// and not into the map of the world (ADR-0166, decision 3). Gives the ids of the
    /// entities of the unit with the id of their parent, if any, when it was put.
    pub fn put_next_into(
        &mut self,
        world: &mut World,
        kind: &str,
        name: &str,
        staged: Option<&mut EntityIdMap>,
    ) -> Vec<(Uuid, Option<Uuid>)> {
        let Self::Putting(units) = self else {
            return Vec::new();
        };
        let unit = units.waiting.pop_front().unwrap_or_default();
        let put = match staged {
            Some(ids) => SceneSpawner::spawn_runtime_unit_staged(world, units.spawn, &unit, ids),
            None => SceneSpawner::spawn_runtime_unit_reporting(world, units.spawn, &unit),
        };
        let (spawn, warnings) = match put {
            Ok(put) => put,
            Err(error) => {
                self.remove(world);
                *self = Self::Failed(Arc::new(error));
                return Vec::new();
            }
        };
        units.spawn = Some(spawn);
        if units.waiting.is_empty() {
            *self = Self::Loaded(spawn);
        }
        for warning in &warnings {
            log::warn!("{kind} '{name}': {warning}");
        }
        unit.iter()
            .map(|entity| (entity.id, entity.parent))
            .collect()
    }

    /// Takes the part out of the running world: what is there of it is removed, and what
    /// is on its way never appears. A failed part stays failed.
    pub fn remove(&mut self, world: &mut World) {
        if matches!(self, Self::Failed(_)) {
            return;
        }
        let spawn = self.spawn();
        if let Some(Err(error)) = spawn.map(|spawn| SceneSpawner::despawn(world, spawn)) {
            log::warn!("{error}");
        }
        *self = Self::NotLoaded;
    }

    pub fn spawn(&self) -> Option<SceneHandle> {
        match self {
            Self::Loaded(spawn) | Self::Removing(spawn) => Some(*spawn),
            Self::Putting(units) => units.spawn,
            _ => None,
        }
    }
}
