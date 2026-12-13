//! A part of an open world, its always loaded part or a cell, on its way into the running
//! world and out of it (REQ-SCENE-039).

use std::collections::VecDeque;
use std::sync::Arc;

use vibe_core::ecs::World;

use super::reading::ReadId;
use crate::scene::{
    RuntimeEntity, SceneError, SceneHandle, SceneSpawner, SpawnProblem, SpawnWarning,
};

/// How far a part of a world is.
pub(super) enum Part {
    /// Nothing of it is in the running world, and nothing is being read.
    NotLoaded,
    /// The thread reads it.
    Reading(ReadId),
    /// It was read, and its units are put into the running world.
    Putting(Units),
    /// All of it is in the running world, as this spawn.
    Loaded(SceneHandle),
    /// It could not be read or spawned.
    Failed(Arc<SceneError>),
}

/// The units of a part that are not in the running world yet, and the spawn of those that
/// are.
pub(super) struct Units {
    waiting: VecDeque<Vec<RuntimeEntity>>,
    spawn: Option<SceneHandle>,
    /// The components that could not be read when their unit was put, each on a copy of
    /// its entity that has nothing else. One that names an entity of a later unit of the
    /// part is among them. They are read again with the last unit.
    left_out: Vec<RuntimeEntity>,
}

impl Part {
    /// A part that was read, with the units that it was divided into.
    pub fn read(units: Vec<Vec<RuntimeEntity>>) -> Self {
        Self::Putting(Units {
            waiting: units.into(),
            spawn: None,
            left_out: Vec::new(),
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
    /// What a unit could not use is written to the log, for the world `name`.
    pub fn put_next(&mut self, world: &mut World, name: &str) {
        let Self::Putting(units) = self else {
            return;
        };
        // A part without an entity is a spawn without one.
        let unit = units.waiting.pop_front().unwrap_or_default();
        let put = SceneSpawner::spawn_runtime_unit_reporting(world, units.spawn, &unit);
        let (spawn, mut warnings) = match put {
            Ok(put) => put,
            Err(error) => {
                self.remove(world);
                *self = Self::Failed(Arc::new(error));
                return;
            }
        };
        units.spawn = Some(spawn);
        let is_last = units.waiting.is_empty();
        if is_last {
            let again = std::mem::take(&mut units.left_out);
            warnings.extend(SceneSpawner::spawn_runtime_components_reporting(
                world, &again,
            ));
            *self = Self::Loaded(spawn);
        } else {
            units.left_out.extend(take_unread(&unit, &mut warnings));
        }
        for warning in &warnings {
            log::warn!("World '{name}': {warning}");
        }
    }

    /// Takes the part out of the running world: what is there of it is removed, and what
    /// is on its way never appears. A failed part stays failed.
    pub fn remove(&mut self, world: &mut World) {
        let spawn = match self {
            Self::Loaded(spawn) => Some(*spawn),
            Self::Putting(units) => units.spawn,
            Self::Failed(_) => return,
            Self::NotLoaded | Self::Reading(_) => None,
        };
        // The handle is of this world and was not removed, so this does not fail.
        if let Some(Err(error)) = spawn.map(|spawn| SceneSpawner::despawn(world, spawn)) {
            log::warn!("{error}");
        }
        *self = Self::NotLoaded;
    }
}

/// Takes the warnings of the components of a unit that could not be read, and gives each
/// of those components on a copy of its entity that has nothing else.
fn take_unread(unit: &[RuntimeEntity], warnings: &mut Vec<SpawnWarning>) -> Vec<RuntimeEntity> {
    let is_unread =
        |warning: &SpawnWarning| matches!(warning.problem, SpawnProblem::InvalidData(_));
    let mut unread = Vec::new();
    for warning in warnings.iter().filter(|warning| is_unread(warning)) {
        let Some(entity) = unit.iter().find(|entity| entity.id == warning.entity_id) else {
            continue;
        };
        let components = entity.components.iter();
        let named = components.filter(|(name, _)| *name == warning.component);
        unread.push(RuntimeEntity {
            id: entity.id,
            source_ids: Vec::new(),
            name: entity.name.clone(),
            parent: entity.parent,
            transform: entity.transform,
            tags: Vec::new(),
            components: named.cloned().collect(),
            ids_in_text: Vec::new(),
        });
    }
    warnings.retain(|warning| !is_unread(warning));
    unread
}
