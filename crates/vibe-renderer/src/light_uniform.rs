//! Lights as the shaders read them.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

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

/// The bit of [`LightingUniform::ground`] that says that the scene states a colour of its
/// ground. Without it a black ground would read as none.
const GROUND_STATED: u32 = 1 << 30;

/// The steps of one part of the colour of the ground: 10 bits.
const GROUND_STEPS: f32 = 1023.0;

/// Packs the colour of the ground into one number: [`GROUND_STATED`], and each part of the
/// colour in 10 bits, red in the lowest, after it is held between 0 and 1. A part that is no
/// number counts as 0.
fn pack_ground(color: Vec3) -> u32 {
    let part = |value: f32| (value.clamp(0.0, 1.0) * GROUND_STEPS).round() as u32;
    GROUND_STATED | part(color.x) | part(color.y) << 10 | part(color.z) << 20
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
    /// The colour of the ground of the scene (REQ-RND-168), as [`Lighting::set_ground`]
    /// packs it: 0 for a scene that states none.
    pub ground: u32,
    /// How the lists of lamps for parts of the view are ordered.
    pub clusters: ClusterUniform,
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

    /// Sets the colour of the ground of the scene, the share of the light that it sends
    /// back, or `None` for a scene that states none (REQ-RND-168). The exposure of the
    /// camera does not change it, because it is a share and not light.
    pub fn set_ground(&mut self, color: Option<Vec3>) {
        self.uniform.ground = color.map_or(0, pack_ground);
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
    use wgpu::naga;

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

    // REQ-RND-168, criterion 6
    #[test]
    fn req_rnd_168_the_colour_of_the_ground_is_one_number_of_the_uniform() {
        let mut lighting = Lighting::new();
        assert_eq!(lighting.uniform.ground, 0, "a scene that states none");
        lighting.set_ground(Some(Vec3::new(1.0, 0.0, 341.0 / 1023.0)));
        assert_eq!(lighting.uniform.ground, 1 << 30 | 341 << 20 | 1023);
        // Black ground is not no ground, and the exposure leaves the share as it is.
        lighting.set_ground(Some(Vec3::ZERO));
        assert_eq!(lighting.uniform.ground, 1 << 30);
        lighting.set_ground(Some(Vec3::new(0.5, 0.25, 0.125)));
        let packed = lighting.uniform.ground;
        assert_eq!(packed, 1 << 30 | 128 << 20 | 256 << 10 | 512);
        lighting.expose(8.0);
        assert_eq!(lighting.uniform.ground, packed);
        // Each part is held between 0 and 1, and what is no number counts as 0.
        lighting.set_ground(Some(Vec3::new(-3.0, 7.0, f32::NAN)));
        assert_eq!(lighting.uniform.ground, 1 << 30 | 1023 << 10);
        lighting.set_ground(None);
        assert_eq!(lighting.uniform.ground, 0);
    }

    /// The offset of `ground`, which is a `u32`, and the size of `LightingUniform` in a
    /// shader file.
    fn ground_in(source: &str) -> (u32, u32) {
        let piece = |from: &str| {
            let begins = source.find(from).expect("the file has the struct");
            let ends = source[begins..].find("\n}").expect("the struct ends");
            &source[begins..begins + ends + 2]
        };
        let light = piece("struct DirectionalLight {");
        let text = format!("{light}\n{}\n", piece("struct LightingUniform {"));
        let module = naga::front::wgsl::parse_str(&text).expect("the structs parse");
        let is_lighting = |ty: &naga::Type| ty.name.as_deref() == Some("LightingUniform");
        let found = module.types.iter().find(|(_, ty)| is_lighting(ty));
        let (_, ty) = found.expect("the struct is a type");
        let naga::TypeInner::Struct { members, span } = &ty.inner else {
            panic!("LightingUniform is no struct");
        };
        let is_ground = |member: &&naga::StructMember| member.name.as_deref() == Some("ground");
        let ground = members.iter().find(is_ground).expect("it has the ground");
        let unsigned = naga::TypeInner::Scalar(naga::Scalar::U32);
        assert_eq!(module.types[ground.ty].inner, unsigned);
        (ground.offset, *span)
    }

    // REQ-RND-168, criterion 6
    #[test]
    fn req_rnd_168_the_uniform_keeps_its_size_and_both_shaders_read_the_ground_where_it_is() {
        // As before the ground: 16 bytes of ambient light, four directional lights of 32,
        // four numbers of 4, and the 16 of the clusters.
        assert_eq!(std::mem::size_of::<LightingUniform>(), 176);
        assert_eq!(std::mem::offset_of!(LightingUniform, exposure), 152);
        assert_eq!(std::mem::offset_of!(LightingUniform, ground), 156);
        assert_eq!(std::mem::offset_of!(LightingUniform, clusters), 160);
        let surfaces = include_str!("shaders/lights.wgsl");
        assert_eq!(ground_in(surfaces), (156, 176), "lights.wgsl");
        let probes = include_str!("shaders/probe_trace.wgsl");
        assert_eq!(ground_in(probes), (156, 176), "probe_trace.wgsl");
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
