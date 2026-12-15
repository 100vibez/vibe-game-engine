//! The camera of the 2D mode (REQ-EDITOR-148): orthographic, it looks along -Z from +Z, with X
//! to the right and Y up, as the Front view does (REQ-EDITOR-144). It is moved and zoomed in
//! the plane of X and Y and does not turn. Its focus point lies on the plane Z = 0, and it
//! stands [`ORTHOGRAPHIC_SETBACK`](super::ORTHOGRAPHIC_SETBACK) behind its distance, as every
//! orthographic view of the editor does.

use glam::{Vec2, Vec3};

use super::{AxisView, OrbitCamera};

impl OrbitCamera {
    /// The camera of the 2D mode as it starts: it shows the origin in the middle, and as much
    /// of the plane as the camera of the 3D mode shows of its focus point when it starts.
    #[must_use]
    pub fn two_d_start() -> Self {
        let (yaw, pitch) = AxisView::Front.angles();
        Self {
            yaw,
            pitch,
            orthographic: true,
            two_d: true,
            ..Self::default()
        }
    }

    /// The camera of the 2D mode that shows the point of the plane in front of the focus point
    /// of this one, as large as this one shows its focus point.
    #[must_use]
    pub fn two_d_from(&self) -> Self {
        Self {
            target: Vec3::new(self.target.x, self.target.y, 0.0),
            distance: self.distance,
            speed: self.speed,
            ..Self::two_d_start()
        }
    }

    /// Moves the camera in the plane by a drag of `delta` points in a pane `pane_height`
    /// points high, so that the point of the plane under the pointer follows the pointer.
    pub fn pan_in_plane(&mut self, delta: Vec2, pane_height: f32) {
        if pane_height <= 0.0 {
            return;
        }
        let per_point = self.orthographic_height() / pane_height;
        self.target.x -= delta.x * per_point;
        self.target.y += delta.y * per_point;
    }

    /// Zooms as [`OrbitCamera::zoom`] does, around the point `at` of the plane, which stays
    /// where it is on the screen.
    pub fn zoom_in_plane(&mut self, delta: f32, sensitivity: f32, at: Vec2) {
        let before = self.distance;
        self.zoom(delta, sensitivity);
        let factor = self.distance / before;
        let centre = at + (self.target.truncate() - at) * factor;
        self.target = centre.extend(self.target.z);
    }

    /// Shows `height` units of the plane around `centre`, within the range of the zoom.
    pub fn show_in_plane(&mut self, centre: Vec2, height: f32) {
        self.target = centre.extend(self.target.z);
        self.distance = height / (2.0 * (self.fov / 2.0).tan());
        // A zoom by nothing brings the distance into its range.
        self.zoom(0.0, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(800.0, 600.0);

    /// Where a point of the scene appears in a picture of [`SIZE`].
    fn on_screen(camera: &OrbitCamera, point: Vec3) -> Vec2 {
        camera.view(SIZE).point_of(point).expect("in front")
    }

    #[test]
    fn req_editor_148_the_camera_looks_along_minus_z_with_x_right_and_y_up() {
        let camera = OrbitCamera::two_d_start();
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-6));
        assert!(camera.right().abs_diff_eq(Vec3::X, 1e-6));
        assert!(camera.orthographic);
        assert_eq!(camera.axis_view(), Some(AxisView::Front));
        let centre = on_screen(&camera, Vec3::ZERO);
        assert!(centre.distance(SIZE / 2.0) < 0.5, "{centre}");
        let up = on_screen(&camera, Vec3::Y);
        assert!(up.y < centre.y && (up.x - centre.x).abs() < 0.5);
    }

    #[test]
    fn req_editor_148_a_pan_keeps_the_point_under_the_pointer() {
        let mut camera = OrbitCamera::two_d_start();
        let point = Vec3::new(1.0, 2.0, 0.0);
        let before = on_screen(&camera, point);
        let drag = Vec2::new(37.0, -21.0);
        camera.pan_in_plane(drag, SIZE.y);
        let after = on_screen(&camera, point);
        assert!(after.distance(before + drag) < 0.01, "{before} -> {after}");
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-6), "no turn");
    }

    #[test]
    fn req_editor_148_a_zoom_keeps_the_point_under_the_pointer() {
        let mut camera = OrbitCamera::two_d_start();
        let at = Vec3::new(3.0, -1.0, 0.0);
        let before = on_screen(&camera, at);
        let height = camera.orthographic_height();
        camera.zoom_in_plane(1.0, 0.1, at.truncate());
        assert!(camera.orthographic_height() < height, "zoomed in");
        assert!(on_screen(&camera, at).distance(before) < 0.01);
        camera.zoom_in_plane(-30.0, 0.1, at.truncate());
        assert!(on_screen(&camera, at).distance(before) < 0.01);
        assert!(camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-6), "no turn");
    }

    #[test]
    fn req_editor_148_the_camera_of_the_2d_mode_resets_to_its_start() {
        let mut camera = OrbitCamera {
            speed: 2.0,
            ..OrbitCamera::two_d_start()
        };
        camera.pan_in_plane(Vec2::splat(50.0), SIZE.y);
        camera.zoom(3.0, 0.1);
        camera.reset();
        let start = OrbitCamera::two_d_start();
        assert_eq!(camera.target, start.target);
        assert_eq!(camera.distance, start.distance);
        assert!(camera.two_d && camera.orthographic);
        assert_eq!(camera.speed, 2.0);
    }

    #[test]
    fn req_editor_148_the_grid_lies_in_the_plane_of_x_and_y() {
        let plane = crate::grid::GridPlane::for_camera(&OrbitCamera::two_d_start());
        assert_eq!(plane, crate::grid::GridPlane::Front);
        assert_eq!(plane.axes().0, Vec3::Z, "across the Z axis");
    }

    #[test]
    fn req_editor_148_the_first_2d_view_shows_the_plane_at_the_focus_point() {
        let camera = OrbitCamera {
            target: Vec3::new(2.0, 3.0, -4.0),
            distance: 20.0,
            ..Default::default()
        };
        let flat = camera.two_d_from();
        assert_eq!(flat.target, Vec3::new(2.0, 3.0, 0.0));
        assert_eq!(flat.orthographic_height(), camera.orthographic_height());
        let mut shown = OrbitCamera::two_d_start();
        shown.show_in_plane(Vec2::new(1.0, 1.0), 6.0);
        assert!((shown.orthographic_height() - 6.0).abs() < 1e-4);
        assert_eq!(shown.target.truncate(), Vec2::new(1.0, 1.0));
    }
}
