//! The box around each entity of a scene (REQ-SCENE-033). It is what the build step needs
//! first to load a world in parts: where each entity is, and how large.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::validate::{spawned_entities, validate};
use crate::{ComponentRegistry, EntityData, ModelError, SceneDocument, SceneError, SceneSources};

/// A box with its sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxisBox {
    /// The corner with the smallest coordinates.
    pub min: Vec3,
    /// The corner with the largest coordinates.
    pub max: Vec3,
}

impl AxisBox {
    /// A box with no size at a point.
    #[must_use]
    pub fn at(point: Vec3) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    /// The smallest box that holds the points. `None` when there is no point.
    pub fn around(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = Self::at(points.next()?);
        Some(points.fold(first, |so_far, point| so_far.joined(Self::at(point))))
    }

    /// The smallest box that holds this box and another.
    #[must_use]
    pub fn joined(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// The lengths of the sides of the box.
    #[must_use]
    pub fn size(self) -> Vec3 {
        self.max - self.min
    }

    /// The point in the middle of the box.
    #[must_use]
    pub fn center(self) -> Vec3 {
        self.min + self.size() / 2.0
    }

    /// The smallest box that holds the corners of this box after a transform. For a
    /// transform that turns, it is larger than the box around the turned content.
    #[must_use]
    pub fn transformed(self, transform: &Mat4) -> Self {
        let ends = [self.min, self.max];
        let corner = |number: usize| {
            let (x, y, z) = (number & 1, number >> 1 & 1, number >> 2 & 1);
            let point = Vec3::new(ends[x].x, ends[y].y, ends[z].z);
            Self::at(transform.transform_point3(point))
        };
        (1..8).map(corner).fold(corner(0), Self::joined)
    }
}

/// What a component adds to the box of its entity. A component type says it in its
/// registration, with [`ComponentRegistry::extent`].
#[derive(Clone, Debug, PartialEq)]
pub enum Extent {
    /// A box in the space of the entity. It moves, turns and scales with the entity.
    Local(AxisBox),
    /// A ball around the position of the entity, with a radius in the units of the world.
    /// The scale of the entity does not change it.
    Around(f32),
    /// The box of a model file, in the space of the entity. The build step asks its
    /// [`ModelBoxes`] for it.
    Model(String),
    /// A shape scaled on its own axes before a local rotation and displacement.
    /// The displacement uses signed scale, and the dimensions use absolute scale.
    Placed {
        /// The unscaled bounds of the geometry.
        bounds: PlacedBounds,
        /// Displacement from the entity's pivot.
        position: Vec3,
        /// Orientation relative to the entity.
        rotation: Quat,
    },
}

/// Bounds of placed geometry before the entity transform.
#[derive(Clone, Debug, PartialEq)]
pub enum PlacedBounds {
    /// An axis-aligned local bounding box.
    Box(AxisBox),
    /// An asset file; None takes the name from the entity's Mesh.
    Model {
        /// The explicit model file, or the entity's Mesh when omitted.
        file: Option<String>,
        /// The particular mesh when the shape selects one.
        mesh: Option<ModelMesh>,
    },
}

/// Identifies a mesh within a model asset.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModelMesh {
    /// Index in the model's list of meshes.
    Index(usize),
    /// Mesh name.
    Name(String),
}

type BoxOfModel = dyn Fn(&str) -> Result<AxisBox, String> + Send + Sync;

/// Gives the box of a model file, in the space of the model.
///
/// The scene crate reads no model. A caller that has the reader of assets gives the
/// function; `vibe-engine` has one.
#[derive(Clone)]
pub struct ModelBoxes(Arc<BoxOfModel>, Arc<BoxOfPlacedModel>);

type BoxOfPlacedModel = dyn Fn(&str, Option<&ModelMesh>) -> Result<AxisBox, String> + Send + Sync;

impl ModelBoxes {
    /// Boxes from a function, which gets the path as the component names it. Its error
    /// says why the model cannot be read.
    pub fn new(box_of: impl Fn(&str) -> Result<AxisBox, String> + Send + Sync + 'static) -> Self {
        let box_of: Arc<BoxOfModel> = Arc::new(box_of);
        let whole = box_of.clone();
        Self(box_of, Arc::new(move |file, _| whole(file)))
    }

    /// Supplies a separate reader for the bounds of collider models, including named
    /// meshes that do not have a node.
    pub fn with_placed(
        mut self,
        box_of: impl Fn(&str, Option<&ModelMesh>) -> Result<AxisBox, String> + Send + Sync + 'static,
    ) -> Self {
        self.1 = Arc::new(box_of);
        self
    }
}

impl std::fmt::Debug for ModelBoxes {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("ModelBoxes")
    }
}

/// The model files of one build: each is asked for once.
struct Models<'a> {
    boxes: &'a ModelBoxes,
    known: HashMap<String, AxisBox>,
    placed: HashMap<(String, Option<ModelMesh>), AxisBox>,
    scene: &'a str,
}

impl Models<'_> {
    fn box_of(&mut self, file: &str, entity: &EntityData) -> Result<AxisBox, SceneError> {
        if let Some(known) = self.known.get(file) {
            return Ok(*known);
        }
        let found = (self.boxes.0)(file).map_err(|error| ModelError {
            scene: self.scene.to_owned(),
            entity: entity.id,
            name: entity.name.clone(),
            file: file.to_owned(),
            error,
        });
        let found = found.map_err(|error| SceneError::Model(Box::new(error)))?;
        self.known.insert(file.to_owned(), found);
        Ok(found)
    }

    fn placed_box_of(
        &mut self,
        file: &str,
        mesh: Option<ModelMesh>,
        entity: &EntityData,
    ) -> Result<AxisBox, SceneError> {
        let key = (file.to_owned(), mesh);
        if let Some(known) = self.placed.get(&key) {
            return Ok(*known);
        }
        let found = (self.boxes.1)(file, key.1.as_ref()).map_err(|error| {
            SceneError::Model(Box::new(ModelError {
                scene: self.scene.to_owned(),
                entity: entity.id,
                name: entity.name.clone(),
                file: file.to_owned(),
                error,
            }))
        })?;
        self.placed.insert(key, found);
        Ok(found)
    }
}

/// The boxes of the entities of a scene, in the coordinates of the world, by the id of
/// the entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityBoxes {
    alone: HashMap<Uuid, AxisBox>,
    with_under: HashMap<Uuid, AxisBox>,
}

impl EntityBoxes {
    /// Checks model files named by placed colliders, even in a scene that is not a world.
    /// This does not require the files of unrelated visible meshes.
    pub fn check_placed_models(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
        models: &ModelBoxes,
    ) -> Result<(), SceneError> {
        let whole = scene.without_instances(sources)?;
        let mut models = Models {
            boxes: models,
            known: HashMap::new(),
            placed: HashMap::new(),
            scene: &scene.name,
        };
        let data = spawned_entities(&whole).into_iter().flat_map(|entity| {
            entity
                .components
                .iter()
                .map(move |(name, data)| (entity, name, data))
        });
        for (entity, name, data) in data {
            let Some(Extent::Placed {
                bounds: bounds @ PlacedBounds::Model { .. },
                ..
            }) = registry.extent_of(name, data.as_json())
            else {
                continue;
            };
            placed_bounds(bounds, entity, registry, &mut models)?;
        }
        Ok(())
    }

    /// Computes the box of each entity that is spawned from a text scene.
    ///
    /// The entities of every instance are put in from `sources`, and the scene is checked,
    /// as the spawner does. The transform of an entity and of every entity over it is
    /// applied. A box holds what the components of the entity add to it: each registered
    /// type says that with [`ComponentRegistry::extent`]. An entity whose components add
    /// nothing has a box with no size, at its position. An entity that is not enabled, and
    /// every entity under it, has no box.
    ///
    /// The same scene, sources, registry and model files give the same boxes.
    ///
    /// # Errors
    ///
    /// The errors of the spawner for a scene that is not valid, and [`SceneError::Model`]
    /// for a model file whose box `models` cannot give.
    pub fn of(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
        models: &ModelBoxes,
    ) -> Result<Self, SceneError> {
        Ok(Self::with_scene(scene, sources, registry, models)?.1)
    }

    /// The boxes, as [`EntityBoxes::of`] gives them, and the scene that they are of: the
    /// text scene with the entities of every instance put in.
    pub(crate) fn with_scene(
        scene: &SceneDocument,
        sources: &SceneSources,
        registry: &ComponentRegistry,
        models: &ModelBoxes,
    ) -> Result<(SceneDocument, Self), SceneError> {
        let whole = scene.with_instances_put_in(sources)?.scene;
        validate(&whole)?;
        let spawned = spawned_entities(&whole);
        let by_id: ById = spawned.iter().map(|entity| (entity.id, *entity)).collect();
        let places = places(&spawned, &by_id);
        let mut models = Models {
            boxes: models,
            known: HashMap::new(),
            placed: HashMap::new(),
            scene: &scene.name,
        };
        let mut alone = HashMap::with_capacity(spawned.len());
        for entity in &spawned {
            let place = places.get(&entity.id).copied().unwrap_or(Mat4::IDENTITY);
            let found = box_of(entity, &place, registry, &mut models)?;
            alone.insert(entity.id, found);
        }
        let with_under = with_everything_under(&spawned, &by_id, &alone);
        Ok((whole, Self { alone, with_under }))
    }

    /// The box of an entity alone. `None` for an id that is not spawned from the scene.
    #[must_use]
    pub fn of_entity(&self, id: Uuid) -> Option<AxisBox> {
        self.alone.get(&id).copied()
    }

    /// The smallest box that holds the box of an entity and the box of every entity under
    /// it. `None` for an id that is not spawned from the scene.
    #[must_use]
    pub fn with_everything_under(&self, id: Uuid) -> Option<AxisBox> {
        self.with_under.get(&id).copied()
    }

    /// The number of entities that have a box.
    #[must_use]
    pub fn len(&self) -> usize {
        self.alone.len()
    }

    /// Whether no entity has a box.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.alone.is_empty()
    }
}

type ById<'a> = HashMap<Uuid, &'a EntityData>;

/// The transform of each entity in the world: its own, after those of the entities over
/// it. An entity can be written before or after its parent.
fn places(spawned: &[&EntityData], by_id: &ById) -> HashMap<Uuid, Mat4> {
    let mut places: HashMap<Uuid, Mat4> = HashMap::with_capacity(spawned.len());
    for entity in spawned {
        let (way, mut place) = way_up(entity, by_id, &places);
        for entity in way.into_iter().rev() {
            place *= entity.transform.to_matrix();
            places.insert(entity.id, place);
        }
    }
    places
}

/// The entities from an entity up to the first whose place is known, and that place.
fn way_up<'a>(
    entity: &EntityData,
    by_id: &ById<'a>,
    places: &HashMap<Uuid, Mat4>,
) -> (Vec<&'a EntityData>, Mat4) {
    let (mut way, mut next) = (Vec::new(), Some(entity.id));
    while let Some(over) = next.and_then(|id| by_id.get(&id)) {
        if let Some(known) = places.get(&over.id) {
            return (way, *known);
        }
        way.push(*over);
        next = over.parent;
    }
    (way, Mat4::IDENTITY)
}

/// The box of one entity: what its components add, or its position.
fn box_of(
    entity: &EntityData,
    place: &Mat4,
    registry: &ComponentRegistry,
    models: &mut Models,
) -> Result<AxisBox, SceneError> {
    let position = place.w_axis.truncate();
    let mut found: Option<AxisBox> = None;
    for (name, data) in &entity.components {
        let Some(extent) = registry.extent_of(name, data.as_json()) else {
            continue;
        };
        let part = match extent {
            Extent::Local(local) => local.transformed(place),
            Extent::Around(radius) => ball(position, radius),
            Extent::Model(file) => models.box_of(&file, entity)?.transformed(place),
            Extent::Placed {
                bounds,
                position,
                rotation,
            } => {
                let Some(local) = placed_bounds(bounds, entity, registry, models)? else {
                    continue;
                };
                local.transformed(&placed_matrix(place, position, rotation))
            }
        };
        found = Some(found.map_or(part, |so_far| so_far.joined(part)));
    }
    Ok(found.unwrap_or_else(|| AxisBox::at(position)))
}

/// The box around a ball.
fn ball(center: Vec3, radius: f32) -> AxisBox {
    let reach = Vec3::splat(radius.max(0.0));
    AxisBox {
        min: center - reach,
        max: center + reach,
    }
}

/// For each entity, the box that holds its own box and those of the entities under it.
fn with_everything_under(
    spawned: &[&EntityData],
    by_id: &ById,
    alone: &HashMap<Uuid, AxisBox>,
) -> HashMap<Uuid, AxisBox> {
    let mut whole = alone.clone();
    for entity in spawned {
        let Some(own) = alone.get(&entity.id) else {
            continue;
        };
        let mut next = entity.parent;
        while let Some(over) = next.and_then(|id| by_id.get(&id)) {
            whole
                .entry(over.id)
                .and_modify(|so_far| *so_far = so_far.joined(*own));
            next = over.parent;
        }
    }
    whole
}

fn placed_bounds(
    bounds: PlacedBounds,
    entity: &EntityData,
    registry: &ComponentRegistry,
    models: &mut Models,
) -> Result<Option<AxisBox>, SceneError> {
    let (file, mesh) = match bounds {
        PlacedBounds::Box(local) => return Ok(Some(local)),
        PlacedBounds::Model {
            file: Some(file),
            mesh,
        } => (file, mesh),
        PlacedBounds::Model { file: None, mesh } => {
            let Some(data) = entity.components.get("Mesh") else {
                return Ok(None);
            };
            let Some(Extent::Model(file)) = registry.extent_of("Mesh", data.as_json()) else {
                return Ok(None);
            };
            (file, mesh)
        }
    };
    models.placed_box_of(&file, mesh, entity).map(Some)
}

fn placed_matrix(world: &Mat4, offset: Vec3, turn: Quat) -> Mat4 {
    let (scale, rotation, position) = world.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(
        scale.abs(),
        rotation * turn,
        position + rotation * (scale * offset),
    )
}
