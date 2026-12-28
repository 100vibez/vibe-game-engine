//! Which part of the world each shadow map of the sun covers.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::culling::Frustum;
use crate::objects::{Bounds, Viewer};

/// Maximum number of shadow cascades supported.
pub const MAX_CASCADES: usize = 4;

/// Distance from the camera at which the logarithmic split begins. It is not the near
/// plane, which is much closer than anything that is worth a shadow map of its own.
const SPLIT_START: f32 = 1.0;
/// How far the depth of a shadow map goes beyond its area, along the light. What is further
/// towards the light is drawn at the beginning of the depth (`ShadowPipeline::for_sun`).
const CASTER_DISTANCE: f32 = 100.0;

/// Shadow maps for the first directional light that requests shadows.
///
/// Select `SunShadows::Cascades` to use these settings.
/// [`RenderConfig::default`](crate::RenderConfig::default) leaves sun shadows off.
/// [`CsmConfig::default`] gives four 2048 × 2048 maps with a base reach of 500 m.
/// See the [quality tiers](https://docs-next.vibe-engine.com/rendering/shadows#directional-lights).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CsmConfig {
    /// Number of cascades, up to four. Zero disables the maps.
    pub cascade_count: u32,
    /// Base reach in metres. The engine takes the smaller of this and
    /// [`DirectionalLight::shadow_distance`](crate::DirectionalLight::shadow_distance)
    /// before adjusting the reach for distant or orthographic cameras.
    pub shadow_distance: f32,
    /// How the distance is shared out. With 0, all cascades reach equally far beyond the
    /// one before. With 1, each reaches a fixed factor further.
    pub split_lambda: f32,
    /// Width and height of each square map in pixels. Defaults to 2048.
    pub cascade_resolution: u32,
    /// Offset towards the light for the shadow comparison, in metres (default 0.01).
    /// The renderer converts it to the depth units of each map to reduce self-shadowing.
    pub depth_bias: f32,
    /// Steepest surface, as depth over width, that is still handled exactly. Steeper
    /// ones can shadow themselves.
    pub max_slope: f32,
    /// Mixes neighbouring cascades, so that there is no visible line between them.
    pub blend_enabled: bool,
    /// Width of the soft edge filter in texels (1, 3 or 5).
    pub pcf_kernel_size: u32,
}

impl Default for CsmConfig {
    fn default() -> Self {
        Self {
            cascade_count: 4,
            shadow_distance: 500.0,
            split_lambda: 0.9,
            cascade_resolution: 2048,
            depth_bias: 0.01,
            max_slope: 10.0,
            blend_enabled: true,
            pcf_kernel_size: 3,
        }
    }
}

impl CsmConfig {
    /// Creates a disabled CSM configuration.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            cascade_count: 0,
            ..Default::default()
        }
    }

    /// Creates low-quality CSM settings.
    #[must_use]
    pub fn low() -> Self {
        Self {
            cascade_count: 1,
            shadow_distance: 50.0,
            cascade_resolution: 1024,
            blend_enabled: false,
            ..Default::default()
        }
    }

    /// Creates medium-quality CSM settings.
    #[must_use]
    pub fn medium() -> Self {
        Self {
            cascade_count: 2,
            shadow_distance: 100.0,
            ..Default::default()
        }
    }

    /// Creates four 2048 × 2048 cascades with a base reach of 200 m.
    #[must_use]
    pub fn high() -> Self {
        Self {
            shadow_distance: 200.0,
            ..Default::default()
        }
    }

    /// Creates ultra-quality CSM settings.
    #[must_use]
    pub fn ultra() -> Self {
        Self {
            cascade_resolution: 4096,
            pcf_kernel_size: 5,
            ..Default::default()
        }
    }

    /// Distance from the camera that each cascade reaches. Without a distance, there are none.
    #[must_use]
    pub fn reaches(&self) -> Vec<f32> {
        let count = self.cascade_count.min(MAX_CASCADES as u32);
        let end = self.shadow_distance;
        if end.is_nan() || end <= 0.0 {
            return Vec::new();
        }
        let start = SPLIT_START.min(end);
        (1..=count)
            .map(|i| {
                let part = i as f32 / count as f32;
                let even = start + (end - start) * part;
                let growing = start * (end / start).powf(part);
                even + (growing - even) * self.split_lambda
            })
            .collect()
    }
}

/// The place that the cascades of a camera are centred on (REQ-RND-006, criterion 5).
///
/// It is the position `eye` of a camera with perspective. An orthographic camera shows the
/// same picture from anywhere along its view axis, so its cascades are centred on that axis,
/// at the depth of the nearest middle of an object that the view shows: no nearer than the
/// near plane, and no further than the far plane. Without such an object it is at the near
/// plane. `shown` are the bounds of the objects in the world, as middle and radius.
pub(crate) fn cascade_center(
    eye: Vec3,
    (view, projection): (&Mat4, &Mat4),
    (near, far): (f32, f32),
    shown: impl IntoIterator<Item = (Vec3, f32)>,
) -> Vec3 {
    // Only a projection with perspective divides by the depth.
    if projection.z_axis.w != 0.0 {
        return eye;
    }
    let frustum = Frustum::from_view_proj(&(*projection * *view));
    let nearest = shown
        .into_iter()
        .filter(|&(middle, radius)| frustum.intersects_sphere(middle, radius))
        .map(|(middle, _)| -view.transform_point3(middle).z)
        .fold(f32::INFINITY, f32::min);
    let depth = if nearest.is_finite() {
        nearest.min(far).max(near)
    } else {
        near
    };
    view.inverse().transform_point3(Vec3::NEG_Z * depth)
}

/// How many times further than the settings say the cascades of a camera reach
/// (REQ-RND-072, ADR-0117). It is 1 for a camera in the scene.
///
/// A camera with perspective that is further from the box of every object than the first
/// cascade reaches would waste the cascades on the air around it. It gets the cascades of a
/// camera that stands as far as the first cascade reaches, scaled with its distance: the
/// first cascade then reaches the nearest object, and a shadow texel covers as many pixels
/// at each distance as it does for that camera. A single cascade, which reaches as far as
/// the settings say, is scaled from half of that, so that it reaches beyond the nearest
/// object. An orthographic camera shows the same from anywhere along its axis, and its
/// pixels are equally large everywhere: its cascades reach at least to the corners of its
/// picture. Neither reaches beyond the far plane, unless the settings already do.
/// `objects` are the bounds of all objects in the world.
pub(crate) fn reach_scale(
    config: &CsmConfig,
    (eye, projection): (Vec3, &Mat4),
    far: f32,
    objects: impl IntoIterator<Item = Bounds>,
) -> f32 {
    let distance = config.shadow_distance;
    let Some(&first) = config.reaches().first() else {
        return 1.0;
    };
    let wanted = if projection.z_axis.w != 0.0 {
        let nearest = objects
            .into_iter()
            .map(|bounds| bounds.box_distance(eye))
            .fold(f32::INFINITY, f32::min);
        nearest / first.min(distance / 2.0)
    } else {
        // An orthographic projection maps half of the picture's width and height to 1.
        let corner = Vec2::new(projection.x_axis.x, projection.y_axis.y).recip();
        corner.length() / distance
    };
    // Without objects, there is nothing to reach.
    let wanted = if wanted.is_finite() { wanted } else { 1.0 };
    wanted.min(far / distance).max(1.0)
}

/// A shadow map of the sun, around a place.
///
/// It covers all directions around the camera, so that it stays valid when the camera
/// turns, and for a while when it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cascade {
    /// From the world to the shadow map.
    pub view_proj: Mat4,
    /// Place that the map is centred on.
    pub center: Vec3,
    /// Distance from the centre to the border of the map.
    pub reach: f32,
    /// Size of a texel in world units.
    pub texel: f32,
}

impl Cascade {
    /// Fits a shadow map around a place. `to_light` is the direction to the light.
    #[must_use]
    pub fn new(center: Vec3, reach: f32, to_light: Vec3, resolution: u32) -> Self {
        // A light that points straight up or down needs another up vector.
        let up = if to_light.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let light_view = look_to_mat4(Vec3::ZERO, -to_light, up);
        let texel = 2.0 * reach / resolution as f32;

        // Move the map in whole texels, in a light space that is fixed in the world.
        // Every texel then covers the same spot whenever the map is made again, which
        // keeps shadow edges from crawling while the camera moves.
        let place = light_view.transform_point3(center);
        let x = (place.x / texel).round() * texel;
        let y = (place.y / texel).round() * texel;
        let light_proj = directx::orthographic(
            x - reach,
            x + reach,
            y - reach,
            y + reach,
            -place.z - reach - CASTER_DISTANCE,
            -place.z + reach + CASTER_DISTANCE,
        );
        Self {
            view_proj: light_proj * light_view,
            center,
            reach,
            texel,
        }
    }

    /// Who asks for the levels of detail in this map. It depends on the map alone, so a map that
    /// is kept shows the levels that a new one would.
    #[must_use]
    pub fn viewer(&self) -> Viewer {
        Viewer::SunMap {
            reach: self.reach,
            texel: self.texel,
        }
    }

    /// Whether a ball can throw a shadow into this map.
    #[must_use]
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        let place = self.view_proj.project_point3(center);
        let border = 1.0 + radius / self.reach;
        place.x.abs() <= border && place.y.abs() <= border
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascades_reach_further_one_after_the_other() {
        for config in [CsmConfig::medium(), CsmConfig::high(), CsmConfig::ultra()] {
            let reaches = config.reaches();
            assert_eq!(reaches.len(), config.cascade_count as usize);
            assert!(reaches.windows(2).all(|pair| pair[0] < pair[1]));
            assert!((reaches[reaches.len() - 1] - config.shadow_distance).abs() < 0.01);
        }
        assert!(CsmConfig::disabled().reaches().is_empty());
    }

    // REQ-RND-006
    #[test]
    fn shadow_texels_stay_fixed_in_the_world() {
        // If a point keeps its place inside a texel, shadow edges do not crawl
        // while the camera moves.
        let point = Vec3::new(1.0, 0.0, -3.0);
        let light = Vec3::new(0.5, 1.0, 0.3).normalize();
        let config = CsmConfig::high();
        for reach in config.reaches() {
            let texels = |eye: Vec3| {
                let cascade = Cascade::new(eye, reach, light, config.cascade_resolution);
                let place = cascade.view_proj.project_point3(point).truncate();
                (place * 0.5 + 0.5) * config.cascade_resolution as f32
            };
            let reference = texels(Vec3::Y * 2.0);
            for step in 1..20 {
                let eye = Vec3::new(0.013 * step as f32, 2.0, 0.007 * step as f32);
                let shift = texels(eye) - reference;
                let error = (shift - shift.round()).abs().max_element();
                assert!(error < 0.05, "reach {reach}, step {step}: {error} texels");
            }
        }
    }

    /// The view and the projection of a camera at `eye` that looks along -Z.
    fn camera(eye: Vec3, orthographic: bool) -> (Mat4, Mat4) {
        let view = look_to_mat4(eye, Vec3::NEG_Z, Vec3::Y);
        let projection = if orthographic {
            directx::orthographic(-8.0, 8.0, -4.5, 4.5, 0.1, 1000.0)
        } else {
            directx::perspective(1.0, 16.0 / 9.0, 0.1, 1000.0)
        };
        (view, projection)
    }

    // REQ-RND-006, criterion 5
    #[test]
    fn orthographic_cascades_are_centred_where_the_view_meets_the_scene() {
        // A floor, a box in front of it, and a box beside the view, which does not count.
        let shown = [
            (Vec3::ZERO, 40.0),
            (Vec3::new(1.0, 2.0, 3.0), 1.5),
            (Vec3::new(50.0, 0.0, 10.0), 1.0),
        ];
        for back in [10.0, 20.0, 200.0] {
            let (view, projection) = camera(Vec3::new(0.0, 0.0, back), true);
            let eye = Vec3::new(0.0, 0.0, back);
            let center = cascade_center(eye, (&view, &projection), (0.1, 1000.0), shown);
            assert!(
                center.distance(Vec3::new(0.0, 0.0, 3.0)) < 1e-3,
                "{back}: {center}"
            );
        }
    }

    // REQ-RND-006, criterion 5
    #[test]
    fn orthographic_cascades_without_a_shown_object_are_centred_at_the_near_plane() {
        let eye = Vec3::new(0.0, 0.0, 200.0);
        let (view, projection) = camera(eye, true);
        let planes = (0.1, 1000.0);
        let beside = [(Vec3::new(50.0, 0.0, 0.0), 1.0)];
        for shown in [&beside[..], &[]] {
            let center = cascade_center(eye, (&view, &projection), planes, shown.iter().copied());
            assert!(
                center.distance(Vec3::new(0.0, 0.0, 199.9)) < 1e-3,
                "{center}"
            );
        }
        // The middle of an object that reaches into the view from behind the near plane.
        let behind = [(Vec3::new(0.0, 0.0, 201.0), 2.0)];
        let center = cascade_center(eye, (&view, &projection), planes, behind);
        assert!(
            center.distance(Vec3::new(0.0, 0.0, 199.9)) < 1e-3,
            "{center}"
        );
    }

    #[test]
    fn perspective_cascades_are_centred_on_the_camera() {
        let eye = Vec3::new(0.0, 0.0, 200.0);
        let (view, projection) = camera(eye, false);
        let shown = [(Vec3::ZERO, 1.0)];
        assert_eq!(
            cascade_center(eye, (&view, &projection), (0.1, 1000.0), shown),
            eye
        );
    }

    /// The floor of a new scene of the editor, 2000 m wide with its top at 0, and boxes on it
    /// up to 4 m high.
    fn floor_with_boxes() -> [Bounds; 3] {
        let slab = |center: Vec3, size: Vec3| Bounds {
            center,
            radius: size.length() / 2.0,
            half_size: size / 2.0,
        };
        [
            slab(Vec3::new(0.0, -0.05, 0.0), Vec3::new(2000.0, 0.1, 2000.0)),
            slab(Vec3::new(10.0, 2.0, -10.0), Vec3::new(3.0, 4.0, 3.0)),
            slab(Vec3::new(-8.0, 1.5, -6.0), Vec3::new(10.0, 3.0, 0.5)),
        ]
    }

    /// The distance from `eye` to the nearest box of `floor_with_boxes`.
    fn nearest(eye: Vec3) -> f32 {
        floor_with_boxes()
            .map(|bounds| bounds.box_distance(eye))
            .into_iter()
            .fold(f32::INFINITY, f32::min)
    }

    fn scale_at(config: &CsmConfig, eye: Vec3, orthographic: bool) -> f32 {
        let (_, projection) = camera(eye, orthographic);
        reach_scale(config, (eye, &projection), 1000.0, floor_with_boxes())
    }

    // REQ-RND-072, criterion 1
    #[test]
    fn a_camera_near_the_scene_keeps_the_reaches_of_the_settings() {
        for config in [CsmConfig::low(), CsmConfig::medium(), CsmConfig::high()] {
            let first = config.reaches()[0].min(config.shadow_distance / 2.0);
            for height in [0.5, 1.7, first] {
                let eye = Vec3::new(3.0, height, 4.0);
                assert_eq!(scale_at(&config, eye, false), 1.0, "{height}");
            }
            // Inside the box of an object, and beside a wall.
            let beside = Vec3::new(-8.0, 2.0, -5.75 + 0.5 * first);
            for eye in [Vec3::new(10.0, 3.0, -10.0), beside] {
                assert_eq!(scale_at(&config, eye, false), 1.0, "{eye}");
            }
        }
    }

    // REQ-RND-072, criterion 2
    #[test]
    fn the_first_cascade_of_a_high_camera_reaches_the_nearest_object() {
        // The distances of the sun of the Courtyard and of a new scene.
        for shadow_distance in [40.0, 50.0] {
            let config = CsmConfig {
                shadow_distance,
                ..CsmConfig::high()
            };
            for height in [15.0, 30.0, 60.0] {
                let eye = Vec3::new(0.0, height, 0.0);
                let scale = scale_at(&config, eye, false);
                let reaches: Vec<f32> = config.reaches().iter().map(|r| r * scale).collect();
                let nearest = nearest(eye);
                assert!((reaches[0] - nearest).abs() < 1e-3, "{height}: {reaches:?}");
                // The ground straight below and 1.5 times as far away has shadows.
                assert!(reaches[3] > 1.5 * height, "{height}: {reaches:?}");
            }
        }
    }

    // REQ-RND-072, criterion 2
    #[test]
    fn a_single_cascade_of_a_high_camera_reaches_beyond_the_nearest_object() {
        let config = CsmConfig::low();
        let eye = Vec3::new(0.0, 104.0, 0.0);
        let reach = config.reaches()[0] * scale_at(&config, eye, false);
        assert!((reach - 2.0 * nearest(eye)).abs() < 1e-3, "{reach}");
    }

    // REQ-RND-072, criterion 3
    #[test]
    fn cascades_reach_no_further_than_the_far_plane() {
        let config = CsmConfig {
            shadow_distance: 50.0,
            ..CsmConfig::high()
        };
        let eye = Vec3::new(0.0, 5000.0, 0.0);
        assert_eq!(scale_at(&config, eye, false), 1000.0 / 50.0);
        // Settings that reach further already are kept.
        let far = CsmConfig {
            shadow_distance: 2000.0,
            ..config
        };
        assert_eq!(scale_at(&far, eye, false), 1.0);
    }

    // REQ-RND-072, criterion 4
    #[test]
    fn the_cascades_of_an_orthographic_camera_reach_the_corners_of_its_picture() {
        // The picture of `camera` is 16 × 9 units, 9.18 from its middle to a corner.
        let corner = Vec2::new(8.0, 4.5).length();
        let short = CsmConfig {
            shadow_distance: 4.0,
            ..CsmConfig::high()
        };
        let scale = scale_at(&short, Vec3::new(0.0, 0.0, 200.0), true);
        assert!((scale * 4.0 - corner).abs() < 1e-3, "{scale}");
        assert_eq!(scale_at(&CsmConfig::high(), Vec3::Z * 200.0, true), 1.0);
    }

    #[test]
    fn objects_beside_the_map_throw_no_shadow_into_it() {
        let cascade = Cascade::new(Vec3::ZERO, 10.0, Vec3::Y, 1024);
        assert!(cascade.sees(Vec3::new(0.0, 50.0, 0.0), 1.0));
        assert!(cascade.sees(Vec3::new(10.5, 0.0, 0.0), 1.0));
        assert!(!cascade.sees(Vec3::new(11.5, 0.0, 0.0), 1.0));
    }

    #[test]
    fn no_distance_means_no_cascades() {
        for shadow_distance in [0.0, -1.0, f32::NAN] {
            let config = CsmConfig {
                shadow_distance,
                ..Default::default()
            };
            assert!(config.reaches().is_empty(), "{shadow_distance}");
        }
    }
}
