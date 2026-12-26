//! A scene inside a scene (REQ-SCENE-018), the ids of its entities (REQ-SCENE-019) and the
//! refusal of a scene inside itself (REQ-SCENE-021).

use std::collections::HashMap;

use uuid::Uuid;

use crate::entity_ref::{rename_ids, NewIds};
use crate::validate::validate;
use crate::{
    EntityData, OverrideData, SceneDocument, SceneError, SceneSources, SpawnProblem, SpawnWarning,
    SCENE_FORMAT_VERSION,
};

/// The id of an entity that comes from an instance.
///
/// `instance` is the id of the instance as it is written in the scene that is spawned.
/// `source_ids` are the ids on the way to the entity, each as it is written in its own
/// file: for an entity of the source, its id alone; for an entity of an instance inside
/// the source, the id of that inner instance and then the id of the entity.
///
/// Each step is the UUID of version 5 (RFC 9562) with the id so far as the namespace and
/// the 16 bytes of the next id as the name. The rule does not change, so a tool outside
/// the engine can compute the same id.
#[must_use]
pub fn derived_id(instance: Uuid, source_ids: &[Uuid]) -> Uuid {
    let step = |namespace: Uuid, id: &Uuid| Uuid::new_v5(&namespace, id.as_bytes());
    source_ids.iter().fold(instance, step)
}

impl SceneDocument {
    /// Whether an entity of the document is an instance of another scene.
    #[must_use]
    pub fn has_instances(&self) -> bool {
        self.entities.iter().any(|entity| entity.instance.is_some())
    }

    /// The document with the entities of every instance put in: it has no instance, and it
    /// spawns the same world.
    ///
    /// An instance stays as an entity, without the field `instance`. Each entity of its
    /// source follows it, with the id of [`derived_id`]. An entity of the source that has
    /// no parent becomes a child of the instance. Instances inside a source are put in by
    /// the same rules, to any depth.
    ///
    /// # Errors
    ///
    /// [`SceneError::Instance`] when a source cannot be read or is not a valid scene, and
    /// [`SceneError::SceneInItself`] when a scene is inside itself, directly or through
    /// other scenes.
    pub fn without_instances(&self, sources: &SceneSources) -> Result<Self, SceneError> {
        let (scene, warnings) = self.without_instances_reporting(sources)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", self.name);
        }
        Ok(scene)
    }

    /// The document with the entities of every instance put in, as
    /// [`SceneDocument::without_instances`] gives it, and the changes of instances that
    /// could not be applied (REQ-SCENE-020). Nothing is written to the log.
    ///
    /// # Errors
    ///
    /// Those of [`SceneDocument::without_instances`].
    pub fn without_instances_reporting(
        &self,
        sources: &SceneSources,
    ) -> Result<(Self, Vec<SpawnWarning>), SceneError> {
        let put_in = self.with_instances_put_in(sources)?;
        Ok((put_in.scene, put_in.warnings))
    }

    /// The document with the entities of every instance put in, and where each of them
    /// comes from.
    pub(crate) fn with_instances_put_in(
        &self,
        sources: &SceneSources,
    ) -> Result<PutIn, SceneError> {
        let mut work = Work {
            sources,
            read: HashMap::new(),
            chain: Vec::new(),
            entities: Vec::with_capacity(self.entities.len()),
            warnings: Vec::new(),
            ways: HashMap::new(),
        };
        for entity in &self.entities {
            work.put(entity.clone(), Vec::new(), Vec::new())?;
        }
        let scene = Self {
            format_version: SCENE_FORMAT_VERSION,
            entities: work.entities,
            ..self.clone()
        };
        Ok(PutIn {
            scene,
            warnings: work.warnings,
            ways: work.ways,
            sources: work.read,
        })
    }
}

/// A document with its instances put in.
pub(crate) struct PutIn {
    /// The document, as [`SceneDocument::without_instances`] gives it.
    pub scene: SceneDocument,
    /// The changes of instances that could not be applied.
    pub warnings: Vec<SpawnWarning>,
    /// For each entity that comes from an instance, by the id that it has in `scene`: the
    /// ids on the way to it, each as it is written in its own file. The first is the id of
    /// the instance in the document; the rest are the `source_ids` of [`derived_id`].
    pub ways: HashMap<Uuid, Vec<Uuid>>,
    /// The sources that were read, directly or through other sources, by path.
    pub sources: HashMap<String, SceneDocument>,
}

/// The state of putting the instances of one document in.
struct Work<'a> {
    sources: &'a SceneSources,
    /// The sources that were read and found valid, by path.
    read: HashMap<String, SceneDocument>,
    /// The scenes that the entity at hand is inside, from the outside in.
    chain: Vec<String>,
    /// The entities so far.
    entities: Vec<EntityData>,
    /// The changes of instances that could not be applied.
    warnings: Vec<SpawnWarning>,
    /// See [`PutIn::ways`].
    ways: HashMap<Uuid, Vec<Uuid>>,
}

/// An instance whose source is put in: its final id, its name, and its changes. Those of
/// the scenes around it come last, so that they win.
struct Instance {
    id: Uuid,
    name: String,
    changes: Vec<OverrideData>,
    /// The ids on the way to the instance, see [`PutIn::ways`].
    way: Vec<Uuid>,
}

impl Work<'_> {
    /// Adds an entity whose id and parent are final, and then the entities of its source.
    /// `outer` are the changes that the scenes around it make to the entities of its
    /// source.
    /// Puts in an entity and, when it is an instance, the entities of its source. `way`
    /// has the ids on the way to an entity of a source, and is empty for an entity of the
    /// document itself.
    fn put(
        &mut self,
        mut entity: EntityData,
        outer: Vec<OverrideData>,
        mut way: Vec<Uuid>,
    ) -> Result<(), SceneError> {
        let Some(data) = entity.instance.take() else {
            self.entities.push(entity);
            return Ok(());
        };
        let mut changes = data.overrides;
        changes.extend(outer);
        if way.is_empty() {
            way.push(entity.id);
        }
        let instance = Instance {
            id: entity.id,
            name: entity.name.clone(),
            changes,
            way,
        };
        self.entities.push(entity);
        let scene = normal_path(&data.scene);
        let put = self.put_source(&instance, &scene);
        put.map_err(|error| match error {
            SceneError::SceneInItself { .. } => error,
            error => SceneError::Instance {
                entity: instance.id,
                name: instance.name,
                scene,
                error: Box::new(error),
            },
        })
    }

    /// Adds the entities of the scene at `path` under an instance, with its changes.
    fn put_source(&mut self, instance: &Instance, path: &str) -> Result<(), SceneError> {
        if self.chain.iter().any(|scene| scene == path) {
            let mut chain = self.chain.clone();
            chain.push(path.to_owned());
            return Err(SceneError::SceneInItself { chain });
        }
        let source = self.source(path)?;
        self.chain.push(path.to_owned());
        let mut used = vec![false; instance.changes.len()];
        let new_id = |entity: &EntityData| (entity.id, derived_id(instance.id, &[entity.id]));
        let new_ids: NewIds = source.entities.iter().map(new_id).collect();
        for mut entity in source.entities {
            // Before the changes of the instance, whose ids are those of the scenes around.
            let own = entity.instance.as_mut();
            let own = own.map_or(&mut [][..], |own| &mut own.overrides[..]);
            rename_ids(&mut entity.components, own, &new_ids);
            let deeper = self.change(&mut entity, instance, &mut used);
            let parent = entity
                .parent
                .map(|parent| derived_id(instance.id, &[parent]));
            entity.parent = Some(parent.unwrap_or(instance.id));
            let mut way = instance.way.clone();
            way.push(entity.id);
            entity.id = derived_id(instance.id, &[entity.id]);
            self.ways.insert(entity.id, way.clone());
            self.put(entity, deeper, way)?;
        }
        self.chain.pop();
        let unused = instance.changes.iter().zip(used).filter(|(_, used)| !used);
        self.warnings.extend(unused.map(|(change, _)| SpawnWarning {
            entity_id: instance.id,
            entity: instance.name.clone(),
            component: String::new(),
            problem: SpawnProblem::ChangeOfMissingEntity(change.entity.clone()),
        }));
        Ok(())
    }

    /// Applies the changes of an instance that name this entity of its source, which still
    /// has the id of its file. Returns the changes that name an entity of the source of
    /// this entity, for when it is an instance itself.
    fn change(
        &mut self,
        entity: &mut EntityData,
        instance: &Instance,
        used: &mut [bool],
    ) -> Vec<OverrideData> {
        let mut deeper = Vec::new();
        for (change, used) in instance.changes.iter().zip(used) {
            match change.entity.as_slice() {
                [id] if *id == entity.id => {
                    let spawned = derived_id(instance.id, &[entity.id]);
                    change.apply(entity, (&instance.name, spawned), &mut self.warnings);
                }
                [id, rest @ ..] if *id == entity.id && entity.instance.is_some() => {
                    deeper.push(OverrideData {
                        entity: rest.to_vec(),
                        ..change.clone()
                    });
                }
                _ => continue,
            }
            *used = true;
        }
        deeper
    }

    /// The scene of a path, read and checked once.
    fn source(&mut self, path: &str) -> Result<SceneDocument, SceneError> {
        if let Some(source) = self.read.get(path) {
            return Ok(source.clone());
        }
        let source = self.sources.read(path)?;
        validate(&source)?;
        self.read.insert(path.to_owned(), source.clone());
        Ok(source)
    }
}

/// The path with `.` and `..` taken out and `/` between its parts, so that two ways to
/// write one file are one scene. A name that is not a path, such as `asset://guid/<GUID>`, is
/// for the sources to read, and stays as it is.
fn normal_path(path: &str) -> String {
    if path.contains("://") {
        return path.to_owned();
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let root = if path.starts_with('/') { "/" } else { "" };
    format!("{root}{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::normal_path;

    #[test]
    fn req_scene_021_two_ways_to_write_a_path_are_one_scene() {
        assert_eq!(normal_path("a/../b.vscene"), "b.vscene");
        assert_eq!(normal_path("./levels//one.vscene"), "levels/one.vscene");
        assert_eq!(normal_path("levels\\one.vscene"), "levels/one.vscene");
        assert_eq!(
            normal_path("../shared/tree.vscene"),
            "../shared/tree.vscene"
        );
        assert_eq!(normal_path("/abs/./x.vscene"), "/abs/x.vscene");
        let identity = "asset://guid/550e8400-e29b-41d4-a716-446655440000?path=a/b.vscene";
        assert_eq!(normal_path(identity), identity);
    }
}
