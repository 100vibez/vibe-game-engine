//! Where an object is.

use glam::{Mat4, Vec3};

/// A ball around an object, and the box along the axes with the same middle.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub radius: f32,
    /// Half of the size of the box on each axis.
    pub half_size: Vec3,
}

impl Bounds {
    /// A ball and a box around points.
    #[must_use]
    pub fn around(points: impl Iterator<Item = Vec3> + Clone) -> Self {
        let min = points.clone().reduce(Vec3::min).unwrap_or_default();
        let max = points.clone().reduce(Vec3::max).unwrap_or_default();
        let center = (min + max) / 2.0;
        let radius = points.map(|p| p.distance(center)).fold(0.0, f32::max);
        Self {
            center,
            radius,
            half_size: (max - min) / 2.0,
        }
    }

    /// The bounds after a transform. Uneven scales make the ball larger than needed, and
    /// turns the box (Arvo 1990, "Transforming axis-aligned bounding boxes", Graphics Gems).
    #[must_use]
    pub fn transformed(&self, transform: &Mat4) -> Self {
        let axes = [transform.x_axis, transform.y_axis, transform.z_axis].map(|a| a.truncate());
        let scale = axes
            .map(Vec3::length_squared)
            .into_iter()
            .fold(0.0, f32::max)
            .sqrt();
        let [x, y, z] = axes.map(Vec3::abs);
        Self {
            center: transform.transform_point3(self.center),
            radius: self.radius * scale,
            half_size: x * self.half_size.x + y * self.half_size.y + z * self.half_size.z,
        }
    }

    /// The corners of the box.
    #[must_use]
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|corner| {
            let side = |axis: usize| if corner >> axis & 1 == 0 { -1.0 } else { 1.0 };
            self.center + self.half_size * Vec3::new(side(0), side(1), side(2))
        })
    }

    #[must_use]
    pub fn touches(&self, other: &Self) -> bool {
        let reach = self.radius + other.radius;
        self.center.distance_squared(other.center) <= reach * reach
    }

    /// The distance from a point to the box: 0 inside of it.
    #[must_use]
    pub fn box_distance(&self, point: Vec3) -> f32 {
        ((point - self.center).abs() - self.half_size)
            .max(Vec3::ZERO)
            .length()
    }
}
