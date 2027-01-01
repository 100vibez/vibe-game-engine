//! Which part of the world each shadow map of the sun covers.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::culling::Frustum;
use crate::objects::Bounds;

/// Maximum number of shadow cascades supported.
pub const MAX_CASCADES: usize = 4;

/// Most reads of one map for the edge of a shadow, whatever [`CsmConfig::edge_taps`] says.
pub const MAX_EDGE_TAPS: u32 = 64;

/// Distance from the camera at which the logarithmic split begins. It is not the near
/// plane, which is much closer than anything that is worth a shadow map of its own.
const SPLIT_START: f32 = 1.0;
/// How far the depth of a shadow map goes beyond its area, along the light. What is further
/// towards the light is drawn at the beginning of the depth (`ShadowPipeline::for_sun`).
pub(super) const CASTER_DISTANCE: f32 = 100.0;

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
    /// Width of the soft edge filter in texels (1, 3 or 5), where `edge_taps` is 0.
    pub pcf_kernel_size: u32,
    /// Reads of a map for an edge that is as wide as the sun makes it (REQ-RND-173): sharp
    /// where the thing that casts the shadow touches, and wider by about 1 cm for each metre
    /// away from it, but no finer than the texels of the map. More reads make a wide edge
    /// smoother. With 0, every edge has the width of `pcf_kernel_size`.
    ///
    /// This is the number with smoothing over time, where the frames add to each other. Without
    /// it there are twice as many, since a read that misses what casts the shadow then misses it
    /// in every frame. Neither is ever more than [`MAX_EDGE_TAPS`].
    #[serde(default)]
    pub edge_taps: u32,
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
            edge_taps: 0,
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
            edge_taps: 12,
            ..Default::default()
        }
    }

    /// Creates four 2048 × 2048 cascades with a base reach of 200 m.
    #[must_use]
    pub fn high() -> Self {
        Self {
            shadow_distance: 200.0,
            edge_taps: 24,
            ..Default::default()
        }
    }

    /// Creates ultra-quality CSM settings.
    #[must_use]
    pub fn ultra() -> Self {
        Self {
            cascade_resolution: 4096,
            pcf_kernel_size: 5,
            edge_taps: 32,
            ..Default::default()
        }
    }

    /// Reads of one map for an edge, in a picture with or without smoothing over time.
    pub(super) fn edge_reads(&self, is_smoothed: bool) -> u32 {
        let reads = self.edge_taps.min(MAX_EDGE_TAPS);
        if is_smoothed {
            reads
        } else {
            (2 * reads).min(MAX_EDGE_TAPS)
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

    /// Whether a ball can throw a shadow into this map.
    #[must_use]
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        let place = self.view_proj.project_point3(center);
        let border = 1.0 + radius / self.reach;
        place.x.abs() <= border && place.y.abs() <= border
    }
}

#[cfg(test)]
mod tests;
