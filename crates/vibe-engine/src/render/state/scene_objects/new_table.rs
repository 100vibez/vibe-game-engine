//! What a new table of objects is made of.

use std::ops::Range;

use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;
use vibe_renderer::objects::{
    CameraLists, DrawObject, InLevels, Leveled, ObjectTable, PlacedObject, PlacedTile, SurfaceKind,
};
use vibe_renderer::{
    DebugVisualization, GpuMesh, Material, MeshShadow, ModelUniformPbr, Surface, Transparent,
};

use super::super::{ray_snapshot::RasterPiece, RenderState};
use super::places::Placing;
use crate::render::extraction::CameraData;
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
    /// The tiles of the meshes that stand at many places, and their objects.
    pub tiles: Vec<PlacedTile>,
    pub placed: Vec<PlacedObject>,
    /// The places of the entity that is being added, if its mesh stands at many.
    pub placing: Option<Placing>,
    /// The most rows that one view names of the tiles.
    in_tiles: u64,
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
        if let Some(placing) = self.placing.take() {
            let first = self.tiles.len();
            let lists = (&mut self.tiles, &mut self.placed);
            placing.finish(entity, levels.as_ref(), lists);
            let new = self.tiles[first..].iter();
            self.in_tiles += new.map(|tile| tile.listed(&self.placed)).sum::<u64>();
            return;
        }
        if let (Some(levels), Some(first), Some(last)) = (levels, rows.first(), rows.last()) {
            let objects = first.1.start..last.1.end;
            let rows = first.0..last.0 + 1;
            self.leveled.push(levels.thing(entity, rows, objects));
        }
    }

    /// The numbers of rows, objects, traced objects, pieces for rays, tiles and their objects.
    pub fn size(&self) -> [usize; 6] {
        [
            self.rows.len(),
            self.objects.len(),
            self.traced.len(),
            self.rays.len(),
            self.tiles.len(),
            self.placed.len(),
        ]
    }

    /// The most rows that one view names of the table: every object, and the places of the
    /// tiles as [`PlacedTile::listed`] counts them.
    pub fn listed(&self) -> u64 {
        self.objects.len() as u64 + self.in_tiles
    }

    /// Takes away what was added since the table had this size.
    pub fn shrink_to(&mut self, [rows, objects, traced, rays, tiles, placed]: [usize; 6]) {
        self.tiles.truncate(tiles);
        self.placed.truncate(placed);
        let left = self.tiles.iter();
        self.in_tiles = left.map(|tile| tile.listed(&self.placed)).sum();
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
        (camera, water): (&CameraData, Option<Entity>),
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
            (levels, water),
            seconds,
        );
        table.choose_places((&camera.projection, eye), config.places);
        let lists = table.camera_lists(queue, (view, &camera.projection), eye);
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
