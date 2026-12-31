//! Lights as the shaders read them.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::body_shade::{BodyUniform, MAX_BODIES};
use crate::light::{DirectionalLight, PointLight, SpotLight};
use crate::light_clusters::ClusterUniform;

/// Range of a lamp without a limit. With larger numbers, distances cannot be calculated.
const MAX_RANGE: f32 = 1e6;

/// Most directional lights in a scene.
pub const MAX_DIRECTIONAL_LIGHTS: usize = 4;

/// A directional light.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct DirectionalLightUniform {
    /// Direction that the light shines in (xyz).
    pub direction: [f32; 4],
    /// Colour times intensity (rgb).
    pub color: [f32; 4],
}

impl DirectionalLightUniform {
    /// Creates it from its parts.
    #[must_use]
    pub fn from_components(direction: Vec3, color: Vec3, intensity: f32) -> Self {
        Self {
            direction: direction.normalize_or_zero().extend(0.0).to_array(),
            color: (color * intensity).extend(0.0).to_array(),
        }
    }

    /// Creates it from the component.
    #[must_use]
    pub fn from_component(light: &DirectionalLight) -> Self {
        Self::from_components(light.direction, light.color, light.intensity)
    }
}

/// A point or spot light. A point light is a spot light with a cone of all directions.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct LampUniform {
    /// Place (xyz) and range (w).
    pub position: [f32; 4],
    /// Direction of the cone (xyz) and emitting radius in metres (w).
    pub direction: [f32; 4],
    /// Colour times intensity (rgb), and the number of the first shadow map plus one (w), or
    /// 0 for none.
    pub color: [f32; 4],
    /// Cosines of the inner (x) and outer (y) angle of the cone, 1 for a lamp with a shadow map
    /// for each of six directions (z), and the number of its set of casters that it shines
    /// through plus one, or 0 for none (w, `PassResources::lamp_exclusions`).
    pub cone: [f32; 4],
}

impl LampUniform {
    /// Creates it from a point light at a place in the world.
    #[must_use]
    pub fn from_point(light: &PointLight, position: Vec3) -> Self {
        Self {
            position: position.extend(light.range.min(MAX_RANGE)).to_array(),
            direction: [0.0, -1.0, 0.0, lamp_radius(light.radius)],
            color: (light.color * light.intensity).extend(0.0).to_array(),
            // No angle has such a cosine, so all are inside.
            cone: [-1.0, -2.0, 1.0, 0.0],
        }
    }

    /// Creates it from a spot light at a place in the world.
    #[must_use]
    pub fn from_spot(light: &SpotLight, position: Vec3) -> Self {
        let (inner, outer) = (light.inner_angle.cos(), light.outer_angle.cos());
        Self {
            position: position.extend(light.range.min(MAX_RANGE)).to_array(),
            direction: light
                .direction
                .normalize_or_zero()
                .extend(lamp_radius(light.radius))
                .to_array(),
            color: (light.color * light.intensity).extend(0.0).to_array(),
            cone: [inner, outer, 0.0, 0.0],
        }
    }

    /// Middle and radius of a ball that contains everything the lamp reaches.
    #[must_use]
    pub fn bounds(&self) -> (Vec3, f32) {
        let [x, y, z, range] = self.position;
        let (place, direction) = (Vec3::new(x, y, z), Vec3::from_slice(&self.direction[..3]));
        // The wider of the two, in case they are the wrong way round.
        let outer = self.cone[0].min(self.cone[1]);
        if outer <= 0.0 {
            (place, range)
        } else if outer < std::f32::consts::FRAC_1_SQRT_2 {
            // The ball around the round end of the cone.
            let radius = range * (1.0 - outer * outer).sqrt();
            (place + direction * range * outer, radius)
        } else {
            // The ball through the tip and the edge of the end.
            let radius = range / (2.0 * outer);
            (place + direction * radius, radius)
        }
    }
}

fn lamp_radius(radius: f32) -> f32 {
    if radius.is_finite() {
        radius.max(0.0)
    } else {
        0.0
    }
}

/// The light of the whole scene, without its lamps.
///
/// Must match `LightingUniform` in `lights.wgsl` and `probe_trace.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct LightingUniform {
    /// Ambient colour times intensity (rgb).
    pub ambient_color: [f32; 4],
    /// The first `num_directional` are used.
    pub directional_lights: [DirectionalLightUniform; MAX_DIRECTIONAL_LIGHTS],
    /// Number of directional lights.
    pub num_directional: u32,
    /// Number of lamps.
    pub num_lamps: u32,
    /// The factor that all light was multiplied by, from the exposure of the camera. The
    /// shaders multiply the glow of materials by it (ADR-0040).
    pub exposure: f32,
    /// Number of bodies.
    pub num_bodies: u32,
    /// How the lists of lamps for parts of the view are ordered.
    pub clusters: ClusterUniform,
    /// The boxes of bodies; the first `num_bodies` are used.
    pub bodies: [BodyUniform; MAX_BODIES],
}

impl LightingUniform {
    /// The bytes that the shaders read: all but the boxes after the first `num_bodies`, so that a
    /// scene without a body sends nothing for them. A buffer for them has the size of the whole.
    #[must_use]
    pub fn in_use(&self) -> &[u8] {
        let unused = MAX_BODIES.saturating_sub(self.num_bodies as usize);
        let bytes = bytemuck::bytes_of(self);
        &bytes[..bytes.len() - unused * size_of::<BodyUniform>()]
    }
}

/// All lights of a scene.
#[derive(Clone, Debug)]
pub struct Lighting {
    /// Ambient and directional light.
    pub uniform: LightingUniform,
    /// Point and spot lights, as many as there are.
    pub lamps: Vec<LampUniform>,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::new()
    }
}

impl Lighting {
    /// Creates the light of a dark scene.
    #[must_use]
    pub fn new() -> Self {
        let mut uniform = LightingUniform::zeroed();
        uniform.exposure = 1.0;
        Self {
            uniform,
            lamps: Vec::new(),
        }
    }

    /// Multiplies all light by `exposure`, the factor of the exposure of the camera, so that
    /// the picture holds the light as the sensor of the camera receives it (ADR-0040).
    pub fn expose(&mut self, exposure: f32) {
        let uniform = &mut self.uniform;
        let scale = |rgb: &mut [f32; 4]| rgb[..3].iter_mut().for_each(|part| *part *= exposure);
        scale(&mut uniform.ambient_color);
        for light in &mut uniform.directional_lights {
            scale(&mut light.color);
        }
        for lamp in &mut self.lamps {
            scale(&mut lamp.color);
        }
        uniform.exposure *= exposure;
    }

    /// The first directional light, which casts the shadows: the direction towards it, and
    /// the illuminance that it gives, as the luminance of its colour times its intensity.
    #[must_use]
    pub fn sun(&self) -> Option<(Vec3, f32)> {
        if self.uniform.num_directional == 0 {
            return None;
        }
        let light = &self.uniform.directional_lights[0];
        let towards = -Vec3::from_slice(&light.direction[..3]);
        let illuminance =
            Vec3::from_slice(&light.color[..3]).dot(Vec3::new(0.2126, 0.7152, 0.0722));
        Some((towards, illuminance))
    }

    /// Sets the light that is everywhere.
    pub fn set_ambient(&mut self, color: Vec3, intensity: f32) {
        self.uniform.ambient_color = (color * intensity).extend(1.0).to_array();
    }

    /// Adds a directional light. Returns whether there was room for it.
    pub fn add_directional_light(&mut self, light: DirectionalLightUniform) -> bool {
        let index = self.uniform.num_directional as usize;
        let Some(slot) = self.uniform.directional_lights.get_mut(index) else {
            return false;
        };
        *slot = light;
        self.uniform.num_directional += 1;
        true
    }

    /// Sets the boxes of bodies, of which there is room for [`MAX_BODIES`].
    pub fn set_bodies(&mut self, bodies: &[BodyUniform]) {
        let count = bodies.len().min(MAX_BODIES);
        self.uniform.bodies = [BodyUniform::zeroed(); MAX_BODIES];
        self.uniform.bodies[..count].copy_from_slice(&bodies[..count]);
        self.uniform.num_bodies = count as u32;
    }

    /// Adds a point or spot light.
    pub fn add_lamp(&mut self, lamp: LampUniform) {
        self.lamps.push(lamp);
        self.uniform.num_lamps = self.lamps.len() as u32;
    }

    /// Clears the radii of the lamps for a frame whose shaders do not read them, so that a change
    /// of a radius is no change of the light for the buffers and the probes.
    pub fn clear_radii(&mut self) {
        for lamp in &mut self.lamps {
            lamp.direction[3] = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_contain_the_intensity() {
        let sun = DirectionalLight::new(Vec3::new(0.0, -2.0, 0.0), Vec3::ONE).with_intensity(3.0);
        let sun = DirectionalLightUniform::from_component(&sun);
        assert_eq!(sun.direction, [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(sun.color, [3.0, 3.0, 3.0, 0.0]);
        let lamp = PointLight::new(Vec3::new(1.0, 0.5, 0.0), 15.0).with_intensity(2.0);
        let lamp = LampUniform::from_point(&lamp, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(lamp.position, [1.0, 2.0, 3.0, 15.0]);
        assert_eq!(lamp.color, [2.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn only_directional_lights_have_a_limit() {
        let mut lighting = Lighting::new();
        let sun = DirectionalLightUniform::zeroed();
        for _ in 0..MAX_DIRECTIONAL_LIGHTS {
            assert!(lighting.add_directional_light(sun));
        }
        assert!(!lighting.add_directional_light(sun));
        let lamp = PointLight::new(Vec3::ONE, 1.0);
        for _ in 0..1000 {
            lighting.add_lamp(LampUniform::from_point(&lamp, Vec3::ZERO));
        }
        assert_eq!(lighting.uniform.num_lamps, 1000);
    }

    // REQ-RND-171, criterion 4: a scene without a body sends what it sent before.
    #[test]
    fn req_rnd_171_only_the_boxes_in_use_are_sent() {
        let mut lighting = Lighting::new();
        let whole = size_of::<LightingUniform>();
        let of_box = size_of::<BodyUniform>();
        let without = whole - MAX_BODIES * of_box;
        assert_eq!(lighting.uniform.in_use().len(), without);
        let body = BodyUniform {
            size: [1.0, 2.0, 3.0, 4.0],
            ..BodyUniform::zeroed()
        };
        lighting.set_bodies(&[body; 2]);
        let sent = lighting.uniform.in_use();
        assert_eq!(sent.len(), without + 2 * of_box);
        assert_eq!(sent[sent.len() - of_box..], *bytemuck::bytes_of(&body));
        lighting.set_bodies(&[body; MAX_BODIES + 1]);
        assert_eq!(lighting.uniform.in_use().len(), whole);
    }

    #[test]
    fn the_ball_around_a_cone_contains_it() {
        for angle in [0.05_f32, 0.4, 0.8, 1.2, 1.5, 2.0] {
            let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, angle).with_outer_angle(angle);
            let place = Vec3::new(1.0, 2.0, 3.0);
            let (middle, radius) = LampUniform::from_spot(&light, place).bounds();
            for side in 0..=8 {
                let turn = angle * side as f32 / 8.0;
                let edge = place + Vec3::new(turn.sin(), -turn.cos(), 0.0) * 10.0;
                let distance = middle.distance(edge);
                assert!(distance <= radius + 1e-3, "{angle}: {distance} > {radius}");
            }
            assert!(middle.distance(place) <= radius + 1e-3, "{angle}: the tip");
        }
    }

    #[test]
    fn the_ball_contains_an_inner_cone_that_is_wider_than_the_outer() {
        let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.5);
        let light = light.with_inner_angle(1.0).with_outer_angle(0.3);
        let (middle, radius) = LampUniform::from_spot(&light, Vec3::ZERO).bounds();
        let edge = Vec3::new(1.0_f32.sin(), -1.0_f32.cos(), 0.0) * 10.0;
        assert!(middle.distance(edge) <= radius + 1e-3);
    }
}
