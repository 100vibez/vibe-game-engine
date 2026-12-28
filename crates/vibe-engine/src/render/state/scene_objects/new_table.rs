//! What a new table of objects is made of.

use std::ops::Range;

use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{DrawObject, InLevels, Leveled, ObjectTable, SurfaceKind};
use vibe_renderer::{GpuMesh, Material, ModelUniformPbr};

use super::super::{ray_snapshot::RasterPiece, RenderState};
use crate::render::extraction::ExtractedSceneData;
use crate::render::model::ModelLevels;
use crate::render::textures::MaterialTextures;

/// How a surface is drawn that has a material of the scene.
pub(super) fn surface_kind(material: &Material) -> SurfaceKind {
    if material.alpha_cutoff.is_some() {
        SurfaceKind::Masked
    } else if material.base_color.w < 1.0 {
        SurfaceKind::Transparent
    } else {
        SurfaceKind::Opaque
    }
}

/// A mesh with one material, as part of an entity.
pub(super) struct Piece<'a> {
    pub entity: Entity,
    pub piece: u32,
    pub mesh: GpuMesh,
    pub material: &'a Material,
    /// The textures that the material shows.
    pub textures: MaterialTextures,
    pub kind: SurfaceKind,
    pub glass: [f32; 2],
    pub double_sided: bool,
}

/// The contents of a new table.
#[derive(Default)]
pub(super) struct NewTable {
    pub rows: Vec<ModelUniformPbr>,
    pub objects: Vec<DrawObject>,
    pub traced: Vec<TraceObject>,
    pub rays: Vec<RasterPiece>,
    /// The entities with levels of detail.
    pub leveled: Vec<Leveled>,
    /// The levels of detail of the entity that is being added.
    pub levels: Option<ModelLevels>,
}

impl NewTable {
    /// The levels of detail that a mesh of the entity is a part of.
    pub fn in_levels(&self, piece: &Piece<'_>) -> Option<InLevels> {
        let levels = self.levels.as_ref()?.of_mesh(piece.piece as usize);
        let thing = self.leveled.len() as u32;
        Some(InLevels { thing, levels })
    }

    /// Ends an entity, whose rows are there.
    pub fn end_thing(&mut self, entity: Entity, rows: &[(u32, Range<usize>)]) {
        let levels = self.levels.take();
        if let (Some(levels), Some(first), Some(last)) = (levels, rows.first(), rows.last()) {
            let rows = first.0..last.0 + 1;
            self.leveled.push(levels.thing(entity, rows));
        }
    }

    /// The numbers of rows, objects and traced objects.
    pub fn size(&self) -> [usize; 4] {
        [
            self.rows.len(),
            self.objects.len(),
            self.traced.len(),
            self.rays.len(),
        ]
    }

    /// Takes away what was added since the table had this size.
    pub fn shrink_to(&mut self, [rows, objects, traced, rays]: [usize; 4]) {
        self.rows.truncate(rows);
        self.objects.truncate(objects);
        self.traced.truncate(traced);
        self.rays.truncate(rays);
    }
}

impl RenderState {
    /// The levels of detail of a model whose copies are there.
    pub(super) fn levels_of(&self, model: Option<AssetId>) -> Option<ModelLevels> {
        self.models.get(&model?)?.levels().cloned()
    }

    /// Chooses the levels of detail that the camera sees in a frame, `seconds` after the one
    /// before.
    pub(in crate::render::state) fn choose_levels(
        &self,
        table: &mut ObjectTable,
        scene: &ExtractedSceneData,
        seconds: f32,
    ) {
        let camera = &scene.camera;
        let camera = (&camera.view, &camera.projection, camera.position);
        let settings = self.settings.config.mesh_levels;
        table.choose_levels(&self.context.queue, camera, settings, seconds);
    }
}
