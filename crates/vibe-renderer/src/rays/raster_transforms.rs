//! The TLAS requires invertible instance transforms. Keep raster metadata intact and give
//! rank-two collapsed surfaces a thickness far below the shadow ray origin bias.

use std::collections::HashSet;

use glam::{DMat3, DVec3, Mat3, Mat4, Vec4};

use super::{RasterInstanceKey, RayError, RayInstance};
use crate::GpuMesh;

// Rank is measured relative to the largest column of the linear transform, not its volume.
const RELATIVE_RANK: f64 = 1e-6;
// Maximum displacement of a vertex in world units (metres), below the shadow origin bias.
const COLLAPSED_THICKNESS: f64 = 0.0001;

#[derive(Clone)]
pub(super) struct RasterTransforms {
    radii: Vec<f32>,
    reported: HashSet<usize>,
    keys: Vec<RasterInstanceKey>,
}

impl RasterTransforms {
    pub fn new(meshes: &[GpuMesh]) -> Self {
        Self::from_radii(meshes.iter().map(GpuMesh::radius).collect())
    }

    pub fn from_radii(radii: Vec<f32>) -> Self {
        Self {
            radii,
            reported: HashSet::new(),
            keys: Vec::new(),
        }
    }

    pub fn for_cache(radii: Vec<f32>, keys: &[RasterInstanceKey], previous: Option<&Self>) -> Self {
        let mut result = Self::from_radii(radii);
        if let Some(previous) = previous {
            let warned: HashSet<_> = previous
                .reported
                .iter()
                .filter_map(|&index| previous.keys.get(index))
                .collect();
            result.reported.extend(
                keys.iter()
                    .enumerate()
                    .filter_map(|(index, key)| warned.contains(key).then_some(index)),
            );
        }
        result.keys = keys.to_vec();
        result
    }

    /// Return the original transforms for shader metadata, and the invertible TLAS transforms.
    /// Both lists retain instance numbers, even where an object cannot have area.
    pub fn prepare(
        &mut self,
        instances: &[RayInstance],
    ) -> Result<(Vec<RayInstance>, Vec<RayInstance>), RayError> {
        let mut metadata = instances.to_vec();
        let mut hardware = instances.to_vec();
        for (i, instance) in instances.iter().enumerate() {
            let radius = *self.radii.get(instance.mesh).ok_or_else(|| {
                RayError::Scene("raster instance refers to an absent mesh".into())
            })?;
            match invertible(instance.transform, radius) {
                Ok(Some(transform)) => hardware[i].transform = transform,
                Ok(None) => {
                    metadata[i].mask = 0;
                    hardware[i].mask = 0;
                    hardware[i].transform = Mat4::IDENTITY;
                }
                Err(reason) => {
                    self.report_omitted(i, reason);
                    metadata[i].mask = 0;
                    metadata[i].transform = Mat4::IDENTITY;
                    hardware[i] = metadata[i];
                }
            }
        }
        Ok((metadata, hardware))
    }
    fn report_omitted(&mut self, index: usize, reason: &str) {
        if self.reported.insert(index) {
            log::warn!("Ray scene instance {index} omitted: {reason}");
        }
    }
}

/// The largest cross product of pairs of columns. For rank two its direction is the plane
/// normal; for rank one it is zero.
fn independent_normal(matrix: DMat3) -> DVec3 {
    [
        matrix.x_axis.cross(matrix.y_axis),
        matrix.y_axis.cross(matrix.z_axis),
        matrix.z_axis.cross(matrix.x_axis),
    ]
    .into_iter()
    .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
    .expect("three column pairs")
}

fn invertible(model: Mat4, radius: f32) -> Result<Option<Mat4>, &'static str> {
    if !model.is_finite() || model.row(3) != Vec4::W {
        return Err("non-finite or non-affine raster transform");
    }
    let linear = Mat3::from_mat4(model).as_dmat3();
    let scale = linear
        .x_axis
        .length()
        .max(linear.y_axis.length())
        .max(linear.z_axis.length());
    if scale == 0.0 {
        return Ok(None);
    }
    let normalized = linear / scale;
    let plane = independent_normal(normalized);
    let area = plane.length();
    if area < RELATIVE_RANK {
        return Ok(None);
    }
    if normalized.determinant().abs() > RELATIVE_RANK * area {
        return Ok(Some(model));
    }
    thicken(model, linear, normalized, plane / area, scale, radius).map(Some)
}

fn thicken(
    model: Mat4,
    linear: DMat3,
    normalized: DMat3,
    normal: DVec3,
    scale: f64,
    radius: f32,
) -> Result<Mat4, &'static str> {
    let null = independent_normal(normalized.transpose()).normalize();
    // M' = M + e n k^T. The null direction is unit length, so |e| * radius bounds
    // the displacement of every mesh vertex. Increase the existing small component
    // in the same direction in the nearly singular case.
    let size = (COLLAPSED_THICKNESS * 0.5 / f64::from(radius).max(1e-6)).min(scale * 1e-3);
    let epsilon = size.copysign(normal.dot(linear * null));
    let delta = DMat3::from_cols(
        normal * (epsilon * null.x),
        normal * (epsilon * null.y),
        normal * (epsilon * null.z),
    );
    let matrix = (linear + delta).as_mat3();
    // Extremely large scales may round the sub-bias displacement away in f32.
    // Refuse only this instance rather than feeding an invalid transform to the TLAS.
    let actual = matrix.as_dmat3() - linear;
    let bound = (actual.x_axis.length_squared()
        + actual.y_axis.length_squared()
        + actual.z_axis.length_squared())
    .sqrt()
        * f64::from(radius);
    if !matrix.is_finite() || matrix.as_dmat3().determinant() == 0.0 || bound > COLLAPSED_THICKNESS
    {
        return Err("collapsed transform cannot be represented within the shadow bias");
    }
    Ok(Mat4::from_cols(
        matrix.x_axis.extend(0.0),
        matrix.y_axis.extend(0.0),
        matrix.z_axis.extend(0.0),
        model.w_axis,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_027_flat_raster_transforms_are_regularized_relatively() {
        let tiny = Mat4::from_scale(glam::Vec3::splat(1e-9));
        assert_eq!(invertible(tiny, 2.0).expect("tiny"), Some(tiny));
        for axis in 0..3 {
            let mut scale = glam::Vec3::ONE;
            scale[axis] = 0.0;
            let flat = Mat4::from_scale(scale);
            let thick = invertible(flat, 2.0).expect("flat").expect("rank two");
            assert_ne!(Mat3::from_mat4(thick).as_dmat3().determinant(), 0.0);
            let difference = Mat3::from_mat4(thick - flat);
            assert!(difference.to_cols_array().iter().all(|v| v.abs() <= 5.1e-5));
        }
        let almost_flat = Mat4::from_scale(glam::Vec3::new(1.0, 1.0, 1e-9));
        let thick = invertible(almost_flat, 2.0)
            .expect("almost flat")
            .expect("rank two");
        assert!(thick.z_axis.z > almost_flat.z_axis.z);
        let line = Mat4::from_scale(glam::Vec3::X);
        assert!(invertible(line, 2.0).expect("line").is_none());
        assert!(invertible(Mat4::from_scale(glam::Vec3::ZERO), 2.0)
            .expect("point")
            .is_none());
    }

    #[test]
    fn req_rnd_027_nonfinite_raster_instances_are_masked_and_reported_once() {
        let mut raster = RasterTransforms {
            radii: vec![1.0],
            reported: HashSet::new(),
            keys: Vec::new(),
        };
        let mut matrix = Mat4::IDENTITY;
        matrix.x_axis.x = f32::NAN;
        let instances = [
            RayInstance::new(0, 0, matrix),
            RayInstance::new(0, 0, Mat4::IDENTITY),
        ];
        for _ in 0..2 {
            let (metadata, hardware) = raster
                .prepare(&instances)
                .expect("per-instance preparation");
            assert_eq!(metadata[0].mask, 0);
            assert_eq!(hardware[0].mask, 0);
            assert_eq!(hardware[0].transform, Mat4::IDENTITY);
            assert_eq!(hardware[1].mask, 0xff);
            assert_eq!(hardware[1].transform, Mat4::IDENTITY);
        }
        assert_eq!(raster.reported.len(), 1);
    }
}
