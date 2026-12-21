//! The 2D mode of the viewport (REQ-EDITOR-148, ADR-0110): a view of each scene that the user
//! chooses, kept with the open scene and in the project's saved state, not in the scene. A
//! scene file may name the mode it opens in when the user chose none (ADR-0080).

use glam::Vec3;
use vibe_renderer::{Camera, Projection};

use crate::scene::OpenScene;
use crate::viewport::OrbitCamera;

use super::{EditorSession, NoticeLevel};

/// The name, in the metadata of a scene, of the mode its file opens in.
pub const VIEW_KEY: &str = "editor_view";
/// The value of [`VIEW_KEY`] for the 2D mode. A scene without the key is seen in 3D.
pub const VIEW_2D: &str = "2d";

impl EditorSession {
    /// Whether the active scene is seen in the 2D mode.
    #[must_use]
    pub fn is_2d(&self) -> bool {
        self.scenes.active_scene().is_some_and(OpenScene::is_2d)
    }

    /// Sees the active scene in the 2D mode, or in 3D, and the camera of that mode takes over.
    ///
    /// The mode is a view of the user: the scene does not change, has no change to save and
    /// gets no step of undo. A scene with a file in the project keeps the mode for the next
    /// time it opens. Refused in play mode, with a notice. Returns whether the mode is now
    /// `on`.
    pub fn set_2d(&mut self, on: bool) -> bool {
        if self.is_2d() == on {
            return true;
        }
        if !self.play_state.is_editing() {
            let message = "Cannot switch between 2D and 3D during Play: stop it first";
            self.notify(NoticeLevel::Warn, message);
            return false;
        }
        self.capture_view();
        let Some(scene) = self.scenes.active_scene_mut() else {
            return false;
        };
        scene.set_2d(on);
        self.follow_view_mode();
        self.keep_view();
        true
    }

    /// Take the mode named by the file unless the user already chose one.
    pub(super) fn open_in_its_mode(&mut self) {
        let Some(scene) = self.scenes.active_scene_mut() else {
            return;
        };
        let named = scene.document().metadata.get(VIEW_KEY);
        scene.set_2d(named.and_then(|value| value.as_str()) == Some(VIEW_2D));
        if let Some(project) = &self.project {
            self.scene_views.restore(project, scene);
        }
    }

    fn capture_view(&mut self) {
        let Some(scene) = self.scenes.active_scene_mut() else {
            return;
        };
        let camera = self
            .saved_play_state
            .as_ref()
            .map_or(&self.camera, |saved| &saved.camera);
        if camera.two_d {
            scene.plane = Some(camera.clone());
        } else {
            scene.orbit = Some(camera.clone());
        }
    }

    /// Flush the last edit view on departure, including editor exit during Play.
    pub(crate) fn keep_view(&mut self) {
        if let Some(id) = self.active_tab_id() {
            self.keep_tab_view(id);
        }
    }

    pub(super) fn keep_tab_view(&mut self, id: u64) {
        if self.active_tab_id() == Some(id) {
            self.capture_view();
        }
        let Some(index) = self.scenes.find_by_tab_id(id) else {
            return;
        };
        if let (Some(project), Some(scene)) = (&self.project, self.scenes.get(index)) {
            self.scene_views.keep(project, scene);
        }
    }

    /// On a mode change only, derive the first 2D view from this tab's current 3D focus.
    pub fn follow_view_mode(&mut self) {
        if self.camera.two_d != self.is_2d() {
            self.show_tab(true);
        }
    }

    /// A tab switch never borrows the previous tab's focus, even on a first visit.
    pub(super) fn show_tab(&mut self, switching_mode: bool) {
        let speed = self.camera.speed;
        let plane = self.is_2d();
        let kept = self.scenes.active_scene().and_then(|scene| {
            if plane {
                scene.plane.clone()
            } else {
                scene.orbit.clone()
            }
        });
        if let Some(camera) = kept {
            self.camera = camera;
        } else if plane && switching_mode {
            self.camera = self.camera.two_d_from();
        } else {
            self.camera = if plane {
                OrbitCamera::two_d_start()
            } else {
                OrbitCamera::default()
            };
            self.look_from_scene_camera();
        }
        self.camera.speed = speed;
    }

    /// New scenes always start at the origin, even those with a daylight camera.
    pub(super) fn reset_cameras(&mut self) {
        self.camera = OrbitCamera {
            speed: self.camera.speed,
            ..OrbitCamera::default()
        };
    }

    /// Show the plane around the scene camera at its orthographic height or the start height.
    pub(super) fn look_in_plane_from(&mut self, position: Vec3, camera: Option<Camera>) {
        let height = match camera.map(|camera| camera.projection) {
            Some(Projection::Orthographic { height, .. }) => height,
            _ => self.camera.orthographic_height(),
        };
        self.camera.show_in_plane(position.truncate(), height);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    fn session() -> EditorSession {
        let file = std::env::temp_dir().join("vibe-editor-two-d-test-preferences.json");
        let mut session = EditorSession::with_preferences_path(file);
        session.new_scene();
        session
    }

    #[test]
    fn req_editor_148_the_mode_is_a_view_of_the_user() {
        let mut session = session();
        assert!(!session.is_2d(), "a new scene is seen in 3D");
        let scene = session.scenes.active_scene_mut().expect("a scene");
        scene.mark_clean();
        let before = scene.save_text().expect("text");
        assert!(session.set_2d(true));
        assert!(session.is_2d() && session.camera.two_d);
        let scene = session.scenes.active_scene().expect("a scene");
        assert!(!scene.is_dirty(), "the scene has no change to save");
        assert_eq!(
            scene.save_text().expect("text"),
            before,
            "nor a change in its text"
        );
        assert!(!session.can_undo(), "nor a step of undo");
        assert!(session.set_2d(false));
        assert!(!session.is_2d() && !session.camera.two_d);
    }

    #[test]
    fn req_editor_148_switching_keeps_each_camera_as_it_was() {
        let mut session = session();
        session.camera.orbit(30.0, 10.0, 0.01);
        session.camera.zoom(2.0, 0.1);
        let three_d = session.camera.clone();
        session.set_2d(true);
        assert_eq!(session.camera.target.truncate(), three_d.target.truncate());
        session.camera.pan_in_plane(Vec2::new(40.0, 10.0), 500.0);
        let two_d = session.camera.clone();
        session.set_2d(false);
        assert_eq!(session.camera.target, three_d.target);
        assert_eq!(session.camera.rotation(), three_d.rotation());
        assert_eq!(session.camera.distance, three_d.distance);
        session.set_2d(true);
        assert_eq!(session.camera.target, two_d.target);
        assert_eq!(session.camera.distance, two_d.distance);
    }
}
