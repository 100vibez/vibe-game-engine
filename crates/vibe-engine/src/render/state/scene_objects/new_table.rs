//! What a new table of objects is made of.

use std::ops::Range;
use std::sync::Arc;

use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{
    CameraLists, DrawObject, InLevels, Leveled, ObjectTable, SurfaceKind,
};
use vibe_renderer::{
    DebugVisualization, GpuMesh, GroundGroup, Material, ModelUniformPbr, Surface, Transparent,
    WaterBody, WaterReflection,
};

use super::super::{
    ray_snapshot::{RasterPiece, RasterRays},
    RenderState,
};
use super::level_water::{Sheet, WaterInMesh};
use crate::render::extraction::{CameraData, RenderableEntity};
use crate::render::model::{ModelLevels, ModelPart, Thin};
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
    /// The entity that it is a part of: also whether the scene lets it be seen and cast a
    /// shadow (the mesh says the same for its part of a model, REQ-RND-157), and what its
    /// colours are multiplied by (REQ-RND-172).
    pub of: &'a RenderableEntity,
    pub piece: u32,
    pub mesh: GpuMesh,
    pub material: &'a Material,
    /// The textures that the material shows.
    pub textures: MaterialTextures,
    pub kind: SurfaceKind,
    pub water: WaterInMesh,
    pub glass: [f32; 2],
    pub thin: Thin,
    pub double_sided: bool,
    /// The layers of ground of the material, if it has any (REQ-RND-167).
    pub ground: Option<GroundGroup>,
}

impl<'a> Piece<'a> {
    /// A part of a model, with the material of its file.
    pub fn of_part(
        of: &'a RenderableEntity,
        (index, part): (usize, &'a ModelPart),
        water: WaterInMesh,
    ) -> Self {
        let ground = part.ground.as_ref();
        Self {
            of,
            piece: index as u32,
            mesh: part.mesh.clone(),
            material: &part.material,
            textures: part.textures,
            kind: part.kind,
            water,
            glass: part.glass,
            thin: part.thin,
            double_sided: part.double_sided,
            ground: ground.map(|ground| Arc::clone(&ground.group)),
        }
    }

    /// Whether the scene and the model let it cast a shadow.
    pub fn casts_shadows(&self) -> bool {
        self.of.shadow.casts() && self.mesh.cast_shadows
    }

    /// Whether the scene and the model let the views show it.
    pub fn is_seen(&self) -> bool {
        self.of.shadow.is_seen() && self.mesh.seen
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
    /// The level water of the entity that is being added.
    pub sheet: Sheet,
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

    /// Adds what light meets of a piece whose row this is: bounced light, and the rays of the
    /// shadow of a lamp. Neither meets what is seen through, nor water over its bed.
    pub(super) fn add_solid_part(&mut self, new: &mut NewTable, piece: &Piece<'_>, row: u32) {
        // Bounced light does not meet what is not seen, and the rays of a lamp do not meet what
        // casts no shadow (REQ-RND-157).
        let proxy = piece.is_seen().then(|| self.solid_proxy(piece));
        if let Some(mesh) = proxy.flatten() {
            new.traced.push(TraceObject {
                mesh,
                row,
                size: piece.mesh.radius(),
                albedo: self.average_albedo(piece.material, piece.textures[0]) * piece.of.tint,
                emissive: self.average_emission(piece.material, piece.textures[3]),
                cover: self.cover(piece),
            });
        }
        if !piece.casts_shadows() || !RasterRays::wants(&self.context, &self.settings.config) {
            return;
        }
        let Some(mesh) = self.solid_mesh(piece) else {
            return;
        };
        let coverage = piece.textures[0]
            .filter(|_| piece.material.base_color_texture.is_some())
            .and_then(|id| self.textures.raster_coverage(id));
        new.rays.push(RasterPiece {
            entity: piece.of.entity,
            piece: piece.piece,
            row,
            mesh,
            material: piece.material.clone(),
            coverage,
        });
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
        let mirrors = config.water_reflection != WaterReflection::SkyAndProbes;
        let mirror = mirrors.then(|| config.render_size(self.dimensions()));
        let lists = table.camera_lists(queue, (view, &camera.projection), eye, water, mirror);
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
