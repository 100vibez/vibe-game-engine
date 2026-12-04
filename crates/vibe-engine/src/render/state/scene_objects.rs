//! Keeps the renderer's table of objects equal to the entities of the world.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use bevy_ecs::entity::Entity;
use glam::{Mat4, Vec3};
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{DrawObject, SurfaceKind};
use vibe_renderer::{GpuMesh, Material, MeshSource, ModelUniformPbr};

use super::RenderState;
use crate::render::extraction::RenderableEntity;
use crate::render::model::{load_model_parts, ModelPart};

/// An entity whose objects are in the table.
pub(super) struct KnownEntity {
    entity: Entity,
    material: Option<Arc<Material>>,
    mesh: Arc<MeshSource>,
    transform: Mat4,
    /// One row for each material, and the objects that use it.
    rows: Vec<(u32, Range<usize>)>,
}

impl KnownEntity {
    /// Whether only the place of an entity can be different from what is known.
    fn is_same(&self, other: &RenderableEntity) -> bool {
        let same_material = match (&self.material, &other.material) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.entity == other.entity && same_material && Arc::ptr_eq(&self.mesh, &other.mesh)
    }
}

/// How a surface is drawn that has a material of the scene.
fn surface_kind(material: &Material) -> SurfaceKind {
    if material.alpha_cutoff.is_some() {
        SurfaceKind::Masked
    } else if material.base_color.w < 1.0 {
        SurfaceKind::Transparent
    } else {
        SurfaceKind::Opaque
    }
}

/// How an entity was in the last frame.
#[derive(Clone, Copy)]
struct Former {
    transform: Mat4,
    moving: bool,
}

/// A mesh with one material, as part of an entity.
struct Piece<'a> {
    mesh: GpuMesh,
    material: &'a Material,
    kind: SurfaceKind,
    double_sided: bool,
}

/// The contents of a new table.
#[derive(Default)]
struct NewTable {
    rows: Vec<ModelUniformPbr>,
    objects: Vec<DrawObject>,
    traced: Vec<TraceObject>,
}

impl RenderState {
    /// Brings the table of objects up to date.
    pub(super) fn update_objects(&mut self, entities: &[RenderableEntity]) {
        let same = self.known_entities.len() == entities.len()
            && self
                .known_entities
                .iter()
                .zip(entities)
                .all(|(known, entity)| known.is_same(entity));
        if !same {
            self.replace_objects(entities);
            return;
        }
        let mut moves = Vec::new();
        for (known, entity) in self.known_entities.iter_mut().zip(entities) {
            if known.transform != entity.transform {
                known.transform = entity.transform;
                let rows = known.rows.iter();
                moves.extend(rows.map(|(row, objects)| (*row, objects.clone(), entity.transform)));
            }
        }
        let mut table = self.objects.write().expect("object table lock poisoned");
        table.move_objects(&self.context.queue, moves.into_iter());
    }

    fn replace_objects(&mut self, entities: &[RenderableEntity]) {
        let former = self.former_entities();
        let mut new = NewTable::default();
        let mut known = Vec::with_capacity(entities.len());
        for entity in entities {
            let mut rows = Vec::new();
            let before = former.get(&entity.entity).copied().unwrap_or(Former {
                transform: entity.transform,
                moving: false,
            });
            let places = (before, entity.transform);
            match (&entity.material, entity.mesh.as_ref()) {
                (Some(material), source) => {
                    if let Some(mesh) = self.mesh_cache.get(&self.context.device, source) {
                        let piece = Piece {
                            mesh,
                            material,
                            kind: surface_kind(material),
                            double_sided: false,
                        };
                        rows.push(self.add_piece(&mut new, places, piece));
                    }
                }
                (None, MeshSource::Asset(path)) => {
                    for part in self.model_parts(path).iter() {
                        let piece = Piece {
                            mesh: part.mesh.clone(),
                            material: &part.material,
                            kind: part.kind,
                            double_sided: part.double_sided,
                        };
                        rows.push(self.add_piece(&mut new, places, piece));
                    }
                }
                (None, MeshSource::Primitive(_)) => {}
            }
            known.push(KnownEntity {
                entity: entity.entity,
                material: entity.material.clone(),
                mesh: Arc::clone(&entity.mesh),
                transform: entity.transform,
                rows,
            });
        }
        self.known_entities = known;
        let mut table = self.objects.write().expect("object table lock poisoned");
        table.replace(&self.context.device, new.rows, new.objects, new.traced);
    }

    /// Where the known entities were, and whether they moved lately.
    fn former_entities(&self) -> HashMap<Entity, Former> {
        let table = self.objects.read().expect("object table lock poisoned");
        let moves = |known: &KnownEntity| {
            let mut objects = known.rows.iter().flat_map(|(_, objects)| objects.clone());
            objects.any(|index| table.objects()[index].moving)
        };
        let former = self.known_entities.iter().map(|known| {
            let former = Former {
                transform: known.transform,
                moving: moves(known),
            };
            (known.entity, former)
        });
        former.collect()
    }

    /// Adds a row and its objects, and returns where they are.
    fn add_piece(
        &mut self,
        new: &mut NewTable,
        (before, transform): (Former, Mat4),
        piece: Piece<'_>,
    ) -> (u32, Range<usize>) {
        let row = new.rows.len() as u32;
        let mut values = ModelUniformPbr::from_material(before.transform, piece.material);
        values.move_to(transform);
        new.rows.push(values);
        let moving = before.moving || before.transform != transform;
        let material = self.get_or_create_material_bind_group(piece.material);
        let first = new.objects.len();
        if piece.kind != SurfaceKind::Transparent {
            new.traced.push(TraceObject {
                mesh: Arc::clone(&piece.mesh.proxy),
                row,
                size: piece.mesh.radius(),
                albedo: self.average_albedo(piece.material),
                emissive: piece.material.emissive * piece.material.emissive_intensity,
            });
        }
        let chunks = piece.mesh.chunks.iter();
        new.objects.extend(chunks.map(|chunk| DrawObject {
            vertex_buffer: Arc::clone(&piece.mesh.vertex_buffer),
            index_buffer: Arc::clone(&piece.mesh.index_buffer),
            indices: chunk.indices.clone(),
            material: material.clone(),
            kind: piece.kind,
            double_sided: piece.double_sided,
            row,
            local: chunk.bounds,
            bounds: chunk.bounds.transformed(&transform),
            moving,
        }));
        (row, first..new.objects.len())
    }

    /// The colour of a surface from far away.
    fn average_albedo(&self, material: &Material) -> Vec3 {
        let texture = material.base_color_texture.as_ref();
        let average = texture.and_then(|path| self.average_colors.get(path));
        material.base_color.truncate() * average.copied().unwrap_or(Vec3::ONE)
    }

    /// Returns the parts of a model, which are loaded on first use. A model
    /// that cannot be loaded has no parts, and is reported once.
    fn model_parts(&mut self, path: &str) -> Arc<[ModelPart]> {
        if let Some(parts) = self.model_cache.get(path) {
            return Arc::clone(parts);
        }
        let (device, queue) = (&self.context.device, &self.context.queue);
        let parts: Arc<[ModelPart]> = match load_model_parts(
            device,
            queue,
            path,
            &mut self.texture_cache,
            &mut self.average_colors,
        ) {
            Ok(parts) => parts.into(),
            Err(err) => {
                log::error!("Failed to load model '{path}': {err}");
                Arc::new([])
            }
        };
        self.model_cache
            .insert(path.to_string(), Arc::clone(&parts));
        parts
    }
}
