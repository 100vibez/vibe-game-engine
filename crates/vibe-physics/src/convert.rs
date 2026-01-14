//! Conversion utilities between glam and nalgebra/rapier types.

// 2D conversions
#[cfg(all(feature = "2d", not(feature = "3d")))]
pub mod convert2d {
    use glam::Vec2;
    use rapier2d::math::{Isometry, Real, Rotation};
    use rapier2d::na::{Point2, Vector2};

    /// Convert glam Vec2 to nalgebra Vector2.
    #[inline]
    pub fn vec2_to_na(v: Vec2) -> Vector2<Real> {
        Vector2::new(v.x, v.y)
    }

    /// Convert nalgebra Vector2 to glam Vec2.
    #[inline]
    pub fn na_to_vec2(v: &Vector2<Real>) -> Vec2 {
        Vec2::new(v.x, v.y)
    }

    /// Convert glam Vec2 to nalgebra Point2.
    #[inline]
    pub fn vec2_to_point(v: Vec2) -> Point2<Real> {
        Point2::new(v.x, v.y)
    }

    /// Convert nalgebra Point2 to glam Vec2.
    #[inline]
    pub fn point_to_vec2(p: &Point2<Real>) -> Vec2 {
        Vec2::new(p.x, p.y)
    }

    /// Convert angle to nalgebra Rotation2.
    #[inline]
    pub fn angle_to_rotation(angle: f32) -> Rotation<Real> {
        Rotation::new(angle)
    }

    /// Convert nalgebra Rotation2 to angle.
    #[inline]
    pub fn rotation_to_angle(rot: &Rotation<Real>) -> f32 {
        rot.angle()
    }

    /// Convert position and angle to rapier Isometry2.
    #[inline]
    pub fn to_isometry(position: Vec2, angle: f32) -> Isometry<Real> {
        Isometry::new(vec2_to_na(position), angle)
    }

    /// Extract position and angle from rapier Isometry2.
    #[inline]
    pub fn from_isometry(iso: &Isometry<Real>) -> (Vec2, f32) {
        let pos = Vec2::new(iso.translation.x, iso.translation.y);
        let angle = iso.rotation.angle();
        (pos, angle)
    }
}

// 3D conversions
#[cfg(feature = "3d")]
pub mod convert3d {
    use glam::{Quat, Vec3};
    use rapier3d::math::{Isometry, Real, Translation};
    use rapier3d::na::{Point3, Quaternion, UnitQuaternion, Vector3};

    /// Convert glam Vec3 to nalgebra Vector3.
    #[inline]
    #[must_use]
    pub fn vec3_to_na(v: Vec3) -> Vector3<Real> {
        Vector3::new(v.x, v.y, v.z)
    }

    /// Convert nalgebra Vector3 to glam Vec3.
    #[inline]
    #[must_use]
    pub fn na_to_vec3(v: &Vector3<Real>) -> Vec3 {
        Vec3::new(v.x, v.y, v.z)
    }

    /// Convert glam Vec3 to nalgebra Point3.
    #[inline]
    #[must_use]
    pub fn vec3_to_point(v: Vec3) -> Point3<Real> {
        Point3::new(v.x, v.y, v.z)
    }

    /// Convert nalgebra Point3 to glam Vec3.
    #[inline]
    #[must_use]
    pub fn point_to_vec3(p: &Point3<Real>) -> Vec3 {
        Vec3::new(p.x, p.y, p.z)
    }

    /// Convert glam Quat to nalgebra `UnitQuaternion`.
    #[inline]
    #[must_use]
    pub fn quat_to_na(q: Quat) -> UnitQuaternion<Real> {
        UnitQuaternion::new_normalize(Quaternion::new(q.w, q.x, q.y, q.z))
    }

    /// Convert nalgebra `UnitQuaternion` to glam Quat.
    #[inline]
    #[must_use]
    pub fn na_to_quat(q: &UnitQuaternion<Real>) -> Quat {
        Quat::from_xyzw(q.i, q.j, q.k, q.w)
    }

    /// Convert position and rotation to rapier Isometry3.
    #[inline]
    #[must_use]
    pub fn to_isometry(position: Vec3, rotation: Quat) -> Isometry<Real> {
        Isometry::from_parts(
            Translation::from(vec3_to_na(position)),
            quat_to_na(rotation),
        )
    }

    /// Extract position and rotation from rapier Isometry3.
    #[inline]
    #[must_use]
    pub fn from_isometry(iso: &Isometry<Real>) -> (Vec3, Quat) {
        let pos = Vec3::new(iso.translation.x, iso.translation.y, iso.translation.z);
        let rot = na_to_quat(&iso.rotation);
        (pos, rot)
    }
}

// Re-export the appropriate module based on feature
#[cfg(all(feature = "2d", not(feature = "3d")))]
pub use convert2d::*;
#[cfg(feature = "3d")]
pub use convert3d::*;

#[cfg(test)]
mod tests {
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    mod tests_2d {
        use crate::convert::convert2d::*;
        use glam::Vec2;
        use std::f32::consts::PI;

        #[test]
        fn test_vec2_roundtrip() {
            let original = Vec2::new(1.0, 2.0);
            let na = vec2_to_na(original);
            let back = na_to_vec2(&na);
            assert!((original - back).length() < 0.0001);
        }

        #[test]
        fn test_isometry_roundtrip() {
            let pos = Vec2::new(10.0, 20.0);
            let angle = PI / 4.0;
            let iso = to_isometry(pos, angle);
            let (pos_back, angle_back) = from_isometry(&iso);

            assert!((pos - pos_back).length() < 0.0001);
            assert!((angle - angle_back).abs() < 0.0001);
        }
    }

    #[cfg(feature = "3d")]
    mod tests_3d {
        use crate::convert::convert3d::*;
        use glam::{Quat, Vec3};
        use std::f32::consts::PI;

        #[test]
        fn test_vec3_roundtrip() {
            let original = Vec3::new(1.0, 2.0, 3.0);
            let na = vec3_to_na(original);
            let back = na_to_vec3(&na);
            assert!((original - back).length() < 0.0001);
        }

        #[test]
        fn test_quat_roundtrip() {
            let original = Quat::from_rotation_y(PI / 4.0);
            let na = quat_to_na(original);
            let back = na_to_quat(&na);
            assert!((original.x - back.x).abs() < 0.0001);
            assert!((original.y - back.y).abs() < 0.0001);
            assert!((original.z - back.z).abs() < 0.0001);
            assert!((original.w - back.w).abs() < 0.0001);
        }

        #[test]
        fn test_isometry_roundtrip() {
            let pos = Vec3::new(10.0, 20.0, 30.0);
            let rot = Quat::from_rotation_z(PI / 3.0);
            let iso = to_isometry(pos, rot);
            let (pos_back, rot_back) = from_isometry(&iso);

            assert!((pos - pos_back).length() < 0.0001);
            assert!((rot.x - rot_back.x).abs() < 0.0001);
            assert!((rot.w - rot_back.w).abs() < 0.0001);
        }
    }
}
