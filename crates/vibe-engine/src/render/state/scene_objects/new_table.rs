//! What a new table of objects is made of.

use std::ops::Range;

use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{
    CameraLists, DrawObject, InLevels, Leveled, ObjectTable, SurfaceKind,
};
use vibe_renderer::{
    DebugVisualization, GpuMesh, Material, MeshShadow, ModelUniformPbr, Surface, Transparent,
    WaterBody,
};

use super::super::{ray_snapshot::RasterPiece, RenderState};
use crate::render::extraction::{CameraData, RenderableEntity};
use crate::render::model::{ModelLevels, Thin};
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

/// The kind of a mesh of `entity`, which is `kind` for its material. Through a flat sheet of
/// water with a bed the bed is seen, so the sheet is in no depth, and the bed gets the light of
/// the sun (REQ-RND-163). A side wall of the same entity stays solid.
pub(super) fn kind_over_bed(
    entity: &RenderableEntity,
    mesh: &GpuMesh,
    kind: SurfaceKind,
) -> SurfaceKind {
    let mut bounds = mesh
        .chunks
        .iter()
        .map(|chunk| chunk.bounds.transformed(&entity.transform));
    let is_flat = entity.over_bed && bounds.all(|bounds| bounds.half_size.y <= 0.0001);
    if is_flat && kind == SurfaceKind::Opaque {
        SurfaceKind::Transparent
    } else {
        kind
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
    pub thin: Thin,
    pub double_sided: bool,
    /// Whether the scene lets the entity be seen and cast a shadow. The mesh says the same
    /// for its part of a model (REQ-RND-157).
    pub shadow: MeshShadow,
}

impl Piece<'_> {
    /// Whether the scene and the model let it cast a shadow.
    pub fn casts_shadows(&self) -> bool {
        self.shadow.casts() && self.mesh.cast_shadows
    }

    /// Whether the scene and the model let the views show it.
    pub fn is_seen(&self) -> bool {
        self.shadow.is_seen() && self.mesh.seen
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
    /// The levels of detail of the entity that is being added.
    pub levels: Option<ModelLevels>,
}

impl NewTable {
    /// The levels of detail that a mesh of the entity is a part of.
    pub fn in_levels(&self, piece: &Piece<'_>) -> Option<InLevels> {
        let all = self.levels.as_ref()?;
        let levels = all.of_mesh(piece.piece as usize);
        let thing = self.leveled.len() as u32;
        let is_finest = levels.contains(&all.finest);
        Some(InLevels {
            thing,
            levels,
            is_finest,
        })
    }

    /// Ends an entity, whose rows are there.
    pub fn end_thing(&mut self, entity: Entity, rows: &[(u32, Range<usize>)]) {
        let levels = self.levels.take();
        if let (Some(levels), Some(first), Some(last)) = (levels, rows.first(), rows.last()) {
            let objects = first.1.start..last.1.end;
            let rows = first.0..last.0 + 1;
            self.leveled.push(levels.thing(entity, rows, objects));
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

    /// What the camera sees in a frame, `seconds` after the one before, with the levels of
    /// detail that it chooses. The surface of `water` changes at once, since its pass draws over
    /// what the camera sees of it.
    pub(in crate::render::state) fn camera_lists(
        &self,
        table: &mut ObjectTable,
        (camera, water): (&CameraData, Option<&WaterBody>),
        seconds: f32,
    ) -> CameraLists {
        let config = &self.settings.config;
        // The views of materials have shaders of their own, which know nothing of a change-over.
        let shows_materials = config.debug.mode.is_some_and(DebugVisualization::material);
        let levels = if shows_materials {
            config.mesh_levels.at_once()
        } else {
            config.mesh_levels
        };
        let queue = &self.context.queue;
        table.show_shadow_only(config.debug.shadow_only_shown);
        // The projection may have the small shift of temporal smoothing, which moves no size.
        let (view, eye) = (&camera.view, camera.position);
        table.choose_levels(
            queue,
            (view, &camera.projection, eye),
            (levels, water.map(|water| water.entity)),
            seconds,
        );
        // The views of the frame show the water as an ordinary surface.
        let water = water.filter(|_| config.debug.mode.is_none());
        let lists = table.camera_lists(queue, (view, &camera.projection), eye, water);
        let transparent = config.transparent != Transparent::None;
        table.count_camera(&lists, config.surface != Surface::None, transparent);
        lists
    }

    /// Whether a level of detail gives way to another.
    pub(in crate::render) fn changes_levels(&self) -> bool {
        let table = self.objects.read().expect("object table lock poisoned");
        table.changes_levels()
    }
}
