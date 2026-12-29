//! What the editor knows of the picture of the game in the Viewport, so that it can draw its
//! gizmo over it and find what a click hits (REQ-EDITOR-273, ADR-0130): the view of the camera
//! of the frame shown last, where the selected entities are drawn in it, and the answer of
//! the game to a click.

use std::collections::HashMap;

use super::{Alignment, NoticeLevel};
use glam::{Mat4, Vec3};
use std::path::PathBuf;
use std::time::{Duration, Instant};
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
    // AskPlaces has one ordered answer per request. Preserve the ordinal even
    // when an operation is cancelled, so its reply cannot satisfy a later one.
    sent: u64,
    received: u64,
    drop_model: Option<DropModel>,
    drop_places: Option<Vec<(Uuid, Mat4)>>,
    /// A click in the picture that waits for the places of the game.
    pick: Option<Pick>,
    /// The places of the game that came for the click.
    places: Option<Vec<(Uuid, Mat4)>>,
}

/// A click in the picture of the game.
#[derive(Debug, Clone, Copy)]
struct Pick {
    request: u64,
    /// The ray of the point clicked, from the camera of the frame shown then.
    ray: Ray,
    /// Whether the click adds the entity to the selection or takes it out (Ctrl, or Cmd on
    /// macOS), instead of selecting it alone.
    toggle: bool,
}

struct DropModel {
    request: u64,
    path: PathBuf,
    ray: Ray,
    eye: Vec3,
    alignment: Alignment,
    tab: u64,
    since: Instant,
}

const DROP_TIMEOUT: Duration = Duration::from_secs(2);

impl GameSight {
    fn request(&mut self) -> u64 {
        self.sent += 1;
        self.sent
    }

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
        if self.received == self.sent {
            return;
        }
        self.received += 1;
        if self
            .drop_model
            .as_ref()
            .is_some_and(|d| d.request == self.received && d.since.elapsed() < DROP_TIMEOUT)
        {
            self.drop_places = Some(places);
        } else if self.pick.is_some_and(|p| p.request == self.received) {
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
        if !game.try_send(&ToGame::AskPlaces) {
            return;
        }
        let request = game.sight.request();
        game.sight.pick = Some(Pick {
            request,
            ray,
            toggle,
        });
        game.sight.places = None;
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
        self.finish_drop();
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

    pub(crate) fn drop_in_game(&mut self, path: PathBuf, view: Option<(Ray, Vec3)>) {
        self.cancel_drop("another drop replaced it");
        if self.game_has_input() {
            self.notify(NoticeLevel::Warn, "Cannot drop a model: the game has input");
            return;
        }
        let Some((ray, eye)) = view else {
            self.notify(NoticeLevel::Warn, "Cannot drop a model: no game camera");
            return;
        };
        if self.refused_edit("add a model") {
            return;
        }
        let Some(tab) = self.active_tab_id() else {
            return;
        };
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        if !game.try_send(&ToGame::AskPlaces) {
            self.notify(NoticeLevel::Warn, "Cannot drop a model: game disconnected");
            return;
        }
        let request = game.sight.request();
        game.sight.drop_model = Some(DropModel {
            request,
            path,
            ray,
            eye,
            alignment: self.alignment,
            tab,
            since: Instant::now(),
        });
    }

    pub(super) fn cancel_drop(&mut self, reason: &str) {
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        if game.sight.drop_model.take().is_some() {
            game.sight.drop_places = None;
            self.notify(NoticeLevel::Warn, format!("Model drop cancelled: {reason}"));
        }
    }

    fn finish_drop(&mut self) {
        let tab = self.active_tab_id();
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        let sight = &mut game.sight;
        let Some(pending) = &sight.drop_model else {
            return;
        };
        if tab != Some(pending.tab) {
            self.cancel_drop("the active scene changed");
            return;
        }
        if sight.drop_places.is_none() && pending.since.elapsed() >= DROP_TIMEOUT {
            self.cancel_drop("no answer from the game within 2 seconds");
            return;
        }
        let Some(places) = sight.drop_places.take() else {
            return;
        };
        let Some(drop) = sight.drop_model.take() else {
            return;
        };
        let positions = places.into_iter().collect();
        self.drop_model(
            &drop.path,
            &drop.ray,
            drop.eye,
            drop.alignment,
            Some(&positions),
        );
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
    use tempfile::TempDir;
    use vibe_renderer::{Mesh, MeshShadow, Sprite};
    use vibe_scene::ComponentData;

    use super::*;
    use crate::session::{NewEntity, PlayState};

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

    /// A scene of two cubes on the Z axis, of which the one in front only casts a shadow:
    /// the session, and the ids of the cube in front and of the one behind.
    fn one_that_only_casts_before_a_cube(dir: &TempDir) -> (EditorSession, [Uuid; 2]) {
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
        session.new_scene();
        assert!(session.create(NewEntity::Cube) && session.create(NewEntity::Cube));
        let document = session.active_document_mut().expect("a scene");
        let [front, back] = &mut document.entities[..] else {
            panic!("two cubes");
        };
        front.transform.position = Vec3::new(0.0, 0.0, 2.0);
        let mesh = Mesh {
            shadow: MeshShadow::Only,
            ..Mesh::cube()
        };
        let mesh = ComponentData(serde_json::to_value(mesh).expect("a mesh"));
        front.components.insert("Mesh".to_owned(), mesh);
        let ids = [front.id, back.id];
        session.set_selection(Vec::new());
        (session, ids)
    }

    /// What a click along `ray` selects in the picture that the editor draws: a mesh by its
    /// triangles, a sprite anywhere in its rectangle and at the depth of its entity.
    fn nearest(session: &mut EditorSession, ray: &Ray) -> Option<Uuid> {
        let entities = session.pickable_entities();
        let hits = entities.iter().filter_map(|entity| {
            let depth = (entity.place.w_axis.truncate() - ray.origin).dot(ray.direction);
            let distance = match entity.look {
                Look::Sprite(_) => {
                    let rect = session.sprite_rect(entity);
                    rect.filter(|rect| rect.is_hit(ray)).map(|_| depth)
                }
                _ => session.hit_mesh(ray, entity),
            };
            Some((distance?, entity.id))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
    }

    // REQ-RND-157, criterion 7
    #[test]
    fn req_rnd_157_a_click_in_play_goes_through_what_only_casts() {
        let dir = TempDir::new().expect("a folder");
        let (mut session, [front, back]) = one_that_only_casts_before_a_cube(&dir);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 10.0), Vec3::NEG_Z);
        // A game that says the places of both, as one that was built before did.
        let places = vec![
            (front, Mat4::from_translation(Vec3::new(0.0, 0.0, 2.0))),
            (back, Mat4::IDENTITY),
        ];
        assert_eq!(nearest(&mut session, &ray), Some(front), "edited");
        for play in [PlayState::Playing, PlayState::Paused] {
            session.play_state = play;
            assert_eq!(nearest(&mut session, &ray), Some(back), "{play:?}");
            let in_game = session.hit_in_game(&ray, places.clone());
            assert_eq!(in_game, Some(back), "{play:?}, in the picture of the game");
        }
        session.play_state = PlayState::Editing;
        assert_eq!(nearest(&mut session, &ray), Some(front), "edited again");
    }

    // REQ-RND-157, criterion 7
    #[test]
    fn req_rnd_157_a_sprite_beside_a_mesh_that_only_casts_is_picked_in_play() {
        let dir = TempDir::new().expect("a folder");
        let (mut session, [front, back]) = one_that_only_casts_before_a_cube(&dir);
        // The entity in front also has a sprite, a fifth of a unit wide, which a game draws.
        let sprite = Sprite {
            pixels_per_unit: 5.0,
            ..Sprite::default()
        };
        let sprite = ComponentData(serde_json::to_value(sprite).expect("a sprite"));
        let document = session.active_document_mut().expect("a scene");
        document.entities[0]
            .components
            .insert("Sprite".to_owned(), sprite);
        let through = |x: f32| Ray::new(Vec3::new(x, x, 10.0), Vec3::NEG_Z);
        session.play_state = PlayState::Playing;
        assert_eq!(nearest(&mut session, &through(0.05)), Some(front), "in it");
        // Beside the sprite there is only the mesh that is not drawn.
        assert_eq!(nearest(&mut session, &through(0.4)), Some(back), "beside");
    }
}
