//! Scene spawning into ECS world.

use crate::fields::{unknown_fields, SpawnWarning};
use crate::validate::{spawned_entities, validate};
use crate::{ComponentData, EntityData, SceneDocument, SceneError, Tags};
use bevy_ecs::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;
use vibe_core::{Children, ChildrenIds, EntityId, GlobalTransform, Name, Parent, ParentId};

/// Maps persistent entity IDs to runtime ECS entities.
#[derive(Resource, Default, Debug)]
pub struct EntityIdMap {
    /// Maps persistent UUIDs to runtime Entity handles.
    id_to_entity: HashMap<Uuid, Entity>,
    /// Maps runtime Entity handles to persistent UUIDs.
    entity_to_id: HashMap<Entity, Uuid>,
}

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
pub struct SceneSpawner;

impl SceneSpawner {
    /// Spawns the entities of a scene document into the world.
    ///
    /// The whole document is checked first: an id that is used twice, a parent that is not
    /// in the scene or an entity that is its own ancestor is an error, and nothing is
    /// spawned. An entity that is not enabled is left out, with all its descendants.
    ///
    /// Returns an `EntityIdMap` that maps the persistent UUIDs to runtime Entity handles.
    /// Each field that a component does not have is written to the log as a warning; use
    /// [`SceneSpawner::spawn_reporting`] to get these warnings as values.
    pub fn spawn(world: &mut World, scene: &SceneDocument) -> Result<EntityIdMap, SceneError> {
        let (id_map, warnings) = Self::spawn_reporting(world, scene)?;
        for warning in &warnings {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        Ok(id_map)
    }

    /// Spawns all entities from a scene document into the world, as [`SceneSpawner::spawn`]
    /// does, and returns what was found wrong in the data of the components.
    ///
    /// A field that a known component does not have gives a [`SpawnWarning`]. The component
    /// is still spawned from its other fields. Nothing is written to the log for these.
    pub fn spawn_reporting(
        world: &mut World,
        scene: &SceneDocument,
    ) -> Result<(EntityIdMap, Vec<SpawnWarning>), SceneError> {
        validate(scene)?;
        let spawned = spawned_entities(scene);
        let mut warnings = Vec::new();
        let mut id_map = EntityIdMap::new();

        // First pass: spawn the entities without hierarchy
        for entity_data in &spawned {
            let entity = Self::spawn_entity_data(world, entity_data, &mut warnings);
            id_map.insert(entity_data.id, entity);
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

    /// Spawns a single entity from entity data.
    fn spawn_entity_data(
        world: &mut World,
        entity_data: &EntityData,
        warnings: &mut Vec<SpawnWarning>,
    ) -> Entity {
        let mut entity_commands = world.spawn((
            EntityId::from_uuid(entity_data.id),
            Name::new(&entity_data.name),
            entity_data.transform,
            GlobalTransform::default(),
            ParentId::new(entity_data.parent),
            ChildrenIds::default(),
            Tags::new(&entity_data.tags),
        ));

        // Spawn built-in components based on component data
        Self::spawn_components(&mut entity_commands, entity_data, warnings);

        entity_commands.id()
    }

    /// Spawns the components of `entity_data` that the spawner knows onto an entity.
    fn spawn_components(
        entity: &mut EntityWorldMut,
        entity_data: &EntityData,
        warnings: &mut Vec<SpawnWarning>,
    ) {
        use vibe_renderer::{
            Camera, DirectionalLight, Material, Mesh, PointLight, Skybox, SpotLight,
        };

        for (name, data) in &entity_data.components {
            let mut found = ComponentSpawn {
                entity_data,
                name,
                data,
                warnings,
            };
            match name.as_str() {
                "Camera" => found.insert::<Camera>(entity),
                "Material" => found.insert::<Material>(entity),
                "Mesh" => found.insert::<Mesh>(entity),
                "DirectionalLight" => found.insert::<DirectionalLight>(entity),
                "PointLight" => found.insert::<PointLight>(entity),
                "SpotLight" => found.insert::<SpotLight>(entity),
                "Skybox" => found.insert::<Skybox>(entity),
                // Resources, not components: the game loader reads them from the scene.
                "AmbientLight" | "FogSettings" => {}
                _ => log::debug!("Unknown component type: {name}"),
            }
        }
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
    /// an entity without despawning and respawning it.
    pub fn update_entity(
        world: &mut World,
        entity: Entity,
        entity_data: &EntityData,
    ) -> Result<(), SceneError> {
        let mut entity_mut = world.entity_mut(entity);

        // Update basic components
        entity_mut.insert((
            Name::new(&entity_data.name),
            entity_data.transform,
            ParentId::new(entity_data.parent),
            Tags::new(&entity_data.tags),
        ));

        // Update other components
        let mut warnings = Vec::new();
        Self::spawn_components(&mut entity_mut, entity_data, &mut warnings);
        for warning in &warnings {
            log::warn!("{warning}");
        }

        Ok(())
    }
}

/// One component of an entity in a scene, on its way into the world.
struct ComponentSpawn<'a> {
    entity_data: &'a EntityData,
    name: &'a str,
    data: &'a ComponentData,
    warnings: &'a mut Vec<SpawnWarning>,
}

impl ComponentSpawn<'_> {
    /// Reads the data as a `T` and inserts it. Data of the wrong type is written to the log
    /// and the component is left out. A field that `T` does not have becomes a warning.
    fn insert<T: Component + for<'de> Deserialize<'de>>(&mut self, entity: &mut EntityWorldMut) {
        match self.data.to_value::<T>() {
            Ok(component) => {
                entity.insert(component);
            }
            Err(e) => {
                log::warn!("Failed to deserialize {} component: {e:?}", self.name);
                return;
            }
        }
        for field in unknown_fields::<T>(self.data) {
            self.warnings.push(SpawnWarning {
                entity_id: self.entity_data.id,
                entity: self.entity_data.name.clone(),
                component: self.name.to_string(),
                field,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            (
                warning.entity.as_str(),
                warning.component.as_str(),
                warning.field.as_str()
            ),
            ("Crate", "Material", "color")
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
        assert_eq!(warnings[0].field, "path");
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

        assert_eq!(warnings, []);
    }
}
