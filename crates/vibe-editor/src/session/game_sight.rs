//! What the editor knows of the picture of the game in the Viewport, so that it can draw its
//! gizmo over it and find what a click hits (REQ-EDITOR-273, ADR-0130): the view of the camera
//! of the frame shown last, where the selected entities are drawn in it, and the answer of
//! the game to a click.

use std::collections::HashMap;

use glam::Mat4;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_engine::editor_channel::{FrameView, Placed, ToGame};
use vibe_renderer::{CameraView, Ray};

use super::{EditorSession, Look};

/// What the session keeps of the picture of the game.
#[derive(Default)]
pub(super) struct GameSight {
    /// What the game said of the frame that the Viewport showed last.
    pub(super) shown: FrameView,
    pub(super) free: super::play_camera::PlayCamera,
    /// The size of that frame, in pixels.
    size: [u32; 2],
    /// The entities that the game was told to watch; `None` before it was told any.
    watched: Option<Vec<Uuid>>,
    /// A click in the picture that waits for the places of the game.
    pick: Option<Pick>,
    /// The places of the game that came for the click.
    places: Option<Vec<(Uuid, Mat4)>>,
}

/// A click in the picture of the game.
#[derive(Debug, Clone, Copy)]
struct Pick {
    /// The ray of the point clicked, from the camera of the frame shown then.
    ray: Ray,
    /// Whether the click adds the entity to the selection or takes it out (Ctrl, or Cmd on
    /// macOS), instead of selecting it alone.
    toggle: bool,
}

impl GameSight {
    /// The Viewport showed a frame of `size` pixels, of which the game said `view`.
    pub(super) fn frame_shown(&mut self, view: FrameView, size: [u32; 2]) {
        self.shown = view;
        self.size = size;
    }

    /// The game is to be told again what to watch: it said hello, and knows nothing yet.
    pub(super) fn forget_watched(&mut self) {
        self.watched = None;
    }

    /// The game said where its entities are, for the click that waits.
    pub(super) fn places_came(&mut self, places: Vec<(Uuid, Mat4)>) {
        if self.pick.is_some() {
            self.places = Some(places);
        }
    }
}

impl EditorSession {
    /// Pixel bounds of the last displayed frame, including games without a scene camera.
    pub(crate) fn game_frame_size(&self) -> Option<[u32; 2]> {
        let size = self.viewport_game.as_ref()?.sight.size;
        (!size.contains(&0)).then_some(size)
    }

    /// The view that drew the displayed frame (including a Play camera), in pixels of
    /// the frame, with the size of the frame in pixels. `None` without a game in the Viewport,
    /// before its first frame, and when neither camera is active.
    #[must_use]
    pub fn game_camera(&self) -> Option<(CameraView, [u32; 2])> {
        let sight = &self.viewport_game.as_ref()?.sight;
        let camera = sight.shown.camera?;
        (!sight.size.contains(&0)).then_some((camera, sight.size))
    }

    /// Where the game draws the entity `id` in the frame that the Viewport shows, when the
    /// entity is selected and the game has it.
    #[must_use]
    pub fn game_place(&self, id: Uuid) -> Option<Placed> {
        let sight = &self.viewport_game.as_ref()?.sight;
        sight
            .shown
            .places
            .iter()
            .find(|placed| placed.id == id)
            .copied()
    }

    /// Where the gizmo of `entity` is: its own transform and the world matrix of its parent.
    /// While the game plays in the Viewport this is where the game draws it, so that the gizmo
    /// is on what the picture shows (REQ-EDITOR-273), and nothing when the game does not say;
    /// during a drag, the transform that the drag gave it, under the parent of the game.
    /// Otherwise it is where the scene has it.
    pub(crate) fn gizmo_place(&self, entity: Uuid) -> Option<(Transform, Mat4)> {
        let document = self.active_document()?;
        let own = document.get_entity(entity)?.transform;
        if !self.game_in_viewport() {
            return Some((own, crate::world_transform::parent_matrix(document, entity)));
        }
        let placed = self.game_place(entity)?;
        if self.is_dragging(entity) {
            return Some((own, placed.parent));
        }
        Some((local_of(&placed), placed.parent))
    }

    /// Selects what a click at `ray` hits in the picture of the game, once the game has said
    /// where its entities are: alone, or with `toggle` added to the selection or taken out of
    /// it (REQ-EDITOR-273). A click that hits nothing clears the selection, unless `toggle`.
    pub fn pick_in_game(&mut self, ray: Ray, toggle: bool) {
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        game.sight.pick = Some(Pick { ray, toggle });
        game.sight.places = None;
        game.send(&ToGame::AskPlaces);
    }

    /// Whether a click in the picture of the game waits for the game's answer.
    #[must_use]
    pub fn game_pick_waits(&self) -> bool {
        let game = self.viewport_game.as_ref();
        game.is_some_and(|game| game.sight.pick.is_some())
    }

    /// After the messages of the game: tells it to watch the selection when it changed, and
    /// finishes a click whose places came.
    pub(super) fn follow_game_sight(&mut self) {
        let selection = self.selection().to_vec();
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        if game.sight.watched.as_ref() != Some(&selection) {
            game.send(&ToGame::Watch(selection.clone()));
            game.sight.watched = Some(selection);
        }
        let Some(places) = game.sight.places.take() else {
            return;
        };
        if let Some(pick) = game.sight.pick.take() {
            self.finish_pick(pick, places);
        }
    }

    /// Selects what `pick` hits of the entities at the places of the game.
    fn finish_pick(&mut self, pick: Pick, places: Vec<(Uuid, Mat4)>) {
        let hit = self.hit_in_game(&pick.ray, places);
        match (hit, pick.toggle) {
            (Some(entity), true) => self.toggle_selection(entity),
            (Some(entity), false) => self.set_selection(vec![entity]),
            (None, true) => {}
            (None, false) => self.set_selection(Vec::new()),
        }
    }

    /// The nearest entity whose mesh `ray` meets, of those that a click can select and that
    /// the game draws, each at the place where the game draws it.
    fn hit_in_game(&mut self, ray: &Ray, places: Vec<(Uuid, Mat4)>) -> Option<Uuid> {
        let places: HashMap<Uuid, Mat4> = places.into_iter().collect();
        let mut entities = self.pickable_entities();
        entities.retain_mut(|entity| match places.get(&entity.id) {
            Some(place) => {
                entity.place = *place;
                matches!(entity.look, Look::Mesh(..))
            }
            None => false,
        });
        let hits = entities.iter().rev().filter_map(|entity| {
            let distance = self.hit_mesh(ray, entity)?;
            Some((distance, entity.id))
        });
        // The first of equal distances is the later entity, as in the editor's picture.
        let hits: Vec<_> = hits.collect();
        hits.into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }
}

/// The own transform of an entity that the game draws at `placed`, relative to its parent.
fn local_of(placed: &Placed) -> Transform {
    let local = placed.parent.inverse() * placed.place;
    let (scale, rotation, position) = local.to_scale_rotation_translation();
    Transform {
        position,
        rotation,
        scale,
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;

    #[test]
    fn req_editor_273_the_own_transform_is_the_place_under_the_parent() {
        let parent = Mat4::from_translation(Vec3::new(1.0, 2.0, 0.0))
            * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let own = Transform {
            position: Vec3::new(0.0, 0.5, 2.0),
            rotation: Quat::from_rotation_x(0.3),
            scale: Vec3::new(2.0, 2.0, 2.0),
        };
        let placed = Placed {
            id: Uuid::from_u128(1),
            place: parent * own.to_matrix(),
            parent,
        };
        let found = local_of(&placed);
        assert!(found.position.distance(own.position) < 1e-5);
        assert!(found.rotation.angle_between(own.rotation) < 1e-4);
        assert!(found.scale.distance(own.scale) < 1e-5);
    }
}
