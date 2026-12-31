//! The levels of detail of a model, as the table of objects needs them (REQ-RND-155).

use std::ops::Range;
use std::sync::Arc;

use glam::Vec3;
use vibe_assets::Model;
use vibe_core::ecs::Entity;
use vibe_renderer::objects::{Bounds, Leveled};

use crate::render::mesh_cache::MergedMesh;

/// Which meshes of a model belong to which level, and when the levels change.
#[derive(Clone)]
pub(in crate::render) struct ModelLevels {
    /// Of each mesh of the model.
    meshes: Arc<[Range<usize>]>,
    /// The finest level that has a mesh.
    pub finest: usize,
    /// The ball around it.
    ball: Bounds,
    sizes: Arc<[f32]>,
    /// See [`Leveled::has_objects`].
    has_mesh: Arc<[bool]>,
}

impl ModelLevels {
    /// The levels of a model whose meshes are `merged`. `None` for one that is always drawn as
    /// it is.
    pub(super) fn of<'a>(
        scene: &Model,
        merged: impl Iterator<Item = (Range<usize>, &'a MergedMesh)>,
    ) -> Option<Self> {
        let sizes = scene.changes_of_level();
        if sizes.is_empty() {
            return None;
        }
        let merged: Vec<_> = merged.collect();
        let finest = merged.iter().map(|(levels, _)| levels.start).min()?;
        let meshes = merged.iter().filter(|(levels, _)| levels.contains(&finest));
        let points = meshes.flat_map(|(_, mesh)| &mesh.data.vertices);
        let ball = Bounds::around(points.map(|vertex| Vec3::from(vertex.position)));
        let meshes: Arc<[_]> = merged.into_iter().map(|(levels, _)| levels).collect();
        // A name may stand for a level without a mesh, as the last one of many trees.
        let has_mesh = |level| meshes.iter().any(|levels| levels.contains(&level));
        Some(Self {
            finest,
            ball,
            has_mesh: (0..scene.level_count()).map(has_mesh).collect(),
            meshes,
            sizes: sizes.into(),
        })
    }

    /// The levels that a mesh of the model belongs to.
    pub fn of_mesh(&self, mesh: usize) -> Range<usize> {
        self.meshes[mesh].clone()
    }

    /// The model as a thing of the table, with its rows and objects there.
    pub fn thing(&self, entity: Entity, rows: Range<u32>, objects: Range<usize>) -> Leveled {
        Leveled {
            entity,
            rows,
            objects,
            local: self.ball,
            sizes: Arc::clone(&self.sizes),
            has_objects: Arc::clone(&self.has_mesh),
        }
    }
}
