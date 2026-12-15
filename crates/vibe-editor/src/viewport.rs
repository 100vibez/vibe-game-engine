//! The camera of the viewport: it orbits a focus point, flies, and draws in perspective or
//! orthographic projection (REQ-EDITOR-004, REQ-EDITOR-142, REQ-EDITOR-144). In the 2D mode
//! it looks along -Z and moves in the plane of X and Y (REQ-EDITOR-148).

mod two_d;

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use glam::{Mat4, Quat, Vec2, Vec3};
use vibe_renderer::{Camera, CameraView, Projection};

/// How far behind its distance an orthographic camera stands, so that what is between it and
/// the focus point is not cut off by the near plane (REQ-EDITOR-144, criterion 4).
///
/// It is not larger because the cascades of the sun's shadows are spheres around the camera's
/// position: a camera far behind what it shows would show it without shadows (issue #706).
pub const ORTHOGRAPHIC_SETBACK: f32 = 20.0;
/// The slowest and fastest the camera flies, in metres per second.
pub const SPEED_RANGE: (f32, f32) = (0.1, 100.0);
/// How much one line of the wheel changes the speed while flying.
pub const SPEED_STEP: f32 = 1.25;
/// The highest the orbit lifts the camera, short of straight above, where it would flip.
const PITCH_LIMIT: f32 = FRAC_PI_2 - 0.01;
/// The vertical field of view the camera starts with: 45 degrees.
const START_FOV: f32 = FRAC_PI_4;
/// How far the camera starts from the origin, in metres.
const START_DISTANCE: f32 = 10.0;
/// Where the horizon of the view the camera starts with lies: this part of the height of the
/// picture below its top edge (REQ-EDITOR-170).
pub const START_HORIZON: f32 = 0.25;

/// A view along an axis of the world: the camera stands on that side of its focus point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisView {
    /// From above, looking down: from +Y.
    Top,
    /// From below: from -Y.
    Bottom,
    /// From +Z, looking along -Z, as a camera of a scene does.
    Front,
    /// From -Z.
    Back,
    /// From +X.
    Right,
    /// From -X.
    Left,
}

impl AxisView {
    /// Every view, in the order of the projection menu.
    pub const ALL: [Self; 6] = [
        Self::Top,
        Self::Bottom,
        Self::Front,
        Self::Back,
        Self::Right,
        Self::Left,
    ];

    /// The name of the view.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Right => "Right",
            Self::Left => "Left",
        }
    }

    /// The view from the side of the world that `axis` points to most.
    #[must_use]
    pub fn from_side(axis: Vec3) -> Self {
        let largest = axis.abs().max_element();
        match axis {
            a if a.y == largest => Self::Top,
            a if -a.y == largest => Self::Bottom,
            a if a.x == largest => Self::Right,
            a if -a.x == largest => Self::Left,
            a if a.z == largest => Self::Front,
            _ => Self::Back,
        }
    }

    /// The yaw and the pitch of the camera that looks along the view.
    fn angles(self) -> (f32, f32) {
        match self {
            Self::Top => (0.0, FRAC_PI_2),
            Self::Bottom => (0.0, -FRAC_PI_2),
            Self::Front => (0.0, 0.0),
            Self::Back => (PI, 0.0),
            Self::Right => (FRAC_PI_2, 0.0),
            Self::Left => (-FRAC_PI_2, 0.0),
        }
    }
}

/// The camera of the viewport.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    /// The point that the camera orbits and looks at.
    pub target: Vec3,
    /// Distance from target.
    pub distance: f32,
    /// Horizontal rotation (radians).
    pub yaw: f32,
    /// Vertical rotation (radians): positive above the target.
    pub pitch: f32,
    /// Field of view (radians).
    pub fov: f32,
    /// Near clipping plane.
    pub near: f32,
    /// Far clipping plane.
    pub far: f32,
    /// Whether the projection is orthographic.
    pub orthographic: bool,
    /// How fast the camera flies, in metres per second.
    pub speed: f32,
    /// Whether it is the camera of the 2D mode, which does not turn (REQ-EDITOR-148).
    pub two_d: bool,
}

/// The pitch at which a perspective camera with the vertical field of view `fov` sees the
/// horizon `below_top` of the height of its picture below the top edge.
fn pitch_with_horizon_at(below_top: f32, fov: f32) -> f32 {
    ((1.0 - 2.0 * below_top) * (fov / 2.0).tan()).atan()
}

/// The view the camera starts with (REQ-EDITOR-170): it looks at the origin from 45 degrees
/// between +X and +Z, a little downwards, so that the horizon lies in the upper part of the
/// picture, the sky above it and the ground below it. The eye stands about 2 metres above the
/// ground, as the camera of a new scene does.
impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            distance: START_DISTANCE,
            yaw: FRAC_PI_4,
            pitch: pitch_with_horizon_at(START_HORIZON, START_FOV),
            fov: START_FOV,
            near: 0.1,
            far: 1000.0,
            orthographic: false,
            speed: 4.0,
            two_d: false,
        }
    }
}

impl OrbitCamera {
    /// Creates a new orbit camera.
    pub fn new() -> Self {
        Self::default()
    }

    /// The turn of the camera: it looks along its -Z axis, with its Y axis up.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }

    /// The point `distance` from the target towards the camera, where a perspective camera
    /// stands and around which it turns while flying.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        self.target + self.rotation() * Vec3::Z * self.distance
    }

    /// Returns the camera position in world space. An orthographic camera stands
    /// [`ORTHOGRAPHIC_SETBACK`] further back than its eye.
    pub fn position(&self) -> Vec3 {
        if self.orthographic {
            return self.eye() + self.rotation() * Vec3::Z * ORTHOGRAPHIC_SETBACK;
        }
        self.eye()
    }

    /// The direction the camera looks in.
    #[must_use]
    pub fn forward(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    /// The direction to the right of the picture.
    #[must_use]
    pub fn right(&self) -> Vec3 {
        self.rotation() * Vec3::X
    }

    /// Returns the view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rotation(), self.position()).inverse()
    }

    /// The height of the scene that an orthographic picture shows: that of a perspective one
    /// at the focus point (REQ-EDITOR-144, criterion 2).
    #[must_use]
    pub fn orthographic_height(&self) -> f32 {
        2.0 * self.distance * (self.fov / 2.0).tan()
    }

    /// The lens of the camera, as a camera of a scene has it. The aspect ratio is that of the
    /// picture, which the renderer takes.
    #[must_use]
    pub fn lens(&self) -> Camera {
        let projection = if self.orthographic {
            Projection::Orthographic {
                height: self.orthographic_height(),
                near: self.near,
                far: self.far + ORTHOGRAPHIC_SETBACK,
            }
        } else {
            Projection::Perspective {
                fov: self.fov,
                aspect: 1.0,
                near: self.near,
                far: self.far,
            }
        };
        Camera {
            projection,
            is_active: true,
        }
    }

    /// Returns the projection matrix.
    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        self.lens().projection_matrix(aspect_ratio)
    }

    /// Returns the combined view-projection matrix.
    pub fn view_projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        self.projection_matrix(aspect_ratio) * self.view_matrix()
    }

    /// How the camera maps the scene to a picture of this size.
    pub fn view(&self, size: Vec2) -> CameraView {
        CameraView::new(&self.lens(), self.view_matrix().inverse(), size)
    }

    /// Orbits the camera by the given delta.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        self.yaw += delta_x * sensitivity;
        self.pitch = (self.pitch + delta_y * sensitivity).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Turns the camera where it stands, as the head of someone who looks around: a positive
    /// `delta_x` turns the view to the right, a positive `delta_y` down (REQ-EDITOR-142).
    pub fn look(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        let eye = self.eye();
        self.yaw -= delta_x * sensitivity;
        self.pitch = (self.pitch + delta_y * sensitivity).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.target = eye - self.rotation() * Vec3::Z * self.distance;
    }

    /// Moves the camera and its focus point by `offset`.
    pub fn fly(&mut self, offset: Vec3) {
        self.target += offset;
    }

    /// Changes the speed by `lines` of the wheel: faster up, slower down.
    pub fn change_speed(&mut self, lines: f32) {
        self.set_speed(self.speed * SPEED_STEP.powf(lines));
    }

    /// Sets the speed, within [`SPEED_RANGE`].
    pub fn set_speed(&mut self, speed: f32) {
        let (slowest, fastest) = SPEED_RANGE;
        self.speed = speed.clamp(slowest, fastest);
    }

    /// Pans the camera target.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let up = Vec3::Y;

        self.target += right * delta_x * sensitivity * self.distance;
        self.target += up * delta_y * sensitivity * self.distance;
    }

    /// Zooms the camera by adjusting distance.
    pub fn zoom(&mut self, delta: f32, sensitivity: f32) {
        self.distance -= delta * sensitivity * self.distance;
        self.distance = self.distance.clamp(0.5, 500.0);
    }

    /// Turns the camera to look along a view, at the same focus point and distance.
    pub fn look_along(&mut self, view: AxisView) {
        (self.yaw, self.pitch) = view.angles();
    }

    /// The view along an axis that an orthographic camera shows, if it looks exactly along one.
    #[must_use]
    pub fn axis_view(&self) -> Option<AxisView> {
        if !self.orthographic {
            return None;
        }
        let forward = self.forward();
        let view = AxisView::from_side(-forward);
        let mut aligned = self.clone();
        aligned.look_along(view);
        (aligned.forward().dot(forward) > 1.0 - 1e-6).then_some(view)
    }

    /// Stands at `eye` and looks along `forward`, in perspective, turning around the point
    /// the start view's distance (10 m) ahead (REQ-EDITOR-170). A direction straight up or down is turned
    /// to the highest or lowest the orbit allows.
    pub fn look_from(&mut self, eye: Vec3, forward: Vec3) {
        let forward = forward.normalize_or(Vec3::NEG_Z);
        self.yaw = (-forward.x).atan2(-forward.z);
        self.pitch = (-forward.y).asin().clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.distance = START_DISTANCE;
        self.orthographic = false;
        self.target = eye - self.rotation() * Vec3::Z * self.distance;
    }

    /// Focuses on a specific position.
    pub fn focus_on(&mut self, position: Vec3) {
        self.target = position;
    }

    /// Puts the camera back where it starts, the camera of the 2D mode where that starts. The
    /// speed stays as the user chose it.
    pub fn reset(&mut self) {
        let start = if self.two_d {
            Self::two_d_start()
        } else {
            Self::default()
        };
        *self = Self {
            speed: self.speed,
            ..start
        };
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::view::look_at_mat4;

    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.abs_diff_eq(b, 1e-4)
    }

    #[test]
    fn the_view_is_that_of_a_camera_that_looks_at_the_target() {
        let camera = OrbitCamera {
            target: Vec3::new(1.0, 2.0, 3.0),
            ..Default::default()
        };
        let look_at = look_at_mat4(camera.position(), camera.target, Vec3::Y);
        assert!(camera.view_matrix().abs_diff_eq(look_at, 1e-4));
        assert!((camera.eye().distance(camera.target) - camera.distance).abs() < 1e-4);
    }

    #[test]
    fn req_editor_142_looking_around_keeps_the_position() {
        let mut camera = OrbitCamera {
            yaw: 0.0,
            pitch: 0.0,
            ..Default::default()
        };
        let eye = camera.eye();
        camera.look(10.0, 0.0, 0.01);
        assert!(close(camera.eye(), eye));
        assert!(camera.forward().x > 0.0, "a drag to the right turns right");
        camera.look(0.0, 10.0, 0.01);
        assert!(close(camera.eye(), eye));
        assert!(camera.forward().y < 0.0, "a drag down turns down");
    }

    #[test]
    fn req_editor_142_the_speed_changes_by_steps_within_its_range() {
        let mut camera = OrbitCamera::default();
        camera.change_speed(1.0);
        assert!((camera.speed - 5.0).abs() < 1e-4);
        camera.change_speed(-100.0);
        assert!((camera.speed - SPEED_RANGE.0).abs() < 1e-6);
        camera.change_speed(100.0);
        assert!((camera.speed - SPEED_RANGE.1).abs() < 1e-6);
    }

    #[test]
    fn req_editor_144_orthographic_shows_the_height_of_perspective_at_the_target() {
        let mut camera = OrbitCamera::default();
        let size = Vec2::new(800.0, 600.0);
        let up = camera.rotation() * Vec3::Y;
        let edge = camera.target + up * camera.orthographic_height() / 2.0;
        let perspective = camera.view(size).point_of(edge).expect("in front");
        camera.orthographic = true;
        let orthographic = camera.view(size).point_of(edge).expect("in front");
        assert!(perspective.distance(orthographic) < 0.5);
        assert!(
            orthographic.y.abs() < 0.5,
            "at the top edge: {orthographic}"
        );
    }

    #[test]
    fn req_editor_144_orthographic_does_not_cut_off_what_is_in_front_of_the_target() {
        let camera = OrbitCamera {
            orthographic: true,
            ..Default::default()
        };
        let back = camera.rotation() * Vec3::Z;
        let near_eye = camera.eye() + back * (ORTHOGRAPHIC_SETBACK - 1.0);
        assert!(camera.view(Vec2::splat(100.0)).point_of(near_eye).is_some());
    }

    #[test]
    fn req_editor_144_each_axis_view_looks_along_its_axis() {
        let mut camera = OrbitCamera {
            orthographic: true,
            ..Default::default()
        };
        let sides = [
            (AxisView::Top, Vec3::Y),
            (AxisView::Bottom, Vec3::NEG_Y),
            (AxisView::Front, Vec3::Z),
            (AxisView::Back, Vec3::NEG_Z),
            (AxisView::Right, Vec3::X),
            (AxisView::Left, Vec3::NEG_X),
        ];
        assert_eq!(camera.axis_view(), None);
        for (view, side) in sides {
            camera.look_along(view);
            assert!(close(camera.forward(), -side), "{view:?}");
            assert!(close((camera.eye() - camera.target).normalize(), side));
            assert_eq!(camera.axis_view(), Some(view));
            assert_eq!(AxisView::from_side(side), view);
        }
        camera.orthographic = false;
        assert_eq!(camera.axis_view(), None);
    }

    /// REQ-EDITOR-170, criterion 1: the start view has the horizon a quarter of the height
    /// below the top edge, the origin in the middle and the ground at the bottom edge.
    #[test]
    fn req_editor_170_the_start_view_has_the_horizon_in_the_upper_part() {
        let camera = OrbitCamera::default();
        let size = Vec2::new(1600.0, 900.0);
        let view = camera.view(size);
        let eye = camera.eye();
        let ahead = Vec3::new(camera.forward().x, 0.0, camera.forward().z).normalize();
        // A point as far as the camera sees, at the height of its eye: on the horizon.
        let horizon = view.point_of(eye + ahead * 900.0).expect("in front");
        assert!(
            (horizon.y / size.y - START_HORIZON).abs() < 0.01,
            "{horizon}"
        );
        let origin = view.point_of(Vec3::ZERO).expect("in front");
        assert!(origin.distance(size / 2.0) < 1.0, "the origin at {origin}");
        let bottom = view.ray((size.x / 2.0, size.y));
        assert!(bottom.direction.y < 0.0, "the bottom edge shows the ground");
        assert!((1.5..2.5).contains(&eye.y), "the eye {} m high", eye.y);
    }

    /// REQ-EDITOR-170, criterion 3: the camera looks from a place along a direction.
    #[test]
    fn req_editor_170_the_camera_looks_from_a_place_along_a_direction() {
        let mut camera = OrbitCamera {
            orthographic: true,
            ..Default::default()
        };
        let eye = Vec3::new(1.0, 1.6, 3.0);
        for forward in [
            Vec3::NEG_Z,
            Vec3::new(1.0, -0.5, 0.3),
            Vec3::new(-2.0, 0.2, 1.0),
        ] {
            camera.look_from(eye, forward);
            assert!(close(camera.eye(), eye), "{forward}");
            assert!(close(camera.forward(), forward.normalize()), "{forward}");
            assert!(!camera.orthographic);
        }
        camera.look_from(eye, Vec3::NEG_Y);
        assert!(close(camera.eye(), eye));
        assert!(camera.forward().y < -0.99);
    }

    #[test]
    fn the_top_view_has_minus_z_up_and_x_to_the_right() {
        let mut camera = OrbitCamera::default();
        camera.look_along(AxisView::Top);
        assert!(close(camera.right(), Vec3::X));
        assert!(close(camera.rotation() * Vec3::Y, Vec3::NEG_Z));
    }
}
