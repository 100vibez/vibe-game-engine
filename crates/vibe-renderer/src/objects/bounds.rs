//! Where an object is.

use glam::{Mat4, Vec3};

/// A ball around an object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub radius: f32,
}

impl Bounds {
    /// A ball around points.
    #[must_use]
    pub fn around(points: impl Iterator<Item = Vec3> + Clone) -> Self {
        let min = points.clone().reduce(Vec3::min).unwrap_or_default();
        let max = points.clone().reduce(Vec3::max).unwrap_or_default();
        let center = (min + max) / 2.0;
        let radius = points.map(|p| p.distance(center)).fold(0.0, f32::max);
        Self { center, radius }
    }

    /// The ball after a transform. Uneven scales make it larger than needed.
    #[must_use]
    pub fn transformed(&self, transform: &Mat4) -> Self {
        let scale = [transform.x_axis, transform.y_axis, transform.z_axis]
            .map(|axis| axis.truncate().length_squared())
            .into_iter()
            .fold(0.0, f32::max)
            .sqrt();
        Self {
            center: transform.transform_point3(self.center),
            radius: self.radius * scale,
        }
    }

    #[must_use]
    pub fn touches(&self, other: &Self) -> bool {
        let reach = self.radius + other.radius;
        self.center.distance_squared(other.center) <= reach * reach
    }
}
