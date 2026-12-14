//! Building a runtime scene from a text scene.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::Transform;

use super::{IdInText, RuntimeEntity, RuntimeScene};
use crate::entity_ref::{texts, with_entities, NewIds};
use crate::from_code::as_instance;
use crate::validate::{spawned_entities, validate};
use crate::world::pairs_named;
use crate::{
    derived_id, ComponentRegistry, Encoded, EncodedComponent, EntityData, EntityIdMap,
    SceneDocument, SceneError, SceneSources, SpawnProblem, SpawnWarning,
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// The runtime scene is also spawned as an instance from code
    /// ([`SceneSpawner::spawn_runtime_instance`](crate::SceneSpawner::spawn_runtime_instance)),
    /// so the build step makes the text scene such an instance once, and compares each
    /// component with it. A component whose bytes would give another component in an
    /// instance is carried as text, and [`BuiltScene::kept_as_text`] says so. A text that
    /// names an entity is noted in [`RuntimeEntity::ids_in_text`].
    ///
    /// [`RuntimeScene::together`] gets each entity with each entity of the scene that a
    /// component of it names, so that a game can put the scene into a world in units
    /// ([`RuntimeScene::into_units`], REQ-SCENE-044).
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
        Ok(build_noting(scene, sources, registry)?.0)
    }
}

/// What a build used besides the text scene and the registry (REQ-SCENE-030).
pub(super) struct Noted {
    /// The sources that were read, directly or through other sources, by path.
    pub sources: HashMap<String, SceneDocument>,
    /// Every component name of the scene with its instances put in. The registry is asked
    /// for these names and for no other.
    pub components: BTreeSet<String>,
}

/// Builds a runtime scene, as [`RuntimeScene::build`] does, and notes what it used.
pub(super) fn build_noting(
    scene: &SceneDocument,
    sources: &SceneSources,
    registry: &ComponentRegistry,
) -> Result<(BuiltScene, Noted), SceneError> {
    let put_in = scene.with_instances_put_in(sources)?;
    let (whole, warnings, mut ways) = (put_in.scene, put_in.warnings, put_in.ways);
    validate(&whole)?;
    let names = whole
        .entities
        .iter()
        .flat_map(|entity| entity.components.keys());
    let noted = Noted {
        sources: put_in.sources,
        components: names.cloned().collect(),
    };
    let spawned = spawned_entities(&whole);
    let mut tried = Tried::of(scene, &whole, &ways, sources)?;
    // A field that names an entity is read against the entities of a world. This world
    // is only for that: the bytes have the id, not the entity.
    let mut stand_ins = World::new();
    let mut ids = EntityIdMap::new();
    for entity in &spawned {
        let stand_in = stand_ins.spawn_empty();
        ids.insert(entity.id, stand_in);
        tried.spawns(entity.id, stand_in);
    }
    let mut built = BuiltScene {
        scene: RuntimeScene {
            id: whole.id,
            name: whole.name.clone(),
            entities: Vec::with_capacity(spawned.len()),
            together: pairs_named(&spawned),
        },
        warnings,
        kept_as_text: Vec::new(),
    };
    with_entities(ids, || {
        for entity in spawned {
            let (components, ids_in_text) = encoded(entity, registry, &mut tried, &mut built);
            built.scene.entities.push(RuntimeEntity {
                id: entity.id,
                source_ids: ways.remove(&entity.id).unwrap_or_default(),
                name: entity.name.clone(),
                parent: entity.parent,
                transform: entity.transform,
                tags: entity.tags.clone(),
                components,
                ids_in_text,
            });
        }
    });
    Ok((built, noted))
}

/// The instance id that the build step tries every scene with.
const TRIED_INSTANCE: Uuid = Uuid::from_u128(0x7669_6265_2d74_7269_6564_2d69_6e73_7421);

const NOT_THE_SAME_IN_AN_INSTANCE: &str =
    "in an instance from code, the bytes give another component than the text";

/// The text scene as an instance from code with the id [`TRIED_INSTANCE`], as the spawner
/// makes it. The build step reads from it what an instance changes in each component.
struct Tried {
    /// The entity of the instance, by the id that the entity has in the scene as it is.
    entities: HashMap<Uuid, EntityData>,
    /// The ids on the way to each entity, by the id that it has in the scene as it is:
    /// for one that the text scene has itself, its id alone. An entity that is not
    /// enabled is here too, because a text can name it.
    ways: HashMap<Uuid, Vec<Uuid>>,
    /// The id in the instance of each entity that is spawned.
    new_ids: NewIds,
    /// A stand-in for each entity that is spawned, by its id in the instance.
    stand_ins: EntityIdMap,
}

impl Tried {
    /// `whole` is `scene` with its instances put in, and `ways` are the ways of that.
    fn of(
        scene: &SceneDocument,
        whole: &SceneDocument,
        ways: &HashMap<Uuid, Vec<Uuid>>,
        sources: &SceneSources,
    ) -> Result<Self, SceneError> {
        let tried = as_instance(scene, TRIED_INSTANCE, &Transform::default());
        let tried = tried.with_instances_put_in(sources)?.scene;
        let mut ways = ways.clone();
        let own = scene.entities.iter();
        ways.extend(own.map(|entity| (entity.id, vec![entity.id])));
        let ids = whole.entities.iter().map(|entity| entity.id);
        Ok(Self {
            entities: ids.zip(tried.entities).collect(),
            ways,
            new_ids: NewIds::new(),
            stand_ins: EntityIdMap::new(),
        })
    }

    /// Takes note of an entity that is spawned, with the stand-in that it has.
    fn spawns(&mut self, id: Uuid, stand_in: Entity) {
        let Some(way) = self.ways.get(&id) else {
            return;
        };
        let new = derived_id(TRIED_INSTANCE, way);
        self.new_ids.insert(id, new);
        self.stand_ins.insert(new, stand_in);
    }

    /// The data that a component of an entity has in the instance.
    fn data(&self, entity: Uuid, component: &str) -> Option<&Value> {
        let data = self.entities.get(&entity)?.components.get(component)?;
        Some(data.as_json())
    }

    /// Whether the data has a text that is the id of an entity of the scene.
    fn names_an_entity(&self, data: &Value) -> bool {
        let named = |text: &&str| {
            let id = Uuid::try_parse(text).ok();
            id.is_some_and(|id| self.ways.contains_key(&id))
        };
        texts(data).iter().any(named)
    }

    /// The texts of the data of a component that the instance has with another id.
    fn ids_in_text(&self, entity: Uuid, component: &str, data: &Value) -> Vec<IdInText> {
        let Some(tried) = self.data(entity, component) else {
            return Vec::new();
        };
        let both = texts(data).into_iter().zip(texts(tried)).enumerate();
        let named = both.filter(|(_, (text, tried))| text != tried);
        let noted = named.filter_map(|(place, (text, _))| {
            let named = Uuid::try_parse(text).ok()?;
            Some(IdInText {
                component: component.to_owned(),
                text: place as u32,
                way: self.ways.get(&named)?.clone(),
            })
        });
        noted.collect()
    }

    /// Whether the bytes of a component, read as an instance from code reads them, give
    /// the component that the type reads from the data of the instance.
    fn same_from_bytes(
        &mut self,
        registry: &ComponentRegistry,
        (entity, component): (Uuid, &str),
        bytes: &[u8],
    ) -> bool {
        let data = self.entities.get(&entity);
        let Some(data) = data.and_then(|entity| entity.components.get(component)) else {
            return false;
        };
        let stand_ins = std::mem::take(&mut self.stand_ins);
        let new_ids = std::mem::take(&mut self.new_ids);
        let (stand_ins, (new_ids, same)) = with_entities(stand_ins, || {
            registry.same_from_bytes(component, data.as_json(), bytes, new_ids)
        });
        (self.stand_ins, self.new_ids) = (stand_ins, new_ids);
        same
    }

    /// Makes the encoded data of a component right for an instance from code too: bytes
    /// that an instance would read as another component give way to the text. Returns
    /// the texts of data that is carried as text that name an entity.
    fn checked(
        &mut self,
        registry: &ComponentRegistry,
        (entity, component): (Uuid, &str),
        data: &Value,
        encoded: &mut Encoded,
    ) -> Vec<IdInText> {
        if let EncodedComponent::Binary(bytes) = &encoded.data {
            let named = self.names_an_entity(data);
            if !named || self.same_from_bytes(registry, (entity, component), bytes) {
                return Vec::new();
            }
            encoded.data = EncodedComponent::Text(data.to_string());
            encoded.kept_as_text = Some(NOT_THE_SAME_IN_AN_INSTANCE.to_string());
        }
        self.ids_in_text(entity, component, data)
    }
}

/// The components of an entity as the registry encodes them, in the order of their names,
/// and the texts in them that name an entity. What cannot be encoded is a warning and is
/// left out.
fn encoded(
    entity: &EntityData,
    registry: &ComponentRegistry,
    tried: &mut Tried,
    built: &mut BuiltScene,
) -> (Vec<(String, EncodedComponent)>, Vec<IdInText>) {
    let warning = |component: &str, problem| SpawnWarning {
        entity_id: entity.id,
        entity: entity.name.clone(),
        component: component.to_string(),
        problem,
    };
    let mut components = Vec::with_capacity(entity.components.len());
    let mut ids_in_text = Vec::new();
    for (name, data) in &entity.components {
        let data = data.as_json();
        let mut encoded = match registry.encode(name, data) {
            Ok(encoded) => encoded,
            Err(problem) => {
                built.warnings.push(warning(name, problem));
                continue;
            }
        };
        ids_in_text.extend(tried.checked(registry, (entity.id, name), data, &mut encoded));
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
    (components, ids_in_text)
}
