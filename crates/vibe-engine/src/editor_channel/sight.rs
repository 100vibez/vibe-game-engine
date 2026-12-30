//! What a game in the editor's Viewport says of its frames, so that the editor can draw its
//! tools over them: the view of the camera that drew a frame and where the entities that the
//! editor watches are drawn, and on request where every entity of the scene with a mesh or a
//! sprite is (REQ-CORE-027, ADR-0130).

use glam::Mat4;
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::Parent;
use vibe_renderer::{Mesh, Sprite};
use vibe_scene::EntityIdMap;

use super::{FrameView, Placed};
use crate::render::{drawn_matrix, picture_view};

/// The view of the frame that the game drew last, and where the entities of `watched` that
/// the world has are drawn in it. Called after the frame is drawn, before any system moves
/// the camera.
pub(crate) fn frame_view(world: &mut World, watched: &[Uuid]) -> FrameView {
    let request = world.resource::<super::PlayInEditor>().camera;
    let camera = picture_view(world, request.editor);
    let places = match world.get_resource::<EntityIdMap>() {
        Some(ids) => watched
            .iter()
            .filter_map(|&id| Some((id, ids.get_entity(id)?)))
            .filter(|(_, entity)| world.contains(*entity))
            .map(|(id, entity)| placed(world, id, entity))
            .collect(),
        None => Vec::new(),
    };
    FrameView {
        camera_serial: request.serial,
        editor_camera: request.editor.is_some(),
        camera,
        places,
    }
}

/// Where every entity of the scenes of the world that has a sprite, or a mesh that is seen, is
/// drawn in the last frame, by its id. A mesh that only casts a shadow is drawn nowhere
/// (REQ-RND-157), so the editor is told no place for it and a click goes through it.
pub(super) fn all_places(world: &World) -> Vec<(Uuid, Mat4)> {
    let Some(ids) = world.get_resource::<EntityIdMap>() else {
        return Vec::new();
    };
    let drawn = |entity: Entity| {
        let mesh = world.get::<Mesh>(entity);
        mesh.is_some_and(|mesh| mesh.shadow.is_seen()) || world.get::<Sprite>(entity).is_some()
    };
    let mut places: Vec<_> = ids
        .iter()
        .filter(|(_, entity)| world.contains(*entity) && drawn(*entity))
        .map(|(id, entity)| (id, drawn_matrix(world, entity)))
        .collect();
    // The same order for the same world, whatever the order of the map.
    places.sort_by_key(|(id, _)| *id);
    places
}

/// Where `entity`, of the id `id`, and its parent are drawn.
fn placed(world: &World, id: Uuid, entity: Entity) -> Placed {
    let parent = world.get::<Parent>(entity);
    Placed {
        id,
        place: drawn_matrix(world, entity),
        parent: parent.map_or(Mat4::IDENTITY, |parent| drawn_matrix(world, parent.0)),
    }
}
