//! The 2D mode of the viewport (REQ-EDITOR-148, ADR-0080): a setting of each scene, kept in
//! the metadata of its file, which a game does not read.
//!
//! The viewport has one camera for the 3D scenes and one for the 2D scenes, as all scenes
//! shared one camera before. [`EditorSession::camera`] is the one of the mode of the active
//! scene; the other waits, as it was, until a scene of its mode is active again.

use glam::Vec3;
use vibe_renderer::{Camera, Projection};

use crate::viewport::OrbitCamera;

use super::{EditorSession, NoticeLevel};

/// The name, in the metadata of a scene, of the mode of the editor's viewport.
pub const VIEW_KEY: &str = "editor_view";
/// The value of [`VIEW_KEY`] for the 2D mode. A scene without the key is seen in 3D.
pub const VIEW_2D: &str = "2d";

impl EditorSession {
    /// Whether the active scene is seen in the 2D mode.
    #[must_use]
    pub fn is_2d(&self) -> bool {
        let Some(document) = self.active_document() else {
            return false;
        };
        let view = document.metadata.get(VIEW_KEY);
        view.and_then(|value| value.as_str()) == Some(VIEW_2D)
    }

    /// Sees the active scene in the 2D mode, or in 3D, and the camera of that mode takes over.
    ///
    /// The mode is written into the scene, so the scene has a change to save; it is no step
    /// of undo. Refused in play mode, with a notice. Returns whether the mode is now `on`.
    pub fn set_2d(&mut self, on: bool) -> bool {
        if self.is_2d() == on {
            return true;
        }
        if !self.play_state.is_editing() {
            let message = "Cannot switch between 2D and 3D during Play: stop it first";
            self.notify(NoticeLevel::Warn, message);
            return false;
        }
        let Some(scene) = self.scenes.active_scene_mut() else {
            return false;
        };
        let metadata = &mut scene.document_mut().metadata;
        if on {
            metadata.insert(VIEW_KEY.to_owned(), VIEW_2D.into());
        } else {
            metadata.remove(VIEW_KEY);
        }
        scene.mark_dirty();
        self.follow_view_mode();
        true
    }

    /// Makes the camera that of the mode of the active scene, and keeps the other as it is.
    /// The camera of the 2D mode starts where the camera of the 3D mode looks.
    pub fn follow_view_mode(&mut self) {
        let two_d = self.is_2d();
        if self.camera.two_d == two_d {
            return;
        }
        let other = self.other_camera.take().unwrap_or_else(|| {
            if two_d {
                self.camera.two_d_from()
            } else {
                OrbitCamera {
                    speed: self.camera.speed,
                    ..OrbitCamera::default()
                }
            }
        });
        self.other_camera = Some(std::mem::replace(&mut self.camera, other));
    }

    /// Puts both cameras where they start, for a new scene (REQ-EDITOR-170), and takes that
    /// of its mode.
    pub(super) fn reset_cameras(&mut self) {
        self.other_camera = None;
        self.camera = OrbitCamera {
            speed: self.camera.speed,
            ..OrbitCamera::default()
        };
        self.follow_view_mode();
    }

    /// Shows what the camera of a scene at `position` with `camera` shows, in the 2D mode:
    /// the plane around its place, as high as its orthographic view, or as the camera of the
    /// 2D mode showed before when it draws in perspective.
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
    fn req_editor_148_the_mode_is_kept_in_the_metadata_of_the_scene() {
        let mut session = session();
        assert!(!session.is_2d(), "a new scene is seen in 3D");
        let scene = session.scenes.active_scene_mut().expect("a scene");
        scene.mark_clean();
        assert!(session.set_2d(true));
        assert!(session.is_2d() && session.camera.two_d);
        let scene = session.scenes.active_scene().expect("a scene");
        assert!(scene.is_dirty(), "the scene has a change to save");
        let text = scene.save_text().expect("text");
        assert!(text.contains(r#""editor_view": "2d""#), "{text}");
        assert!(session.set_2d(false));
        let document = session.active_document().expect("a scene");
        assert!(
            document.metadata.is_empty(),
            "3D leaves no trace in the file"
        );
        assert!(!session.camera.two_d);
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
