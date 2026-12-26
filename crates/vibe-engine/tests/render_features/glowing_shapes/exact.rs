//! The light on the walls that follows from the body, for comparison: the walls are cut into
//! patches, and each gets light from the body and from what all others give back.

use super::{Vec3, ALBEDO, BODY, LIGHT};
use std::f32::consts::PI;

/// Patches along each side of a wall.
const PATCHES: usize = 12;
/// Points along each side of a face of the body.
const POINTS: usize = 24;
/// How often light bounces. The walls give back half of it each time.
const BOUNCES: usize = 16;

/// A place and the direction that it faces.
type Spot = (Vec3, Vec3);

pub fn walls() -> Vec<Spot> {
    let side = |i: usize| (i as f32 + 0.5) / PATCHES as f32 * 6.0 - 3.0;
    let mut spots = Vec::new();
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let (u, v) = (
            Vec3::new(axis.y, axis.z, axis.x),
            Vec3::new(axis.z, axis.x, axis.y),
        );
        for way in [-3.0, 3.0] {
            let middle = Vec3::Y * 3.0 + axis * way;
            let place = |i| middle + u * side(i % PATCHES) + v * side(i / PATCHES);
            spots.extend((0..PATCHES * PATCHES).map(|i| (place(i), -axis * way.signum())));
        }
    }
    spots
}

/// A small ball: a point that sends out as much in every direction.
pub fn ball((place, normal): Spot) -> f32 {
    let way = BODY - place;
    LIGHT * way.dot(normal).max(0.0) / way.length().powi(3)
}

/// A box whose surface sends out the same light everywhere.
pub fn slab(size: Vec3) -> impl Fn(Spot) -> f32 {
    let surface = 2.0 * (size.x * size.y + size.y * size.z + size.z * size.x);
    let mut points = Vec::new();
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let (u, v) = (
            Vec3::new(axis.y, axis.z, axis.x),
            Vec3::new(axis.z, axis.x, axis.y),
        );
        let area = u.dot(size) * v.dot(size) / (POINTS * POINTS) as f32;
        for i in 0..2 * POINTS * POINTS {
            let way = if i % 2 == 0 { axis } else { -axis };
            let at = |i: usize| (i as f32 + 0.5) / POINTS as f32 - 0.5;
            let (a, b) = (at(i / 2 % POINTS), at(i / 2 / POINTS));
            points.push((BODY + (way * 0.5 + u * a + v * b) * size, way, area));
        }
    }
    move |(place, normal)| {
        let light = points.iter().map(|&(point, facing, area)| {
            let way = point - place;
            let cosines = way.dot(normal).max(0.0) * (-way.dot(facing)).max(0.0);
            area * cosines / way.length_squared().powi(2)
        });
        4.0 * LIGHT / surface * light.sum::<f32>()
    }
}

/// The mean of `light` over the walls as a spot sees them.
fn seen((place, normal): Spot, walls: &[Spot], light: &[f32]) -> f32 {
    let (mut sum, mut whole) = (0.0, 0.0);
    for (&(from, facing), light) in walls.iter().zip(light) {
        let way = from - place;
        let cosines = way.dot(normal).max(0.0) * (-way.dot(facing)).max(0.0);
        let part = cosines / (PI * way.length_squared().max(1e-6).powi(2));
        sum += part * light;
        whole += part;
    }
    sum / whole
}

/// The light in lux at `places`, each on a wall with the direction that it faces.
pub fn light(places: [Spot; 4], body: &dyn Fn(Spot) -> f32) -> [f32; 4] {
    let walls = walls();
    let direct: Vec<f32> = walls.iter().map(|&spot| body(spot)).collect();
    let mut light = direct.clone();
    for _ in 0..BOUNCES {
        let bounced = walls
            .iter()
            .map(|&spot| ALBEDO * seen(spot, &walls, &light));
        light = bounced.zip(&direct).map(|(a, b)| a + b).collect();
    }
    places.map(|spot| body(spot) + ALBEDO * seen(spot, &walls, &light))
}
