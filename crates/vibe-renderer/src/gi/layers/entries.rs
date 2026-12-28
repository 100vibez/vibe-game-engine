//! A light in the lists of the probes: a lamp or a sun, without the exposure of the camera.

use crate::light_uniform::{LampUniform, Lighting};

/// Marks a sun, in place of the kind of the shadow maps (`cone.z`).
const SUN: f32 = 2.0;
/// The part by which a light may differ because of what its exposure rounded.
const ROUNDED: f32 = 1e-5;

pub(super) fn is_sun(light: &LampUniform) -> bool {
    light.cone[2] == SUN
}

pub(super) fn is_dark(light: &LampUniform) -> bool {
    light.color[..3].iter().all(|part| *part == 0.0)
}

/// The light that takes `light` away.
pub(super) fn minus(light: &LampUniform) -> LampUniform {
    let mut light = *light;
    light.color[..3].iter_mut().for_each(|part| *part = -*part);
    light
}

fn same(a: &LampUniform, b: &LampUniform) -> bool {
    bytemuck::bytes_of(a) == bytemuck::bytes_of(b)
}

/// Whether two lights differ by no more than what the exposure rounds.
pub(super) fn alike(a: &LampUniform, b: &LampUniform) -> bool {
    let near = |(a, b): (&f32, &f32)| (a - b).abs() <= ROUNDED * b.abs();
    a.color.iter().zip(&b.color).all(near) && same_place(a, b)
}

/// The angle between the directions of two suns, in degrees.
pub(super) fn angle(a: &LampUniform, b: &LampUniform) -> f32 {
    let direction = |light: &LampUniform| glam::Vec4::from(light.direction).truncate();
    direction(a).angle_between(direction(b)).to_degrees()
}

/// Whether two lights differ in nothing but their colour and strength.
pub(super) fn same_place(a: &LampUniform, b: &LampUniform) -> bool {
    let mut other = *a;
    other.color = b.color;
    same(&other, b)
}

/// Adds a light to a list. With one at the same place it becomes one light, or none when they take
/// each other away: a ray looks at one lamp by chance, and of two that nearly cancel each other it
/// would bring the whole light of either.
pub(super) fn add(lights: &mut Vec<LampUniform>, light: LampUniform) {
    if is_dark(&light) {
        return;
    }
    let Some(at) = lights.iter().position(|other| same_place(other, &light)) else {
        lights.push(light);
        return;
    };
    for (sum, part) in lights[at].color[..3].iter_mut().zip(light.color) {
        let both = *sum + part;
        // What is left of a light that was taken away is only what was rounded.
        let nothing = both.abs() <= ROUNDED * sum.abs().max(part.abs());
        *sum = if nothing { 0.0 } else { both };
    }
    if is_dark(&lights[at]) {
        lights.remove(at);
    }
}

/// The lights of a frame, in its order. Which shadow map a lamp has does not count.
pub(super) fn of_frame(light: &Lighting) -> Vec<LampUniform> {
    let uniform = &light.uniform;
    let suns = &uniform.directional_lights[..uniform.num_directional as usize];
    let suns = suns.iter().map(|sun| LampUniform {
        position: [0.0; 4],
        direction: sun.direction,
        color: sun.color,
        cone: [0.0, 0.0, SUN, 0.0],
    });
    let lamps = light.lamps.iter().map(|lamp| {
        let mut lamp = *lamp;
        (lamp.cone[2], lamp.direction[3]) = (0.0, 0.0);
        lamp
    });
    let mut lights: Vec<_> = suns.chain(lamps).collect();
    for light in &mut lights {
        let parts = light.color[..3].iter_mut();
        parts.for_each(|part| *part /= uniform.exposure);
        light.color[3] = 0.0;
    }
    lights
}
