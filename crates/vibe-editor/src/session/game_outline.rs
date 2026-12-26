//! What the outline of the selection goes around in the picture of the game in the Viewport
//! (REQ-EDITOR-273, ADR-0130): the meshes of each selected entity and of everything under
//! it, moved with it to where the game draws it.

use std::collections::HashSet;

use glam::{Mat4, Vec3};
use uuid::Uuid;
use vibe_renderer::MeshSource;
use vibe_scene::SceneDocument;

use crate::world_transform::world_matrix;

use super::{EditorSession, Look};

/// How many parents up an entity's selected ancestor is looked for; a circle of parents ends.
const MOST_PARENTS: usize = 256;

impl EditorSession {
    /// For each selected entity that the game draws, the corners of the meshes of it and of
    /// what is under it, in the world of the game: each placed as the scene places it under
    /// the selected entity, which is where the game draws it. Entities that the scene does
    /// not show are left out (REQ-EDITOR-221).
    pub(crate) fn game_outline_points(&mut self) -> Vec<Vec<Vec3>> {
        let Some(document) = self.active_document() else {
            return Vec::new();
        };
        // For each selected entity, the move from where the scene has it to the game's place.
        let roots: Vec<(Uuid, Mat4)> = self
            .selection()
            .iter()
            .filter_map(|&id| {
                let placed = self.game_place(id)?;
                let in_scene = world_matrix(document, id)?;
                Some((id, placed.place * in_scene.inverse()))
            })
            .collect();
        if roots.is_empty() {
            return Vec::new();
        }
        let outlined: HashSet<Uuid> = self.outlined_entities().into_iter().collect();
        let meshes: Vec<(usize, Mat4, MeshSource)> = self
            .visible_entities()
            .into_iter()
            .filter(|entity| outlined.contains(&entity.id))
            .filter_map(|entity| {
                let Look::Mesh(source, _) = entity.look else {
                    return None;
                };
                let root = root_of(document, entity.id, &roots)?;
                Some((root, roots[root].1 * entity.place, source))
            })
            .collect();
        let folder = self.asset_root().clone();
        let mut groups = vec![Vec::new(); roots.len()];
        for (root, place, source) in meshes {
            if let Some(shape) = self.shapes.of(&source, &folder) {
                let points = shape.points().map(|point| place.transform_point3(point));
                groups[root].extend(points);
            }
        }
        groups.retain(|points| !points.is_empty());
        groups
    }
}

/// Which of `roots` is `id` or the nearest of its ancestors.
fn root_of(document: &SceneDocument, id: Uuid, roots: &[(Uuid, Mat4)]) -> Option<usize> {
    let mut current = Some(id);
    for _ in 0..MOST_PARENTS {
        let here = current?;
        if let Some(index) = roots.iter().position(|(root, _)| *root == here) {
            return Some(index);
        }
        current = document.get_entity(here)?.parent;
    }
    None
}
