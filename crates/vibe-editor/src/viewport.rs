//! The orbit camera of the viewport.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec2, Vec3};
use vibe_renderer::{Camera, CameraView, Projection};

/// Orbit camera for 3D viewport.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    /// Target point to orbit around.
    pub target: Vec3,

    /// Distance from target.
    pub distance: f32,

    /// Horizontal rotation (radians).
    pub yaw: f32,

    /// Vertical rotation (radians, clamped).
    pub pitch: f32,

    /// Field of view (radians).
    pub fov: f32,

    /// Near clipping plane.
    pub near: f32,

    /// Far clipping plane.
    pub far: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            distance: 10.0,
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: std::f32::consts::FRAC_PI_6,
            fov: std::f32::consts::FRAC_PI_4,
            near: 0.1,
            far: 1000.0,
        }
    }
}

impl OrbitCamera {
    /// Creates a new orbit camera.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the camera position in world space.
    pub fn position(&self) -> Vec3 {
        let x = self.distance * self.pitch.cos() * self.yaw.sin();
        let y = self.distance * self.pitch.sin();
        let z = self.distance * self.pitch.cos() * self.yaw.cos();
        self.target + Vec3::new(x, y, z)
    }

    /// Returns the view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        look_at_mat4(self.position(), self.target, Vec3::Y)
    }

    /// Returns the projection matrix.
    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        directx::perspective(self.fov, aspect_ratio, self.near, self.far)
    }

    /// Returns the combined view-projection matrix.
    pub fn view_projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        self.projection_matrix(aspect_ratio) * self.view_matrix()
    }

    /// How the camera maps the scene to a picture of this size.
    pub fn view(&self, size: Vec2) -> CameraView {
        let projection = Projection::Perspective {
            fov: self.fov,
            aspect: size.x / size.y,
            near: self.near,
            far: self.far,
        };
        let camera = Camera {
            projection,
            is_active: true,
        };
        CameraView::new(&camera, self.view_matrix().inverse(), size)
    }

    /// Orbits the camera by the given delta.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        self.yaw += delta_x * sensitivity;
        self.pitch += delta_y * sensitivity;

        // Clamp pitch to avoid flipping
        let limit = std::f32::consts::FRAC_PI_2 - 0.01;
        self.pitch = self.pitch.clamp(-limit, limit);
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

    /// Focuses on a specific position.
    pub fn focus_on(&mut self, position: Vec3) {
        self.target = position;
    }

    /// Resets the camera to default position.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
