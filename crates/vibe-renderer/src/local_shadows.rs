//! Shadow maps for point and spot lights.
//!
//! Every shadow-casting spot light uses one layer of a depth texture array, and
//! every point light uses six, one for each direction. Layers go to the lights
//! nearest to the camera first; lights that get none are drawn without shadows.

use std::f32::consts::FRAC_PI_2;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::light::{PointLight, SpotLight};
use crate::light_uniform::LightingUniform;

/// Most shadow map layers that can be used at once, enough for four point lights.
pub const MAX_LOCAL_SHADOW_LAYERS: usize = 24;

const POINT_LIGHT_LAYERS: usize = 6;
const NEAR_PLANE: f32 = 0.05;
/// Views are slightly wider than needed, so edge filtering stays inside a layer.
const FIELD_OF_VIEW_MARGIN: f32 = 0.04;

/// Directions and up vectors of a point light's layers, in shader order.
const FACES: [(Vec3, Vec3); POINT_LIGHT_LAYERS] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::Z),
    (Vec3::Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::Y),
];

/// GPU data for sampling the shadow maps of point and spot lights.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct LocalShadowUniform {
    /// View-projection matrix of each layer.
    pub matrices: [[[f32; 4]; 4]; MAX_LOCAL_SHADOW_LAYERS],
    /// Size of a texel in UV space (x), padding (y, z, w).
    pub texel_size: [f32; 4],
}

impl LocalShadowUniform {
    /// Creates the uniform for the given layers.
    #[must_use]
    pub fn new(matrices: &[Mat4], resolution: u32) -> Self {
        let mut uniform = Self::zeroed();
        for (target, matrix) in uniform.matrices.iter_mut().zip(matrices) {
            *target = matrix.to_cols_array_2d();
        }
        uniform.texel_size[0] = 1.0 / resolution.max(1) as f32;
        uniform
    }
}

/// Assigns shadow map layers to lights and returns the matrix of each layer.
///
/// The lights must be in the order they were added to `lighting`, which gets
/// the number of each light's first layer plus one, or zero for no shadow.
pub fn assign_local_shadows(
    lighting: &mut LightingUniform,
    point_lights: &[(Vec3, PointLight)],
    spot_lights: &[(Vec3, SpotLight)],
    camera_position: Vec3,
) -> Vec<Mat4> {
    enum Caster {
        Point(usize),
        Spot(usize),
    }

    let points = point_lights
        .iter()
        .take(lighting.num_point as usize)
        .enumerate()
        .filter(|(_, (_, light))| light.cast_shadows)
        .map(|(index, (position, _))| (*position, Caster::Point(index)));
    let spots = spot_lights
        .iter()
        .take(lighting.num_spot as usize)
        .enumerate()
        .filter(|(_, (_, light))| light.cast_shadows)
        .map(|(index, (position, _))| (*position, Caster::Spot(index)));
    let mut casters: Vec<_> = points.chain(spots).collect();
    casters.sort_by(|(a, _), (b, _)| {
        camera_position
            .distance_squared(*a)
            .total_cmp(&camera_position.distance_squared(*b))
    });

    let mut matrices = Vec::new();
    for (position, caster) in casters {
        let first_layer = (matrices.len() + 1) as f32;
        let free = MAX_LOCAL_SHADOW_LAYERS - matrices.len();
        match caster {
            Caster::Point(index) if free >= POINT_LIGHT_LAYERS => {
                lighting.point_lights[index].color[3] = first_layer;
                matrices.extend(point_light_matrices(position, point_lights[index].1.range));
            }
            Caster::Spot(index) if free >= 1 => {
                lighting.spot_lights[index].params[2] = first_layer;
                matrices.push(spot_light_matrix(position, &spot_lights[index].1));
            }
            _ => log::debug!("No shadow map layers left for a light at {position}"),
        }
    }
    matrices
}

fn projection(field_of_view: f32, range: f32) -> Mat4 {
    Mat4::perspective_rh(
        field_of_view + FIELD_OF_VIEW_MARGIN,
        1.0,
        NEAR_PLANE,
        range.max(NEAR_PLANE * 2.0),
    )
}

fn point_light_matrices(position: Vec3, range: f32) -> [Mat4; POINT_LIGHT_LAYERS] {
    let projection = projection(FRAC_PI_2, range);
    FACES.map(|(direction, up)| projection * Mat4::look_to_rh(position, direction, up))
}

fn spot_light_matrix(position: Vec3, light: &SpotLight) -> Mat4 {
    let direction = light.direction.normalize_or(Vec3::NEG_Y);
    let up = if direction.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let field_of_view = (light.outer_angle * 2.0).clamp(0.02, 3.0);
    projection(field_of_view, light.range) * Mat4::look_to_rh(position, direction, up)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light_uniform::{PointLightUniform, SpotLightUniform};

    fn lighting(points: &[(Vec3, PointLight)], spots: &[(Vec3, SpotLight)]) -> LightingUniform {
        let mut lighting = LightingUniform::new();
        for (position, light) in points {
            lighting.add_point_light(PointLightUniform::from_component(light, *position));
        }
        for (position, light) in spots {
            lighting.add_spot_light(SpotLightUniform::from_component(light, *position));
        }
        lighting
    }

    #[test]
    fn point_light_layers_cover_every_direction() {
        let matrices = point_light_matrices(Vec3::ONE, 10.0);
        for (matrix, (direction, _)) in matrices.iter().zip(FACES) {
            let ndc = matrix.project_point3(Vec3::ONE + direction * 5.0);
            assert!(
                ndc.x.abs() < 1e-5 && ndc.y.abs() < 1e-5,
                "{direction}: {ndc}"
            );
            assert!((0.0..1.0).contains(&ndc.z), "{direction}: {ndc}");
        }
    }

    #[test]
    fn only_casters_get_layers() {
        let points = [
            (Vec3::ZERO, PointLight::new(Vec3::ONE, 5.0)),
            (Vec3::X, PointLight::new(Vec3::ONE, 5.0).with_shadows(true)),
        ];
        let spot = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 5.0, 0.5).with_shadows(true);
        let spots = [(Vec3::X * 2.0, spot)];
        let mut lighting = lighting(&points, &spots);
        let matrices = assign_local_shadows(&mut lighting, &points, &spots, Vec3::ZERO);

        assert_eq!(matrices.len(), 7);
        assert_eq!(lighting.point_lights[0].color[3], 0.0);
        assert_eq!(lighting.point_lights[1].color[3], 1.0);
        assert_eq!(lighting.spot_lights[0].params[2], 7.0);
    }

    #[test]
    fn nearest_lights_win_when_layers_run_out() {
        let points: Vec<_> = (0..6)
            .map(|i| {
                let light = PointLight::new(Vec3::ONE, 5.0).with_shadows(true);
                (Vec3::X * (10.0 - i as f32), light)
            })
            .collect();
        let mut lighting = lighting(&points, &[]);
        let matrices = assign_local_shadows(&mut lighting, &points, &[], Vec3::ZERO);

        assert_eq!(matrices.len(), MAX_LOCAL_SHADOW_LAYERS);
        assert_eq!(lighting.point_lights[0].color[3], 0.0);
        assert_eq!(lighting.point_lights[5].color[3], 1.0);
    }
}
