//! Keeps the renderer's table of objects equal to the entities of the world.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{DrawObject, SurfaceKind};
use vibe_renderer::{GpuMesh, Material, MeshSource, ModelUniformPbr, TextureFlags};

use super::{
    ray_snapshot::{RasterPiece, RasterRays},
    RenderState,
};
use crate::asset_loading::{Named, Stores};
use crate::render::asset_paths::TextureIds;
use crate::render::extraction::RenderableEntity;
use crate::render::lamp_body::LampBodies;
use crate::render::mesh_parts::Edges;
use crate::render::model::{self, Model, ModelPart};
use crate::render::textures::{of_files, with_contents, TextureId};

use new_table::{surface_kind, NewTable, Piece};

/// The colour in which an editor shows what only casts a shadow (REQ-RND-157).
const SHADOW_ONLY_COLOR: [f32; 3] = [0.1, 0.45, 1.0];

/// Makes the row of a piece that only casts a shadow the row of that one colour, which only
/// an editor shows, and gives the flags of the maps that are still read. The piece sends
/// out the colour and reflects none of its own: no map, also none of its normals, no
/// emission, no metal, no coat and no light through its material changes it. The holes of
/// the material stay, by its alpha and its base map.
fn in_one_colour(values: &mut ModelUniformPbr, flags: u32) -> u32 {
    values.base_color[..3].fill(0.0);
    // No metal, rough, and the emission at its full strength.
    values.metallic_roughness[..3].copy_from_slice(&[0.0, 1.0, 1.0]);
    values.set_coat(0.0, 0.0);
    // Nothing shines through it.
    let [red, green, blue] = SHADOW_ONLY_COLOR;
    values.emissive_color = [red, green, blue, 0.0];
    // A thin sheet keeps the light that it passes where the colour now is (REQ-RND-154): it
    // is not a thin one while it is shown so.
    let others = TextureFlags::HAS_METALLIC_ROUGHNESS
        | TextureFlags::HAS_NORMAL
        | TextureFlags::NORMAL_HAS_SIGN
        | TextureFlags::HAS_EMISSIVE
        | TextureFlags::HAS_OCCLUSION
        | TextureFlags::HAS_CLEAR_COAT
        | TextureFlags::IS_THIN
        | TextureFlags::THROUGH_HAS_COLOUR
        | TextureFlags::THROUGH_HAS_SHARE;
    flags & !others
}

/// An entity whose objects are in the table.
pub(super) struct KnownEntity {
    entity: Entity,
    material: Option<Arc<Material>>,
    textures: TextureIds,
    mesh: Arc<MeshSource>,
    model: Option<AssetId>,
    transform: Mat4,
    /// Of a primitive shape: what decides into how many parts its triangles are divided,
    /// and into how many they are (REQ-RND-120).
    divided: Option<(Edges, u32)>,
    /// The box around what glows of it, before its transform, if something does.
    glow: Option<(Vec3, Vec3)>,
    /// One row for each material, and the objects that use it.
    rows: Vec<(u32, Range<usize>)>,
}

/// What the table was made from.
#[derive(Default)]
pub(super) struct KnownEntities {
    entities: Vec<KnownEntity>,
    /// Those of which nothing is in the table, because there is no room or no memory for them.
    left_out: Vec<Entity>,
    /// The lamps whose bulb or glass is among the entities.
    lamp_bodies: LampBodies,
    /// Whether a material with a clear coat has been in the table.
    pub(super) coated: bool,
    /// Whether a thin material, which passes light, has been in the table.
    pub(super) thin: bool,
    /// The most rows that the table may have, if it is fewer than the GPU allows.
    room: Option<usize>,
}

impl KnownEntity {
    /// Whether only the place of an entity can be different from what is known. A scale
    /// that divides the triangles of its shape otherwise is more than another place.
    fn is_same(&self, other: &RenderableEntity) -> bool {
        let same_material = match (&self.material, &other.material) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let same_assets = self.textures == other.textures && self.model == other.model;
        let same_mesh = Arc::ptr_eq(&self.mesh, &other.mesh);
        let same_parts = self
            .divided
            .is_none_or(|(edges, parts)| edges.parts(other.transform) == parts);
        self.entity == other.entity && same_material && same_mesh && same_assets && same_parts
    }
}

/// How an entity was in the last frame.
#[derive(Clone, Copy)]
struct Former {
    transform: Mat4,
    moving: bool,
}

impl RenderState {
    /// Brings the table of objects up to date. `stores` has the models and the pictures that
    /// the copies of the renderer are made from. The table is made again when the entities
    /// changed, and when an asset or a copy that it waited for is there.
    fn update_objects(&mut self, entities: &[RenderableEntity], stores: Stores<'_>) {
        if self.objects_changed(entities, stores) {
            self.copies.begin_table();
            self.replace_objects(entities, stores);
            return;
        }
        let mut moves = Vec::new();
        for (known, entity) in self.known.entities.iter_mut().zip(entities) {
            if known.transform != entity.transform {
                known.transform = entity.transform;
                let rows = known.rows.iter();
                moves.extend(rows.map(|(row, objects)| (*row, objects.clone(), entity.transform)));
            }
        }
        let mut table = self.objects.write().expect("object table lock poisoned");
        table.move_objects(&self.context.queue, moves.into_iter());
    }

    /// Whether the table has to be made again: an entity is not as it is known, or an asset
    /// or a copy that the table waited for is there.
    fn objects_changed(&self, entities: &[RenderableEntity], stores: Stores<'_>) -> bool {
        let same = self.known.entities.len() == entities.len()
            && self
                .known
                .entities
                .iter()
                .zip(entities)
                .all(|(known, entity)| known.is_same(entity));
        !same
            || self.copies.waits.is_over(stores)
            || self.rays.attempted != RasterRays::wants(&self.context, &self.settings.config)
    }

    fn replace_objects(&mut self, entities: &[RenderableEntity], stores: Stores<'_>) {
        let former = self.former_entities();
        let mut new = NewTable::default();
        let mut known = Vec::with_capacity(entities.len());
        let (room, mut left_out) = (self.room(), Vec::new());
        for entity in entities {
            let before = former.get(&entity.entity).copied().unwrap_or(Former {
                transform: entity.transform,
                moving: false,
            });
            let size = new.size();
            let leveled = new.leveled.len();
            let mut rows = self.add_entity(&mut new, (before, entity.transform), entity, stores);
            let divided = match entity.mesh.as_ref() {
                MeshSource::Primitive(shape) => self.mesh_cache.parts(shape, entity.transform),
                MeshSource::Asset(_) => None,
            };
            if new.rows.len() > room {
                new.shrink_to(size);
                new.leveled.truncate(leveled);
                rows.clear();
                left_out.push(entity.entity);
            } else if rows.is_empty() && self.has_broken_model(entity) {
                left_out.push(entity.entity);
            }
            let traced = new.traced.get(size[2]..).unwrap_or_default();
            known.push(KnownEntity {
                glow: glow_bodies::box_of_glow(traced),
                entity: entity.entity,
                material: entity.material.clone(),
                textures: entity.textures,
                mesh: Arc::clone(&entity.mesh),
                model: entity.model,
                transform: entity.transform,
                divided,
                rows,
            });
        }
        self.known.entities = known;
        self.note_left_out(left_out);
        self.rays
            .replace(&self.context, &self.settings.config, new.rays, &new.rows);
        let mut table = self.objects.write().expect("object table lock poisoned");
        table.replace(&self.context.device, new.rows, new.objects, new.traced);
        table.set_leveled(new.leveled);
    }

    /// Adds the rows and objects of an entity, and returns where they are.
    ///
    /// An entity with a `Material` draws its meshes with it. A model without one is drawn
    /// with the materials of its file.
    fn add_entity(
        &mut self,
        new: &mut NewTable,
        places: (Former, Mat4),
        entity: &RenderableEntity,
        stores: Stores<'_>,
    ) -> Vec<(u32, Range<usize>)> {
        let mut rows = Vec::new();
        match (&entity.material, entity.mesh.as_ref(), entity.model) {
            (Some(material), source, model) => {
                let textures = of_files(entity.textures);
                let meshes = self.meshes_of(source, model, places.1, stores);
                new.levels = self.levels_of(model);
                for (part_index, mesh) in meshes.iter().enumerate() {
                    let piece = Piece {
                        entity: entity.entity,
                        piece: part_index as u32,
                        mesh: mesh.clone(),
                        material,
                        textures,
                        kind: surface_kind(material),
                        glass: [0.0; 2],
                        thin: model::Thin::default(),
                        double_sided: false,
                        shadow: entity.shadow,
                    };
                    rows.push(self.add_piece(new, places, piece, stores));
                }
            }
            (None, MeshSource::Asset(file), Some(model)) => {
                let parts = self.model_parts(model, file, stores);
                new.levels = self.levels_of(Some(model));
                for (part_index, part) in parts.iter().enumerate() {
                    let piece = Piece {
                        entity: entity.entity,
                        piece: part_index as u32,
                        mesh: part.mesh.clone(),
                        material: &part.material,
                        textures: part.textures,
                        kind: part.kind,
                        glass: part.glass,
                        thin: part.thin,
                        double_sided: part.double_sided,
                        shadow: entity.shadow,
                    };
                    rows.push(self.add_piece(new, places, piece, stores));
                }
            }
            (None, _, _) => {}
        }
        new.end_thing(entity.entity, &rows);
        rows
    }

    /// Where the known entities were, and whether they moved lately.
    fn former_entities(&self) -> HashMap<Entity, Former> {
        let table = self.objects.read().expect("object table lock poisoned");
        let moves = |known: &KnownEntity| {
            let mut objects = known.rows.iter().flat_map(|(_, objects)| objects.clone());
            objects.any(|index| table.objects()[index].moving)
        };
        let former = self.known.entities.iter().map(|known| {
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
        stores: Stores<'_>,
    ) -> (u32, Range<usize>) {
        let row = new.rows.len() as u32;
        let (values, material) = self.row_and_textures((before, transform), &piece, stores);
        self.known.coated |= values.has_coat();
        self.known.thin |= values.is_thin();
        new.rows.push(values);
        let moving = before.moving || before.transform != transform;
        let hides_repeats = self.hides_repeats(&piece);
        let first = new.objects.len();
        let in_levels = new.in_levels(&piece);
        let is_finest = in_levels.as_ref().is_none_or(|part| part.is_finest);
        // Bounced light does not meet what is not seen (REQ-RND-157).
        if piece.kind != SurfaceKind::Transparent && is_finest && piece.is_seen() {
            new.traced.push(TraceObject {
                mesh: Arc::clone(&piece.mesh.proxy),
                row,
                size: piece.mesh.radius(),
                albedo: self.average_albedo(piece.material, piece.textures[0]),
                emissive: self.average_emission(piece.material, piece.textures[3]),
                cover: self.cover(&piece),
            });
        }
        if is_finest {
            self.add_ray_piece(new, &piece, row);
        }
        let second = piece.mesh.second_coordinates.as_ref();
        let second = second.map(|second| Arc::clone(&second.buffer));
        let chunks = piece.mesh.chunks.iter();
        new.objects.extend(chunks.map(|chunk| DrawObject {
            entity: piece.entity,
            vertex_buffer: Arc::clone(&piece.mesh.vertex_buffer),
            second_coordinates: second.clone(),
            index_buffer: Arc::clone(&piece.mesh.index_buffer),
            indices: chunk.indices.clone(),
            material: material.clone(),
            kind: piece.kind,
            double_sided: piece.double_sided,
            seen: piece.is_seen(),
            cast_shadows: piece.casts_shadows(),
            hides_repeats,
            row,
            local: chunk.bounds,
            bounds: chunk.bounds.transformed(&transform),
            moving,
            in_levels: in_levels.clone(),
        }));
        (row, first..new.objects.len())
    }

    /// The row of a piece, and its textures bound for the passes that draw it. The row says
    /// what the bound normal map holds, because the map decides it and not the material: a map
    /// of floats holds directions with a sign (REQ-ASSET-031, criterion 8). The table is made
    /// again when a texture arrives or is made again, and the row with it.
    fn row_and_textures(
        &mut self,
        (before, transform): (Former, Mat4),
        piece: &Piece<'_>,
        stores: Stores<'_>,
    ) -> (ModelUniformPbr, Option<Arc<wgpu::BindGroup>>) {
        let bound = self.get_or_create_material_bind_group(piece.material, &piece.textures, stores);
        let mut values = ModelUniformPbr::from_material(before.transform, piece.material);
        values.emissive_color[3] = piece.glass[0];
        values.set_pane(piece.glass[1] > 0.0);
        values.set_light_through(piece.thin.share, piece.thin.picture);
        values.move_to(transform);
        values.set_look(self.looks.row_of(piece.material.look.as_deref()));
        let mut flags = values.texture_params[0] as u32;
        if bound.as_ref().is_some_and(|bound| bound.normal_has_sign) {
            flags |= TextureFlags::NORMAL_HAS_SIGN;
        }
        if matches!(piece.textures[4], Some(TextureId::Coat(..))) {
            flags |= TextureFlags::HAS_CLEAR_COAT;
        }
        // A surface that hides the repeats of its maps reads them all at the first coordinate.
        if !self.hides_repeats(piece) {
            flags |= piece.mesh.second_maps();
        }
        if !piece.is_seen() {
            flags = in_one_colour(&mut values, flags);
        }
        values.set_texture_flags(flags);
        (values, bound.map(|bound| bound.group))
    }

    /// Adds what rays hit of a piece, if there are rays. They are those of the shadow of a
    /// lamp, so what casts no shadow is not among them (REQ-RND-157).
    fn add_ray_piece(&self, new: &mut NewTable, piece: &Piece<'_>, row: u32) {
        if piece.kind == SurfaceKind::Transparent
            || !piece.casts_shadows()
            || !RasterRays::wants(&self.context, &self.settings.config)
        {
            return;
        }
        let coverage = piece.textures[0]
            .filter(|_| piece.material.base_color_texture.is_some())
            .and_then(|id| self.textures.raster_coverage(id));
        new.rays.push(RasterPiece {
            entity: piece.entity,
            piece: piece.piece,
            row,
            mesh: piece.mesh.clone(),
            material: piece.material.clone(),
            coverage,
        });
    }

    /// Whether a surface is drawn with its repeats hidden (REQ-RND-085). While one of its
    /// textures is on its way it is not; the table is made again when that one is there.
    fn hides_repeats(&self, piece: &Piece<'_>) -> bool {
        let mut textures = with_contents(&piece.textures);
        piece.material.hide_repeats
            && piece.kind == SurfaceKind::Opaque
            && piece.textures.iter().any(Option::is_some)
            && textures.all(|(id, content)| {
                id.is_none_or(|id| self.textures.repeats_smoothly(id, content))
            })
    }

    /// The colour of a surface from far away. `texture` is its colour texture.
    fn average_albedo(&self, material: &Material, texture: Option<TextureId>) -> Vec3 {
        let average = texture.and_then(|texture| self.textures.average_color(texture));
        material.base_color.truncate() * average.unwrap_or(Vec3::ONE)
    }

    /// The part of the light that a surface holds back: with a mask, the part of its texture
    /// that is drawn (REQ-RND-156). It is that of the whole picture, also where a mesh shows only a
    /// piece of it.
    fn cover(&self, piece: &Piece<'_>) -> f32 {
        let cutoff = piece.material.alpha_cutoff.unwrap_or_default();
        if piece.kind != SurfaceKind::Masked || cutoff <= 0.0 {
            return 1.0;
        }
        let alpha = piece.material.base_color.w;
        match piece.textures[0].and_then(|texture| self.textures.mask_shares(texture)) {
            Some(shares) => shares.drawn(alpha, cutoff),
            None => f32::from(alpha >= cutoff),
        }
    }

    /// The light that a material gives off, on average over its emissive texture, for the
    /// rays of indirect light (REQ-RND-059). Only the glowing texels of a lamp give light,
    /// not the whole of its material.
    fn average_emission(&self, material: &Material, texture: Option<TextureId>) -> Vec3 {
        let average = texture.and_then(|texture| self.textures.average_color(texture));
        material.emissive * material.emissive_intensity * average.unwrap_or(Vec3::ONE)
    }

    /// The meshes that an entity with a `Material` draws. It does not show the textures of
    /// the file of a model, so they are not asked for.
    /// The triangles of a primitive shape are divided by its scale in `transform`.
    fn meshes_of(
        &mut self,
        source: &MeshSource,
        model: Option<AssetId>,
        transform: Mat4,
        stores: Stores<'_>,
    ) -> Arc<[GpuMesh]> {
        match (source, model) {
            (MeshSource::Primitive(primitive), _) => {
                let device = &self.context.device;
                Arc::new([self.mesh_cache.primitive(device, primitive, transform)])
            }
            (MeshSource::Asset(file), Some(id)) => match self.model(id, file, stores) {
                Some(model) => model.meshes(),
                None => Arc::new([]),
            },
            (MeshSource::Asset(_), None) => Arc::new([]),
        }
    }

    /// Returns the parts of a model. A model that is not loaded, or whose copies are not
    /// made yet, has no parts.
    fn model_parts(&mut self, id: AssetId, file: &str, stores: Stores<'_>) -> Arc<[ModelPart]> {
        if self.model(id, file, stores).is_none() {
            return Arc::new([]);
        }
        match self.models.get_mut(&id) {
            Some(model) => model.parts(stores, &mut self.textures, &mut self.copies),
            None => Arc::new([]),
        }
    }

    /// The copies of a model. Threads make them from the model in the store when it is first
    /// used, and until then the model has none. A model that failed never has any. When the
    /// store has other data than the copies were made from, the copies of that data are
    /// asked for, and these are drawn until those are there (REQ-ASSET-030).
    fn model(&mut self, id: AssetId, file: &str, stores: Stores<'_>) -> Option<&Model> {
        self.advance_model(id, stores);
        let copies = &self.copies;
        let is_coming = copies.models.contains(&id) || copies.next_models.contains_key(&id);
        let is_wanted = !self.models.contains_key(&id) || copies.stale_models.contains(&id);
        match stores.shared_model(id) {
            Some(scene) if is_wanted && !is_coming => {
                let device = &self.context.device;
                model::request(&mut self.copies, device, (id, file), scene);
                self.copies.waits.for_copy();
            }
            Some(_) if is_coming => self.copies.waits.for_copy(),
            None if stores.is_waiting(Named::Model(id)) => {
                self.copies.waits.for_asset(Named::Model(id));
            }
            _ => {}
        }
        self.models.get(&id)
    }
}

mod copies;
mod depth;
mod freeing;
mod glow_bodies;
mod left_out;
#[cfg(test)]
mod level_tests;
#[cfg(test)]
mod memory_tests;
mod new_table;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod ray_tests;
#[cfg(test)]
mod reload_tests;
#[cfg(test)]
mod second_coordinates_tests;
#[cfg(test)]
mod tests;
