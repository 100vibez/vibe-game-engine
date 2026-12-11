//! Building a runtime scene from a text scene.

use uuid::Uuid;
use vibe_core::ecs::World;

use super::{RuntimeEntity, RuntimeScene};
use crate::entity_ref::with_entities;
use crate::validate::{spawned_entities, validate};
use crate::{
    ComponentRegistry, EncodedComponent, EntityData, EntityIdMap, SceneDocument, SceneError,
    SceneSources, SpawnProblem, SpawnWarning,
};

/// What [`RuntimeScene::build`] gives.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltScene {
    /// The runtime scene.
    pub scene: RuntimeScene,
    /// What the spawner would report for the text scene: a component that is not
    /// registered, data that a type cannot read, a field that a type does not have, and a
    /// change of an instance that cannot be applied. A component of the first two kinds is
    /// not in the runtime scene.
    pub warnings: Vec<SpawnWarning>,
    /// The components whose type has a binary encoding and that are carried as text.
    pub kept_as_text: Vec<KeptAsText>,
}

/// A component that is carried as text though its type has a binary encoding
/// (REQ-SCENE-027). It is loaded correctly, and more slowly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptAsText {
    /// The id of the entity.
    pub entity_id: Uuid,
    /// The name of the entity.
    pub entity: String,
    /// The name of the component.
    pub component: String,
    /// What the check of the bytes found.
    pub why: String,
}

impl RuntimeScene {
    /// Builds the runtime scene of a text scene.
    ///
    /// The entities of every instance are put in from `sources`, with their derived ids,
    /// the changes of the instance applied and the references between entities renamed, as
    /// the spawner does. The scene is checked as the spawner checks it. An entity that is
    /// not enabled is left out, with every entity under it. Each component is encoded by
    /// `registry`; a setting of the scene is carried as its text.
    ///
    /// The text scene is not changed. The same scene, sources and registry give the same
    /// runtime scene.
    ///
    /// # Errors
    ///
    /// The errors of the spawner for a scene that is not valid: a source that cannot be
    /// read, a scene inside itself, an id that is used twice, a parent that is not in the
    /// scene, and an entity that is its own ancestor.
    pub fn build(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
    ) -> Result<BuiltScene, SceneError> {
        let put_in = scene.with_instances_put_in(sources)?;
        let (scene, warnings, mut ways) = (put_in.scene, put_in.warnings, put_in.ways);
        validate(&scene)?;
        let spawned = spawned_entities(&scene);
        // A field that names an entity is read against the entities of a world. This world
        // is only for that: the bytes have the id, not the entity.
        let mut stand_ins = World::new();
        let mut ids = EntityIdMap::new();
        for entity in &spawned {
            ids.insert(entity.id, stand_ins.spawn_empty());
        }
        let mut built = BuiltScene {
            scene: RuntimeScene {
                id: scene.id,
                name: scene.name.clone(),
                entities: Vec::with_capacity(spawned.len()),
            },
            warnings,
            kept_as_text: Vec::new(),
        };
        with_entities(ids, || {
            for entity in spawned {
                let components = encoded(entity, registry, &mut built);
                built.scene.entities.push(RuntimeEntity {
                    id: entity.id,
                    source_ids: ways.remove(&entity.id).unwrap_or_default(),
                    name: entity.name.clone(),
                    parent: entity.parent,
                    transform: entity.transform,
                    tags: entity.tags.clone(),
                    components,
                });
            }
        });
        Ok(built)
    }
}

/// The components of an entity as the registry encodes them, in the order of their names.
/// What cannot be encoded is a warning and is left out.
fn encoded(
    entity: &EntityData,
    registry: &ComponentRegistry,
    built: &mut BuiltScene,
) -> Vec<(String, EncodedComponent)> {
    let warning = |component: &str, problem| SpawnWarning {
        entity_id: entity.id,
        entity: entity.name.clone(),
        component: component.to_string(),
        problem,
    };
    let mut components = Vec::with_capacity(entity.components.len());
    for (name, data) in &entity.components {
        let encoded = match registry.encode(name, data.as_json()) {
            Ok(encoded) => encoded,
            Err(problem) => {
                built.warnings.push(warning(name, problem));
                continue;
            }
        };
        let unknown = encoded.unknown_fields.into_iter();
        let unknown = unknown.map(|field| warning(name, SpawnProblem::UnknownField(field)));
        built.warnings.extend(unknown);
        if let Some(why) = encoded.kept_as_text {
            built.kept_as_text.push(KeptAsText {
                entity_id: entity.id,
                entity: entity.name.clone(),
                component: name.clone(),
                why,
            });
        }
        components.push((name.clone(), encoded.data));
    }
    components
}
