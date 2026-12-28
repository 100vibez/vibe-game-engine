//! What a new table of objects is made of.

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
    /// The levels of detail that it is a part of, if the entity has any.
    pub levels: Option<InLevels>,
}

impl Piece<'_> {
    /// Whether it is a part of the finest level of detail, which the light around it sees.
    pub fn is_finest(&self) -> bool {
        let levels = self.levels.as_ref();
        levels.is_none_or(|part| part.levels.contains(&0))
    }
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
}

impl NewTable {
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

/// The levels of detail of a mesh of the thing with the number `thing`.
pub(super) fn in_levels(levels: &Option<ModelLevels>, thing: u32, mesh: usize) -> Option<InLevels> {
    let levels = levels.as_ref()?.of_mesh(mesh);
    Some(InLevels { thing, levels })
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
