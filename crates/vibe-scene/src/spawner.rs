//! Scene spawning into ECS world.

use crate::entity_ref::with_entities;
use crate::id_map::EntityIdMap;
use crate::parts::EntityParts;
use crate::spawned::SpawnedScenes;
use crate::validate::{spawned_entities, validate};
use crate::{
    ComponentRegistry, EntityData, InScene, SceneDocument, SceneError, SceneHandle, SceneSources,
    SpawnProblem, SpawnWarning, Tags,
};
use std::borrow::Cow;
use uuid::Uuid;
use vibe_core::ecs::{Entity, Mut, World};
use vibe_core::{ChildrenIds, EntityId, Name, Parent, ParentId};

/// Handles spawning scenes into an ECS world.
///
/// The components of an entity are resolved by name through a [`ComponentRegistry`]: the
/// spawner has no list of component names of its own. [`SceneSpawner::spawn`],
/// [`SceneSpawner::spawn_reporting`] and [`SceneSpawner::update_entity`] use the registry
/// that is a resource of the world, and the built-in one
/// ([`ComponentRegistry::with_builtins`]) when the world has none.
pub struct SceneSpawner;

impl SceneSpawner {
    /// Spawns the entities of a scene document into the world.
    ///
    /// The whole document is checked first: an id that is used twice, a parent that is not
    /// in the scene or an entity that is its own ancestor is an error, and nothing is
    /// spawned. An entity that is not enabled is left out, with all its descendants.
    ///
    /// A scene can be spawned into a world that has scenes already. An id that an entity
    /// of the world has is an error too, and nothing is spawned.
    ///
    /// Returns the handle of the spawn. Every entity carries it in [`InScene`], and
    /// [`SceneSpawner::despawn`] removes the spawn by it. The entity of an id is in the
    /// resource [`EntityIdMap`] of the world.
    /// What the spawner could not use is written to the log as a warning; use
    /// [`SceneSpawner::spawn_reporting`] to get these warnings as values.
    pub fn spawn(world: &mut World, scene: &SceneDocument) -> Result<SceneHandle, SceneError> {
        let (handle, warnings) = Self::spawn_reporting(world, scene)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        Ok(handle)
    }

    /// Spawns all entities from a scene document into the world, as [`SceneSpawner::spawn`]
    /// does, and returns what the spawner could not use.
    ///
    /// Each of these gives one [`SpawnWarning`], and the rest of the entity is spawned: a
    /// component name that is not registered, data that the component type cannot read,
    /// and a field that the component type does not have. Nothing is written to the log.
    pub fn spawn_reporting(
        world: &mut World,
        scene: &SceneDocument,
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        with_registry(world, |world, registry| {
            Self::spawn_with(world, scene, registry)
        })
    }

    /// Spawns all entities from a scene document, as [`SceneSpawner::spawn_reporting`]
    /// does, with the components of the given registry.
    pub fn spawn_with(
        world: &mut World,
        scene: &SceneDocument,
        registry: &ComponentRegistry,
    ) -> Result<(SceneHandle, Vec<SpawnWarning>), SceneError> {
        let (scene, mut warnings) = without_instances(world, scene)?;
        let scene = &*scene;
        validate(scene)?;
        let spawned = spawned_entities(scene);
        let handle = spawn_entities(world, &spawned, |world, entity, data| {
            spawn_components(world, entity, data, registry, &mut warnings);
        })?;
        Ok((handle, warnings))
    }

    /// Checks a scene as [`SceneSpawner::spawn`] does before it spawns, with the sources of
    /// the world for its instances, and changes nothing.
    ///
    /// # Errors
    ///
    /// A source that cannot be read or is not valid, a scene inside itself, and what
    /// [`SceneDocument::validate`] finds in the scene with its instances put in. An id that
    /// is in the world already is not looked for.
    pub fn check(world: &World, scene: &SceneDocument) -> Result<(), SceneError> {
        validate(&without_instances(world, scene)?.0)
    }

    /// Makes the spawned entity `child` a child of the spawned entity `parent`, in the
    /// components with entity handles and in those with ids.
    fn link(
        world: &mut World,
        id_map: &EntityIdMap,
        child: Uuid,
        parent: Uuid,
    ) -> Result<(), SceneError> {
        let child_entity = id_map
            .get_entity(child)
            .ok_or(SceneError::EntityNotFound(child))?;
        let parent_entity = id_map
            .get_entity(parent)
            .ok_or(SceneError::EntityNotFound(parent))?;

        // The engine puts the child in the `Children` of the parent.
        world.insert(child_entity, Parent(parent_entity));

        if let Some(mut ids) = world.get_mut::<ChildrenIds>(parent_entity) {
            ids.0.push(child);
        } else {
            world.insert(parent_entity, ChildrenIds(vec![child]));
        }
        Ok(())
    }

    /// Updates an existing entity from entity data.
    ///
    /// This is useful for editor operations where you want to update
    /// an entity without despawning and respawning it. The components are resolved through
    /// the registry, as in [`SceneSpawner::spawn`], and what could not be used is written to
    /// the log as a warning.
    pub fn update_entity(
        world: &mut World,
        entity: Entity,
        entity_data: &EntityData,
    ) -> Result<(), SceneError> {
        let known = world.get_resource::<EntityIdMap>();
        let known = known.cloned().unwrap_or_default();
        let (_, warnings) = with_entities(known, || {
            with_registry(world, |world, registry| {
                world.insert(
                    entity,
                    (
                        Name::new(&entity_data.name),
                        entity_data.transform,
                        ParentId::new(entity_data.parent),
                        Tags::new(&entity_data.tags),
                    ),
                );
                let mut warnings = Vec::new();
                spawn_components(world, entity, entity_data, registry, &mut warnings);
                warnings
            })
        });
        for warning in &warnings {
            log::warn!("{warning}");
        }
        Ok(())
    }
}

/// Spawns the entities of a scene that is checked, of a text scene or of a runtime scene,
/// as one spawn with a new handle. `components` puts the components on one entity.
///
/// The steps are those of [`SceneSpawner::spawn`]: every entity without its components,
/// then the components, so that an [`EntityRef`](crate::EntityRef) can name any entity of
/// the scene, then the parents, in the order of the entities.
pub(crate) fn spawn_entities<E: EntityParts>(
    world: &mut World,
    spawned: &[&E],
    mut components: impl FnMut(&mut World, Entity, &E),
) -> Result<SceneHandle, SceneError> {
    not_in_world(world, spawned)?;
    let mut id_map = EntityIdMap::new();
    let mut scenes = world.remove_resource::<SpawnedScenes>().unwrap_or_default();
    let handle = scenes.new_handle();

    let mut entities = Vec::with_capacity(spawned.len());
    for data in spawned {
        let entity = world.spawn((
            EntityId::from_uuid(data.id()),
            Name::new(data.name()),
            data.transform(),
            ParentId::new(data.parent()),
            ChildrenIds::default(),
            Tags::new(data.tags()),
            InScene(handle),
        ));
        id_map.insert(data.id(), entity);
        entities.push(entity);
    }
    let (id_map, ()) = with_entities(id_map, || {
        for (data, entity) in spawned.iter().zip(&entities) {
            components(world, *entity, data);
        }
    });
    let made = spawned.iter().zip(&entities);
    scenes.insert(
        handle,
        made.map(|(data, entity)| (data.id(), *entity)).collect(),
    );
    world.insert_resource(scenes);

    for data in spawned {
        if let Some(parent) = data.parent() {
            SceneSpawner::link(world, &id_map, data.id(), parent)?;
        }
    }

    let mut ids = world.remove_resource::<EntityIdMap>().unwrap_or_default();
    ids.extend(id_map);
    world.insert_resource(ids);
    Ok(handle)
}

/// The scene with its instances put in, from the sources of the world or, when the world
/// has none, from files. A scene without instances is given back as it is.
fn without_instances<'a>(
    world: &World,
    scene: &'a SceneDocument,
) -> Result<(Cow<'a, SceneDocument>, Vec<SpawnWarning>), SceneError> {
    if !scene.has_instances() {
        return Ok((Cow::Borrowed(scene), Vec::new()));
    }
    let files;
    let sources = match world.get_resource::<SceneSources>() {
        Some(sources) => sources,
        None => {
            files = SceneSources::files();
            &files
        }
    };
    let (scene, warnings) = scene.without_instances_reporting(sources)?;
    Ok((Cow::Owned(scene), warnings))
}

/// Refuses a scene with an id that an entity of the world has (REQ-SCENE-023). An entry of
/// the map whose entity is gone does not count.
fn not_in_world<E: EntityParts>(world: &World, spawned: &[&E]) -> Result<(), SceneError> {
    let Some(ids) = world.get_resource::<EntityIdMap>() else {
        return Ok(());
    };
    let in_world = |entity: &&&E| {
        let known = ids.get_entity(entity.id());
        known.is_some_and(|known| world.contains(known))
    };
    match spawned.iter().find(in_world) {
        Some(entity) => Err(SceneError::IdInWorld {
            entity: entity.id(),
            name: entity.name().to_owned(),
        }),
        None => Ok(()),
    }
}

pub(crate) fn with_registry<R>(
    world: &mut World,
    work: impl FnOnce(&mut World, &ComponentRegistry) -> R,
) -> R {
    if world.contains_resource::<ComponentRegistry>() {
        world.resource_scope(|world, registry: Mut<ComponentRegistry>| work(world, &registry))
    } else {
        work(world, &ComponentRegistry::with_builtins())
    }
}

/// Puts the components of a scene entity onto an entity of the world, by their names in the
/// registry, and adds a warning for each thing that could not be used.
fn spawn_components(
    world: &mut World,
    entity: Entity,
    entity_data: &EntityData,
    registry: &ComponentRegistry,
    warnings: &mut Vec<SpawnWarning>,
) {
    let warning = |component: &str, problem| SpawnWarning {
        entity_id: entity_data.id,
        entity: entity_data.name.clone(),
        component: component.to_string(),
        problem,
    };
    for (name, data) in &entity_data.components {
        if registry.is_setting(name) {
            continue;
        }
        match registry.spawn_reporting(name, world, entity, data.as_json()) {
            Ok(fields) => warnings.extend(
                fields
                    .into_iter()
                    .map(|field| warning(name, SpawnProblem::UnknownField(field))),
            ),
            Err(problem) => warnings.push(warning(name, problem)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ComponentData;

    #[test]
    fn test_entity_id_map() {
        let mut map = EntityIdMap::new();
        let id = Uuid::new_v4();
        let entity = World::new().spawn_empty();

        map.insert(id, entity);
        assert_eq!(map.get_entity(id), Some(entity));
        assert_eq!(map.get_id(entity), Some(id));
        assert_eq!(map.len(), 1);

        map.remove_by_id(id);
        assert!(map.is_empty());
    }

    #[test]
    fn test_spawn_empty_scene() {
        let mut world = World::new();
        let scene = SceneDocument::new("Empty");

        SceneSpawner::spawn(&mut world, &scene).unwrap();
        let id_map = world.resource::<EntityIdMap>().clone();
        assert!(id_map.is_empty());
    }

    #[test]
    fn test_spawn_single_entity() {
        let mut world = World::new();
        let mut scene = SceneDocument::new("Test");
        let entity_id = scene.create_entity("Player");

        SceneSpawner::spawn(&mut world, &scene).unwrap();
        let id_map = world.resource::<EntityIdMap>().clone();

        let entity = id_map.get_entity(entity_id).unwrap();
        let name = world.get::<Name>(entity).unwrap();
        assert_eq!(name.as_str(), "Player");
    }

    #[test]
    fn test_spawn_hierarchy() {
        let mut world = World::new();
        let mut scene = SceneDocument::new("Test");
        let parent_id = scene.create_entity("Parent");
        let child_id = scene.create_child_entity(parent_id, "Child").unwrap();

        SceneSpawner::spawn(&mut world, &scene).unwrap();
        let id_map = world.resource::<EntityIdMap>().clone();

        let child_entity = id_map.get_entity(child_id).unwrap();
        let parent = world.get::<Parent>(child_entity).unwrap();

        let parent_entity = id_map.get_entity(parent_id).unwrap();
        assert_eq!(parent.0, parent_entity);

        let children = world.get::<vibe_core::Children>(parent_entity).unwrap();
        assert_eq!(children.len(), 1);
    }

    fn entity_with(name: &str, component: &str, data: serde_json::Value) -> SceneDocument {
        let mut scene = SceneDocument::new("Test");
        let id = scene.create_entity(name);
        scene
            .get_entity_mut(id)
            .expect("the entity was created")
            .components
            .insert(component.to_string(), ComponentData::from(data));
        scene
    }

    #[test]
    fn req_scene_014_a_material_with_color_is_reported_and_spawned() {
        use vibe_renderer::Material;
        let scene = entity_with(
            "Crate",
            "Material",
            serde_json::json!({ "color": [1.0, 0.0, 0.0, 1.0] }),
        );
        let mut world = World::new();

        let (_, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
        let ids = world.resource::<EntityIdMap>().clone();

        assert_eq!(warnings.len(), 1);
        let warning = &warnings[0];
        assert_eq!(
            (warning.entity.as_str(), warning.component.as_str()),
            ("Crate", "Material")
        );
        assert_eq!(
            warning.problem,
            SpawnProblem::UnknownField("color".to_string())
        );
        assert_eq!(warning.entity_id, scene.entities[0].id);
        let text = warning.to_string();
        assert!(text.contains("Crate") && text.contains("Material") && text.contains("color"));

        let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
        let material = world.get::<Material>(entity).expect("a Material");
        assert_eq!(material.base_color, Material::default().base_color);
    }

    #[test]
    fn req_scene_014_a_mesh_with_path_is_reported_and_spawned() {
        use vibe_renderer::{Mesh, MeshSource, PrimitiveType};
        let scene = entity_with("Robot", "Mesh", serde_json::json!({ "path": "a.glb" }));
        let mut world = World::new();

        let (_, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");
        let ids = world.resource::<EntityIdMap>().clone();

        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].component, "Mesh");
        assert_eq!(
            warnings[0].problem,
            SpawnProblem::UnknownField("path".to_string())
        );
        let entity = ids.get_entity(scene.entities[0].id).expect("spawned");
        let mesh = world.get::<Mesh>(entity).expect("a Mesh");
        assert!(matches!(
            mesh.source,
            MeshSource::Primitive(PrimitiveType::Cube)
        ));
    }

    #[test]
    fn req_scene_014_known_fields_give_no_warning() {
        use crate::SceneBuilderExt;
        let mut scene = SceneDocument::new("Test");
        scene.spawn_cube().build();
        scene.spawn_sphere().build();
        scene.spawn_plane().build();
        scene.spawn_camera().build();
        scene.spawn("Robot").mesh_asset("a.glb").build();
        let mut world = World::new();

        let (_, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

        assert_eq!(warnings, []);
    }

    #[test]
    fn req_scene_014_an_unknown_component_is_not_checked() {
        let scene = entity_with("Door", "Hinge", serde_json::json!({ "angle": 90 }));
        let mut world = World::new();

        let (_, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

        // The name is reported (REQ-SCENE-006); its fields are not looked at.
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].problem, SpawnProblem::UnknownComponent);
    }
}
