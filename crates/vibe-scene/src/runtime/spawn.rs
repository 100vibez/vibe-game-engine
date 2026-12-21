//! Spawning a runtime scene into a world (REQ-SCENE-028).

use serde::de::DeserializeOwned;
use serde_json::Value;
use vibe_core::ecs::{Entity, World};

use super::{RuntimeEntity, RuntimeScene};
use crate::entity_ref::{with_new_ids, NewIds};
use crate::fields::setting_of;
use crate::spawner::{
    spawn_entities, spawn_entities_of_part, spawn_entities_staged, with_registry,
};
use crate::validate::{check, check_part};
use crate::{
    ComponentRegistry, EncodedComponent, EntityIdMap, SceneError, SceneHandle, SceneSpawner,
    SpawnProblem, SpawnWarning,
};

impl SceneSpawner {
    /// Spawns the entities of a runtime scene into the world. The world is the one that
    /// [`SceneSpawner::spawn`] gives for the text scene that the runtime scene was built
    /// from: the same entities, ids, parents, order of children and components.
    ///
    /// The handle, the ids and the registry are those of [`SceneSpawner::spawn`]. What
    /// could not be used is written to the log as a warning; use
    /// [`SceneSpawner::spawn_runtime_reporting`] to get the warnings as values.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn_runtime_with`].
    pub fn spawn_runtime(
        world: &mut World,
        scene: &RuntimeScene,
    ) -> Result<SceneHandle, SceneError> {
        let (handle, warnings) = Self::spawn_runtime_reporting(world, scene)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        Ok(handle)
    }

    /// Checks a runtime scene as [`SceneSpawner::spawn_runtime`] does before it spawns, and
    /// changes nothing.
    ///
    /// # Errors
    ///
    /// An id that is used twice, a parent that is not in the scene and an entity that is
    /// its own ancestor. An id that is in the world already is not looked for.
    pub fn check_runtime(scene: &RuntimeScene) -> Result<(), SceneError> {
        check(&scene.entities)
    }

    /// Spawns a runtime scene, as [`SceneSpawner::spawn_runtime`] does, and returns what
    /// could not be used. Nothing is written to the log.
    ///
    /// # Errors
    ///
    /// Those of [`SceneSpawner::spawn_runtime_with`].
    pub fn spawn_runtime_reporting(
        world: &mut World,
        scene: &RuntimeScene,
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        with_registry(world, |world, registry| {
            Self::spawn_runtime_with(world, scene, registry)
        })
    }

    /// Spawns a runtime scene, as [`SceneSpawner::spawn_runtime_reporting`] does, with the
    /// components of the given registry. It has to be the registry that the scene was
    /// built with.
    ///
    /// The build step has reported what the text scene has and a type cannot use, so a
    /// warning here is for a registry that differs from that of the build: a name that it
    /// does not have, or data that its type cannot read. The component is left out and the
    /// rest of the entity is spawned. A field that a type does not have is reported for a
    /// component that is carried as text.
    ///
    /// # Errors
    ///
    /// The scene is checked first, as a text scene is: an id that is used twice, a parent
    /// that is not in the scene and an entity that is its own ancestor are errors, as is
    /// an id that an entity of the world has. Nothing is spawned then. A runtime scene
    /// that the build step made has none of the first three.
    pub fn spawn_runtime_with(
        world: &mut World,
        scene: &RuntimeScene,
        registry: &ComponentRegistry,
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        spawn_with_ids(world, scene, registry, None)
    }

    /// Spawns one unit of a part of a built world ([`BuiltWorld`](crate::BuiltWorld)):
    /// entities of a cell, or of the always loaded part, that are put into the world
    /// together ([`RuntimeScene::into_units`]). A unit of a runtime scene that is not a
    /// world is spawned in the same way (REQ-SCENE-044): the units of a scene that the
    /// build step made, one after another into one spawn, give the world of
    /// [`SceneSpawner::spawn_runtime_reporting`].
    ///
    /// With `into`, the entities are added to that spawn, after those that it has. With
    /// `None` they are a new spawn, and its handle is returned. So the units of a part are
    /// put into a world one by one, and the part is still one spawn. No entity is also a
    /// new spawn without an entity.
    ///
    /// An entity whose parent is not in the unit gets the entity that the [`EntityIdMap`]
    /// of the world has for the id of the parent, and is put last in the list of its
    /// children. A component of the unit can name such an entity too
    /// ([`EntityRef`](crate::EntityRef)): one that is in the world then, of any unit or
    /// part.
    ///
    /// [`SceneSpawner::despawn`] removes the spawn, and leaves the entities above it.
    ///
    /// # Errors
    ///
    /// [`SceneError::NotSpawned`] when the spawn `into` was removed,
    /// [`SceneError::ParentNotInWorld`] for a parent that is not in the unit and not alive
    /// in the world, and the errors of [`SceneSpawner::spawn_runtime_with`]. Nothing is
    /// spawned then.
    pub fn spawn_runtime_unit_reporting(
        world: &mut World,
        into: Option<SceneHandle>,
        unit: &[RuntimeEntity],
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        with_registry(world, |world, registry| {
            spawn_unit(world, into, unit, registry)
        })
    }
}

impl SceneSpawner {
    /// Spawns a unit of a scene that is staged for a change (ADR-0166), as
    /// [`SceneSpawner::spawn_runtime_unit_reporting`] does, except that its ids go into
    /// `staged` instead of the [`EntityIdMap`] of the world. A parent that is not in the unit
    /// is looked up in `staged`, so an entity of the world with the same id is neither a
    /// parent nor a clash; [`SceneSpawner::adopt_ids`] makes the ids live at the handover.
    ///
    /// # Errors
    ///
    /// As [`SceneSpawner::spawn_runtime_unit_reporting`]; a parent must be in `staged`.
    pub fn spawn_runtime_unit_staged(
        world: &mut World,
        into: Option<SceneHandle>,
        unit: &[RuntimeEntity],
        staged: &mut EntityIdMap,
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        with_registry(world, |world, registry| {
            check_part(unit, |id| {
                let known = staged.get_entity(id);
                known.is_some_and(|entity| world.contains(entity))
            })?;
            let spawned: Vec<&RuntimeEntity> = unit.iter().collect();
            let (mut new_ids, mut warnings) = (None, Vec::new());
            let map = std::mem::take(staged);
            let (map, handle) =
                spawn_entities_staged(world, into, &spawned, map, |world, entity, data| {
                    let mut read = Read {
                        registry,
                        new_ids: &mut new_ids,
                        warnings: &mut warnings,
                    };
                    read.spawn_components(world, entity, data);
                });
            *staged = map;
            Ok((handle?, warnings))
        })
    }

    /// Makes the ids of a staged scene live: they enter the [`EntityIdMap`] of the world.
    ///
    /// # Errors
    ///
    /// [`SceneError::IdInWorld`] when the map of the world has one of the ids for an entity
    /// that is alive; nothing enters the map then.
    pub fn adopt_ids(world: &mut World, staged: EntityIdMap) -> Result<(), SceneError> {
        if let Some(clash) = Self::live_clash(world, &staged, |_| false) {
            return Err(clash);
        }
        let mut ids = world.remove_resource::<EntityIdMap>().unwrap_or_default();
        ids.extend(staged);
        world.insert_resource(ids);
        Ok(())
    }

    /// The first id of `staged` that the map of the world has for an entity that is alive and
    /// for which `leaving` is false, as the error that adopting it would give.
    #[must_use]
    pub fn live_clash(
        world: &World,
        staged: &EntityIdMap,
        leaving: impl Fn(Entity) -> bool,
    ) -> Option<SceneError> {
        let ids = world.get_resource::<EntityIdMap>()?;
        staged.iter().find_map(|(id, own)| {
            let live = ids.get_entity(id)?;
            let clash = live != own && world.contains(live) && !leaving(live);
            clash.then(|| {
                let name = world
                    .get::<vibe_core::Name>(own)
                    .map(|name| name.as_str().to_owned());
                SceneError::IdInWorld {
                    entity: id,
                    name: name.unwrap_or_default(),
                }
            })
        })
    }
}

fn spawn_unit(
    world: &mut World,
    into: Option<SceneHandle>,
    unit: &[RuntimeEntity],
    registry: &ComponentRegistry,
) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
    let ids = world.get_resource::<EntityIdMap>();
    check_part(unit, |id| {
        let known = ids.and_then(|ids| ids.get_entity(id));
        known.is_some_and(|entity| world.contains(entity))
    })?;
    let spawned: Vec<&RuntimeEntity> = unit.iter().collect();
    let (mut new_ids, mut warnings) = (None, Vec::new());
    let handle = spawn_entities_of_part(world, into, &spawned, |world, entity, data| {
        let mut read = Read {
            registry,
            new_ids: &mut new_ids,
            warnings: &mut warnings,
        };
        read.spawn_components(world, entity, data);
    })?;
    Ok((handle, warnings))
}

/// Spawns a runtime scene, as [`SceneSpawner::spawn_runtime_with`] does. With `new_ids`,
/// an entity that the bytes of a component name by an id of the map is the entity with the
/// new id: the scene is an instance from code, whose entities have the new ids already.
pub(super) fn spawn_with_ids(
    world: &mut World,
    scene: &RuntimeScene,
    registry: &ComponentRegistry,
    mut new_ids: Option<NewIds>,
) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
    check(&scene.entities)?;
    let spawned: Vec<&RuntimeEntity> = scene.entities.iter().collect();
    let mut warnings = Vec::new();
    let handle = spawn_entities(world, &spawned, |world, entity, data| {
        let mut read = Read {
            registry,
            new_ids: &mut new_ids,
            warnings: &mut warnings,
        };
        read.spawn_components(world, entity, data);
    })?;
    Ok((handle, warnings))
}

/// What the components of a runtime scene are read with.
struct Read<'a> {
    registry: &'a ComponentRegistry,
    /// See [`spawn_with_ids`].
    new_ids: &'a mut Option<NewIds>,
    warnings: &'a mut Vec<SpawnWarning>,
}

impl Read<'_> {
    /// Puts the components of a runtime entity onto an entity of the world, and adds a
    /// warning for each thing that could not be used.
    fn spawn_components(&mut self, world: &mut World, entity: Entity, data: &RuntimeEntity) {
        for (name, encoded) in &data.components {
            if self.registry.is_setting(name) {
                continue;
            }
            match self.spawn(world, entity, name, encoded) {
                Ok(fields) => {
                    let fields = fields.into_iter().map(SpawnProblem::UnknownField);
                    let warnings = fields.map(|problem| data.warning(name, problem));
                    self.warnings.extend(warnings);
                }
                Err(problem) => self.warnings.push(data.warning(name, problem)),
            }
        }
    }

    /// Puts one component on the entity. The new ids are for bytes only: text has them
    /// written already.
    fn spawn(
        &mut self,
        world: &mut World,
        entity: Entity,
        name: &str,
        encoded: &EncodedComponent,
    ) -> Result<Vec<String>, SpawnProblem> {
        let registry = self.registry;
        let binary = matches!(encoded, EncodedComponent::Binary(_));
        let Some(new_ids) = self.new_ids.take_if(|_| binary) else {
            return registry.spawn_encoded(name, world, entity, encoded);
        };
        let (new_ids, spawned) = with_new_ids(new_ids, || {
            registry.spawn_encoded(name, world, entity, encoded)
        });
        *self.new_ids = Some(new_ids);
        spawned
    }
}

impl RuntimeEntity {
    /// Reads the setting `name` that the entity carries as a `T`, as
    /// [`read_setting`](crate::read_setting) reads it from the entity of the text scene:
    /// the same value and the same warnings.
    ///
    /// A loader that reads the settings of a scene reads those of the entities that the
    /// text scene has itself, which have no [`RuntimeEntity::source_ids`]. The settings of
    /// an entity of an instance are carried too, and are not read for the scene.
    pub fn read_setting<T: DeserializeOwned>(
        &self,
        name: &str,
        warnings: &mut Vec<SpawnWarning>,
    ) -> Option<T> {
        let (_, data) = self.components.iter().find(|(known, _)| known == name)?;
        let text = match data {
            EncodedComponent::Text(text) => serde_json::from_str::<Value>(text),
            EncodedComponent::Binary(_) => {
                let why = "it is not carried as text: the scene was built with a registry \
                           that does not have the name as a setting";
                warnings.push(self.warning(name, SpawnProblem::InvalidData(why.to_string())));
                return None;
            }
        };
        match text {
            Ok(data) => setting_of(self, name, &data, warnings),
            Err(error) => {
                let problem = SpawnProblem::InvalidData(error.to_string());
                warnings.push(self.warning(name, problem));
                None
            }
        }
    }

    fn warning(&self, component: &str, problem: SpawnProblem) -> SpawnWarning {
        SpawnWarning {
            entity_id: self.id,
            entity: self.name.clone(),
            component: component.to_string(),
            problem,
        }
    }
}
