//! Shadow maps for point and spot lights.
//!
//! Every shadow-casting spot light uses one layer of a depth texture array, and
//! every point light uses six, one for each direction. Layers go to the lights
//! nearest to the camera first; lights that get none are drawn without shadows.
//! For an orthographic camera, nearest is nearest to the line of its view.

use std::f32::consts::FRAC_PI_2;

use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3};

use crate::light::{PointLight, SpotLight};
use crate::light_uniform::LampUniform;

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
/// `lamps` has the point lights first and then the spot lights, in the same order. It gets
/// the number of each light's first layer plus one, or zero for no shadow.
///
/// Layers go first to the lights nearest to the camera: to its position in perspective, and
/// to the line of its view for an orthographic camera, whose view is `parallel`. How far back
/// such a camera stands then changes nothing (REQ-RND-058).
pub fn assign_local_shadows(
    lamps: &mut [LampUniform],
    point_lights: &[(Vec3, PointLight)],
    spot_lights: &[(Vec3, SpotLight)],
    camera_position: Vec3,
    parallel: Option<Vec3>,
) -> Vec<Mat4> {
    enum Caster {
        Point(usize),
        Spot(usize),
    }

    let points = point_lights
        .iter()
        .enumerate()
        .filter(|(_, (_, light))| light.cast_shadows)
        .map(|(index, (position, _))| (*position, Caster::Point(index)));
    let spots = spot_lights
        .iter()
        .enumerate()
        .filter(|(_, (_, light))| light.cast_shadows)
        .map(|(index, (position, _))| (*position, Caster::Spot(index)));
    let mut casters: Vec<_> = points.chain(spots).collect();
    let distance = |place: Vec3| match parallel {
        Some(along) => (place - camera_position)
            .reject_from(along)
            .length_squared(),
        None => camera_position.distance_squared(place),
    };
    casters.sort_by(|(a, _), (b, _)| distance(*a).total_cmp(&distance(*b)));

    let mut matrices = Vec::new();
    for (position, caster) in casters {
        let first_layer = (matrices.len() + 1) as f32;
        let free = MAX_LOCAL_SHADOW_LAYERS - matrices.len();
        match caster {
            Caster::Point(index) if free >= POINT_LIGHT_LAYERS => {
                lamps[index].color[3] = first_layer;
                matrices.extend(point_light_matrices(position, point_lights[index].1.range));
            }
            Caster::Spot(index) if free >= 1 => {
                lamps[point_lights.len() + index].color[3] = first_layer;
                matrices.push(spot_light_matrix(position, &spot_lights[index].1));
            }
            _ => log::debug!("No shadow map layers left for a light at {position}"),
        }
    }
    matrices
}

/// How many layers the shadow maps need, now and when the camera moves, if a frame uses `used`.
///
/// A light is left out only when fewer layers are free than a point light needs. Another place
/// of the camera then lets other lights in, which may fill all layers.
pub(crate) fn layers_to_keep(used: usize) -> usize {
    if used > MAX_LOCAL_SHADOW_LAYERS - POINT_LIGHT_LAYERS {
        MAX_LOCAL_SHADOW_LAYERS
    } else {
        used
    }
}

fn projection(field_of_view: f32, range: f32) -> Mat4 {
    directx::perspective(
        field_of_view + FIELD_OF_VIEW_MARGIN,
        1.0,
        NEAR_PLANE,
        range.max(NEAR_PLANE * 2.0),
    )
}

fn point_light_matrices(position: Vec3, range: f32) -> [Mat4; POINT_LIGHT_LAYERS] {
    let projection = projection(FRAC_PI_2, range);
    FACES.map(|(direction, up)| projection * look_to_mat4(position, direction, up))
}

fn spot_light_matrix(position: Vec3, light: &SpotLight) -> Mat4 {
    let direction = light.direction.normalize_or(Vec3::NEG_Y);
    let up = if direction.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let field_of_view = (light.outer_angle * 2.0).clamp(0.02, 3.0);
    projection(field_of_view, light.range) * look_to_mat4(position, direction, up)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamps(points: &[(Vec3, PointLight)], spots: &[(Vec3, SpotLight)]) -> Vec<LampUniform> {
        let points = points.iter().map(|(p, l)| LampUniform::from_point(l, *p));
        let spots = spots.iter().map(|(p, l)| LampUniform::from_spot(l, *p));
        points.chain(spots).collect()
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
        let mut lamps = lamps(&points, &spots);
        let matrices = assign_local_shadows(&mut lamps, &points, &spots, Vec3::ZERO, None);

        assert_eq!(matrices.len(), 7);
        assert_eq!(lamps[0].color[3], 0.0);
        assert_eq!(lamps[1].color[3], 1.0);
        assert_eq!(lamps[2].color[3], 7.0);
    }

    #[test]
    fn maps_are_made_for_all_layers_once_a_light_may_be_left_out() {
        assert_eq!(layers_to_keep(0), 0);
        assert_eq!(layers_to_keep(18), 18, "another point light would fit");
        assert_eq!(layers_to_keep(19), MAX_LOCAL_SHADOW_LAYERS);
        assert_eq!(layers_to_keep(24), MAX_LOCAL_SHADOW_LAYERS);
    }

    #[test]
    fn nearest_lights_win_when_layers_run_out() {
        let points: Vec<_> = (0..6)
            .map(|i| {
                let light = PointLight::new(Vec3::ONE, 5.0).with_shadows(true);
                (Vec3::X * (10.0 - i as f32), light)
            })
            .collect();
        let mut lamps = lamps(&points, &[]);
        let matrices = assign_local_shadows(&mut lamps, &points, &[], Vec3::ZERO, None);

        assert_eq!(matrices.len(), MAX_LOCAL_SHADOW_LAYERS);
        assert_eq!(lamps[0].color[3], 0.0);
        assert_eq!(lamps[5].color[3], 1.0);
    }

    // REQ-RND-058, criterion 8
    #[test]
    fn req_rnd_058_an_orthographic_camera_gives_the_same_lights_layers_from_any_distance() {
        // Six point lights for four places: two in the middle of the view, deep in the scene,
        // and four to the side, near the camera.
        let places = [
            Vec3::new(0.0, 0.0, -20.0),
            Vec3::new(1.0, 0.0, -25.0),
            Vec3::new(6.0, 0.0, 3.0),
            Vec3::new(-6.0, 0.0, 3.0),
            Vec3::new(0.0, 6.0, 3.0),
            Vec3::new(0.0, -6.0, 3.0),
        ];
        let light = PointLight::new(Vec3::ONE, 5.0).with_shadows(true);
        let points = places.map(|place| (place, light.clone()));
        let layers = |back: f32| {
            let mut lamps = lamps(&points, &[]);
            let eye = Vec3::Z * back;
            assign_local_shadows(&mut lamps, &points, &[], eye, Some(Vec3::Z));
            lamps
                .iter()
                .map(|lamp| lamp.color[3] > 0.0)
                .collect::<Vec<_>>()
        };
        let near = layers(10.0);
        assert_eq!(
            &near[..2],
            [true, true],
            "the middle of the view comes first"
        );
        assert_eq!(layers(500.0), near);
    }
}
