//! The normal map of the panel: bumps of many sizes that repeat without a seam.

use vibe_engine::math::{Vec2, Vec3};

/// Pixels along each side.
pub const SIDE: u32 = 512;
/// Waves that are added up.
const WAVES: u32 = 64;
/// How often a wave fits into the picture, at least and at most. The shortest is 5 texels
/// long, so each bump is drawn by several texels.
const REPEATS: (f32, f32) = (16.0, 96.0);

/// The slopes of the surface at each texel, across and down. `slope` is the root of their
/// mean square.
fn slopes(slope: f32) -> Vec<Vec2> {
    let waves: Vec<_> = (0..WAVES).map(wave).collect();
    let mut slopes: Vec<Vec2> = (0..SIDE * SIDE)
        .map(|i| {
            let place = Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) / SIDE as f32;
            let at = |&(across, phase): &(Vec2, f32)| {
                // Each wave has the same steepness, so the long ones are higher.
                let angle = std::f32::consts::TAU * place.dot(across) + phase;
                across.normalize() * angle.cos()
            };
            waves.iter().map(at).sum()
        })
        .collect();
    let square = slopes.iter().map(|s| s.length_squared()).sum::<f32>() / slopes.len() as f32;
    let factor = slope / square.sqrt();
    for slope in &mut slopes {
        *slope *= factor;
    }
    slopes
}

/// How often a wave repeats across and down, in whole numbers, and where it starts.
fn wave(number: u32) -> (Vec2, f32) {
    let part = |i: u32| random(number * 3 + i);
    let repeats = REPEATS.0 * (REPEATS.1 / REPEATS.0).powf(part(0));
    let turn = std::f32::consts::TAU * part(1);
    let across = (Vec2::from_angle(turn) * repeats).round();
    (across, std::f32::consts::TAU * part(2))
}

/// Numbers that look random (PCG, Jarzynski and Olano 2020).
fn random(seed: u32) -> f32 {
    let state = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    ((word >> 22) ^ word) as f32 / 4_294_967_296.0
}

/// The normal map as 8-bit red, green, blue and alpha. Green points up.
pub fn normal_map(slope: f32) -> Vec<u8> {
    let texel = |s: &Vec2| {
        let normal = Vec3::new(-s.x, s.y, 1.0).normalize();
        let [x, y, z] = ((normal + 1.0) * 127.5).round().to_array();
        [x as u8, y as u8, z as u8, 255]
    };
    slopes(slope).iter().flat_map(texel).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bumps_are_as_steep_as_asked_and_have_no_direction() {
        let slopes = slopes(0.2);
        let mean = |of: fn(&Vec2) -> f32| slopes.iter().map(of).sum::<f32>() / slopes.len() as f32;
        assert!((mean(|s| s.length_squared()) - 0.04).abs() < 1e-4);
        assert!(mean(|s| s.x).abs() < 1e-3 && mean(|s| s.y).abs() < 1e-3);
        // About the same in both directions.
        let (across, down) = (mean(|s| s.x * s.x), mean(|s| s.y * s.y));
        assert!((0.6..1.7).contains(&(across / down)), "{across} {down}");
    }
}
