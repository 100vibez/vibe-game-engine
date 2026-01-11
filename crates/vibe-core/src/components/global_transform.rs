use bevy_ecs::component::Component;
use glam::{Mat4, Quat, Vec3, Vec4Swizzles};

use super::transform::Transform;

/// Computed world-space transform (updated by transform propagation system)
#[derive(Component, Debug, Clone, Copy)]
pub struct GlobalTransform {
    matrix: Mat4,
}

impl Default for GlobalTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl GlobalTransform {
    pub const IDENTITY: Self = Self {
        matrix: Mat4::IDENTITY,
    };

    /// Creates a `GlobalTransform` from a transformation matrix
    #[must_use]
    pub fn from_matrix(matrix: Mat4) -> Self {
        Self { matrix }
    }

    /// Get the world-space transformation matrix
    #[must_use]
    pub fn matrix(&self) -> Mat4 {
        self.matrix
    }

    /// Extract world position
    #[must_use]
    pub fn position(&self) -> Vec3 {
        self.matrix.w_axis.xyz()
    }

    /// Extract world rotation
    #[must_use]
    pub fn rotation(&self) -> Quat {
        Quat::from_mat4(&self.matrix)
    }

    /// Extract world scale (approximate, may not be accurate for skewed transforms)
    #[must_use]
    pub fn scale(&self) -> Vec3 {
        let x_scale = self.matrix.x_axis.xyz().length();
        let y_scale = self.matrix.y_axis.xyz().length();
        let z_scale = self.matrix.z_axis.xyz().length();
        Vec3::new(x_scale, y_scale, z_scale)
    }
}

impl From<Transform> for GlobalTransform {
    fn from(transform: Transform) -> Self {
        Self::from_matrix(transform.to_matrix())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_global_transform_default_is_identity() {
        let gt = GlobalTransform::default();
        assert_eq!(gt.matrix(), Mat4::IDENTITY);
    }

    #[test]
    fn test_global_transform_from_matrix() {
        let matrix = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let gt = GlobalTransform::from_matrix(matrix);
        assert_eq!(gt.matrix(), matrix);
    }

    #[test]
    fn test_global_transform_position() {
        let matrix = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let gt = GlobalTransform::from_matrix(matrix);
        assert_eq!(gt.position(), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_global_transform_from_transform() {
        let t = Transform::from_xyz(1.0, 2.0, 3.0);
        let gt = GlobalTransform::from(t);
        assert_eq!(gt.position(), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_global_transform_scale() {
        let matrix = Mat4::from_scale(Vec3::new(2.0, 3.0, 4.0));
        let gt = GlobalTransform::from_matrix(matrix);
        let scale = gt.scale();
        assert!((scale.x - 2.0).abs() < 0.001);
        assert!((scale.y - 3.0).abs() < 0.001);
        assert!((scale.z - 4.0).abs() < 0.001);
    }
}
