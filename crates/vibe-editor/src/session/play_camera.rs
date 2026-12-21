//! An editor camera scoped to one Play. Frame metadata, rather than the last
//! request, determines what is on screen and whether a press can reach the game.

use glam::{EulerRot, Mat4, Quat};
use vibe_core::{MouseButton, WindowReport};
use vibe_engine::editor_channel::{CameraRequest, FrameView, ToGame};
use vibe_renderer::CameraView;

use super::{viewport_game::ViewportGame, EditorSession};
use crate::viewport::OrbitCamera;

#[derive(Default)]
pub(super) struct PlayCamera {
    saved: Option<Free>,
    request: CameraRequest,
    blocked: Vec<MouseButton>,
    switched: bool,
}

struct Free {
    orbit: OrbitCamera,
    roll: f32,
}

impl Free {
    fn start(view: Option<CameraView>, plane: bool) -> Self {
        let mut orbit = if plane {
            OrbitCamera::two_d_start()
        } else {
            OrbitCamera::default()
        };
        let Some(view) = view else {
            return Self { orbit, roll: 0. };
        };
        let span = view.height_at_unit_depth();
        if plane {
            orbit.target = view.position().truncate().extend(orbit.target.z);
            if !view.is_perspective() {
                orbit.distance = span / (2. * (orbit.fov / 2.).tan());
            }
            return Self { orbit, roll: 0. };
        }
        let (yaw, pitch, roll) = view.rotation().to_euler(EulerRot::YXZ);
        orbit.yaw = yaw;
        orbit.pitch = -pitch;
        orbit.orthographic = !view.is_perspective();
        if orbit.orthographic {
            orbit.distance = span / (2. * (orbit.fov / 2.).tan());
        } else {
            orbit.fov = 2. * (span / 2.).atan();
        }
        orbit.target = view.position() - orbit.position();
        Self { orbit, roll }
    }

    fn pose(&self) -> Mat4 {
        let rotation = self.orbit.rotation() * Quat::from_rotation_z(self.roll);
        Mat4::from_rotation_translation(rotation, self.orbit.position())
    }
}

impl PlayCamera {
    /// Remember suppressed presses across later frames, including a return to the game.
    pub(super) fn admits(&mut self, shown: &FrameView, report: WindowReport) -> bool {
        let WindowReport::MouseButton { button, pressed } = report else {
            return true;
        };
        if self.blocked.contains(&button) {
            if !pressed {
                self.blocked.retain(|b| *b != button);
            }
            return false;
        }
        if pressed && (shown.editor_camera || shown.camera_serial != self.request.serial) {
            self.blocked.push(button);
            return false;
        }
        true
    }
}

impl ViewportGame {
    fn request_camera(&mut self, editor: bool) {
        let state = &mut self.sight.free;
        let next = state
            .saved
            .as_ref()
            .filter(|_| editor)
            .map(|free| (free.pose(), free.orbit.lens().projection));
        if state.request.editor == next {
            return;
        }
        state.switched |= state.request.editor.is_some() != next.is_some();
        state.request.editor = next;
        state.request.serial = state.request.serial.wrapping_add(1);
        self.send_camera();
    }

    pub(super) fn send_camera(&mut self) {
        let request = self.sight.free.request;
        if request.serial != 0 {
            self.send(&ToGame::Camera(request));
        }
    }

    pub(super) fn return_camera(&mut self) {
        self.request_camera(false);
    }
}

impl EditorSession {
    pub(crate) fn switch_play_camera(&mut self) {
        if self.game_has_input() {
            return;
        }
        let plane = self.is_2d();
        let Some(game) = self.viewport_game.as_mut() else {
            return;
        };
        let shown = game.sight.shown.camera;
        let state = &mut game.sight.free;
        let editor = state.request.editor.is_none();
        state.saved.get_or_insert_with(|| Free::start(shown, plane));
        game.request_camera(editor);
    }

    pub(crate) fn take_camera_switch(&mut self) -> bool {
        self.viewport_game
            .as_mut()
            .is_some_and(|game| std::mem::take(&mut game.sight.free.switched))
    }

    pub(crate) fn shows_editor_camera(&self) -> bool {
        self.viewport_game
            .as_ref()
            .is_some_and(|g| g.sight.shown.editor_camera)
    }

    pub(crate) fn play_camera_mut(&mut self) -> Option<&mut OrbitCamera> {
        if !self.shows_editor_camera() || self.game_has_input() {
            return None;
        }
        let state = &mut self.viewport_game.as_mut()?.sight.free;
        state.request.editor?;
        Some(&mut state.saved.as_mut()?.orbit)
    }

    pub(crate) fn send_play_camera(&mut self) {
        if let Some(game) = self.viewport_game.as_mut() {
            if game.sight.free.request.editor.is_some() {
                game.request_camera(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};
    use vibe_renderer::Camera;

    #[test]
    fn req_editor_295_start_copies_the_visible_lens_including_roll_but_uses_editor_clipping() {
        let q = Quat::from_euler(EulerRot::YXZ, 0.3, -0.5, 0.7);
        let place = Mat4::from_rotation_translation(q, Vec3::new(4., 7., 13.));
        for camera in [
            Camera::perspective(72., 1., 22.),
            Camera::orthographic(14., 1., 22.),
        ] {
            let view = CameraView::new(&camera, place, Vec2::splat(500.));
            let free = Free::start(Some(view), false);
            assert!(free.pose().abs_diff_eq(place, 1e-4));
            let lens = free.orbit.lens();
            assert_ne!(lens.projection, camera.projection);
            let copy = CameraView::new(&lens, free.pose(), view.size());
            assert_eq!(copy.is_perspective(), view.is_perspective());
            assert!((copy.height_at_unit_depth() - view.height_at_unit_depth()).abs() < 1e-4);
            let plane = Free::start(Some(view), true);
            assert_eq!(plane.orbit.position().truncate(), Vec2::new(4., 7.));
            assert_eq!(plane.orbit.rotation(), Quat::IDENTITY);
            let height = if view.is_perspective() {
                OrbitCamera::two_d_start().orthographic_height()
            } else {
                14.
            };
            assert!((plane.orbit.orthographic_height() - height).abs() < 1e-4);
        }
        assert_eq!(
            Free::start(None, false).orbit.position(),
            OrbitCamera::default().position()
        );
        assert_eq!(
            Free::start(None, true).orbit.position(),
            OrbitCamera::two_d_start().position()
        );
    }

    #[test]
    fn req_editor_295_only_the_last_game_view_reopens_clicks_and_never_orphans_releases() {
        let mut state = PlayCamera::default();
        state.request.serial = 4;
        let button = |pressed| WindowReport::MouseButton {
            button: MouseButton::Left,
            pressed,
        };
        let current = FrameView {
            camera_serial: 4,
            ..Default::default()
        };
        for serial in 0..4 {
            let stale = FrameView {
                camera_serial: serial,
                editor_camera: serial % 2 == 1,
                ..Default::default()
            };
            assert!(!state.admits(&stale, button(true)));
            assert!(!state.admits(&current, button(false)));
        }
        assert!(state.admits(&current, button(true)));
        assert!(state.admits(&current, button(false)));
    }
}
