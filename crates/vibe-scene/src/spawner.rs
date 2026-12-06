//! Scene spawning into ECS world.

use crate::validate::{spawned_entities, validate};
use crate::{
    ComponentRegistry, EntityData, SceneDocument, SceneError, SpawnProblem, SpawnWarning, Tags,
};
use std::collections::HashMap;
use uuid::Uuid;
use vibe_core::ecs::{Entity, EntityWorldMut, Mut, World};
use vibe_core::{Children, ChildrenIds, EntityId, GlobalTransform, Name, Parent, ParentId};

/// Maps persistent entity IDs to runtime ECS entities.
#[derive(Default, Debug)]
pub struct EntityIdMap {
    /// Maps persistent UUIDs to runtime Entity handles.
    id_to_entity: HashMap<Uuid, Entity>,
    /// Maps runtime Entity handles to persistent UUIDs.
    entity_to_id: HashMap<Entity, Uuid>,
}
vibe_core::resource!(EntityIdMap);

impl EntityIdMap {
    /// Creates a new empty entity ID map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a mapping between a UUID and an Entity.
    pub fn insert(&mut self, id: Uuid, entity: Entity) {
        self.id_to_entity.insert(id, entity);
        self.entity_to_id.insert(entity, id);
    }

    /// Gets the Entity for a UUID.
    #[must_use]
    pub fn get_entity(&self, id: Uuid) -> Option<Entity> {
        self.id_to_entity.get(&id).copied()
    }

    /// Gets the UUID for an Entity.
    #[must_use]
    pub fn get_id(&self, entity: Entity) -> Option<Uuid> {
        self.entity_to_id.get(&entity).copied()
    }

    /// Removes a mapping by UUID.
    pub fn remove_by_id(&mut self, id: Uuid) -> Option<Entity> {
        if let Some(entity) = self.id_to_entity.remove(&id) {
            self.entity_to_id.remove(&entity);
            Some(entity)
        } else {
            None
        }
    }

    /// Removes a mapping by Entity.
    pub fn remove_by_entity(&mut self, entity: Entity) -> Option<Uuid> {
        if let Some(id) = self.entity_to_id.remove(&entity) {
            self.id_to_entity.remove(&id);
            Some(id)
        } else {
            None
        }
    }

    /// Clears all mappings.
    pub fn clear(&mut self) {
        self.id_to_entity.clear();
        self.entity_to_id.clear();
    }

    /// Returns the number of mappings.
    #[must_use]
    pub fn len(&self) -> usize {
        self.id_to_entity.len()
    }

    /// Returns true if there are no mappings.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.id_to_entity.is_empty()
    }
}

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
    /// Returns an `EntityIdMap` that maps the persistent UUIDs to runtime Entity handles.
    /// What the spawner could not use is written to the log as a warning; use
    /// [`SceneSpawner::spawn_reporting`] to get these warnings as values.
    pub fn spawn(world: &mut World, scene: &SceneDocument) -> Result<EntityIdMap, SceneError> {
        let (id_map, warnings) = Self::spawn_reporting(world, scene)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        Ok(id_map)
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
    ) -> Result<(EntityIdMap, Vec<SpawnWarning>), SceneError> {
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
    ) -> Result<(EntityIdMap, Vec<SpawnWarning>), SceneError> {
        validate(scene)?;
        let spawned = spawned_entities(scene);
        let mut warnings = Vec::new();
        let mut id_map = EntityIdMap::new();

        // First pass: spawn the entities without hierarchy
        for entity_data in &spawned {
            let mut entity = world.spawn((
                EntityId::from_uuid(entity_data.id),
                Name::new(&entity_data.name),
                entity_data.transform,
                GlobalTransform::default(),
                ParentId::new(entity_data.parent),
                ChildrenIds::default(),
                Tags::new(&entity_data.tags),
            ));
            spawn_components(&mut entity, entity_data, registry, &mut warnings);
            id_map.insert(entity_data.id, entity.id());
        }

        // Second pass: set up parent-child relationships, in the order of the document
        for entity_data in &spawned {
            if let Some(parent) = entity_data.parent {
                Self::link(world, &id_map, entity_data.id, parent)?;
            }
        }

        Ok((id_map, warnings))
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

        world.entity_mut(child_entity).insert(Parent(parent_entity));

        let mut parent_mut = world.entity_mut(parent_entity);
        if let Some(mut children) = parent_mut.get_mut::<Children>() {
            children.push(child_entity);
        } else {
            parent_mut.insert(Children(vec![child_entity]));
        }
        if let Some(mut ids) = parent_mut.get_mut::<ChildrenIds>() {
            ids.0.push(child);
        } else {
            parent_mut.insert(ChildrenIds(vec![child]));
        }
        Ok(())
    }

    /// Despawns all entities that were spawned from a scene.
    pub fn despawn(world: &mut World, id_map: &EntityIdMap) {
        for entity in id_map.id_to_entity.values() {
            if world.get_entity(*entity).is_ok() {
                world.despawn(*entity);
            }
        }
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
        let warnings = with_registry(world, |world, registry| {
            let mut entity_mut = world.entity_mut(entity);
            entity_mut.insert((
                Name::new(&entity_data.name),
                entity_data.transform,
                ParentId::new(entity_data.parent),
                Tags::new(&entity_data.tags),
            ));
            let mut warnings = Vec::new();
            spawn_components(&mut entity_mut, entity_data, registry, &mut warnings);
            warnings
        });
        for warning in &warnings {
            log::warn!("{warning}");
        }
        Ok(())
    }
}

/// Runs `work` with the registry of the world, or with the built-in one when the world has
/// none.
fn with_registry<R>(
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
    entity: &mut EntityWorldMut,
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
        match registry.spawn_reporting(name, entity, data.as_json()) {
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
        let entity = Entity::from_raw(1);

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

        let id_map = SceneSpawner::spawn(&mut world, &scene).unwrap();
        assert!(id_map.is_empty());
    }

    #[test]
    fn test_spawn_single_entity() {
        let mut world = World::new();
        let mut scene = SceneDocument::new("Test");
        let entity_id = scene.create_entity("Player");

        let id_map = SceneSpawner::spawn(&mut world, &scene).unwrap();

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

        let id_map = SceneSpawner::spawn(&mut world, &scene).unwrap();

        let child_entity = id_map.get_entity(child_id).unwrap();
        let parent = world.get::<Parent>(child_entity).unwrap();

        let parent_entity = id_map.get_entity(parent_id).unwrap();
        assert_eq!(parent.0, parent_entity);

        let children = world.get::<Children>(parent_entity).unwrap();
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

        let (ids, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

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

        let (ids, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &scene).expect("the scene spawns");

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
