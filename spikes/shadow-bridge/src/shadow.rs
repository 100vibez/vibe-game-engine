//! The shadow of a box on a level plane, from a light at a point: geometry only.

use vibe_engine::prelude::*;

/// The level surface over a chasm that shadows lie on: its height and its edges in x and z.
#[derive(Clone, Copy, Debug)]
pub struct ShadowPlane {
    pub y: f32,
    pub min: Vec2,
    pub max: Vec2,
}

/// Parts of an object nearer than this to the height of the light, or above it, are left out.
const BELOW_LIGHT: f32 = 0.05;
/// The least area of a shadow, in m².
const LEAST_AREA: f32 = 0.02;

/// The shadow of the unit cube placed by `part`, as a convex polygon in x and z that turns
/// one way. Empty when there is none. `reach` is how far from the light a shadow goes.
pub fn shadow_of(part: &Transform, light: Vec3, plane: &ShadowPlane, reach: f32) -> Vec<Vec2> {
    let height = light.y - plane.y;
    if height <= BELOW_LIGHT {
        return Vec::new();
    }
    let points = between(part, plane.y, light.y - BELOW_LIGHT);
    let shadow = points.into_iter().map(|p| {
        let along = height / (light.y - p.y);
        flat(light + (p - light) * along)
    });
    let mut shape = hull(shadow.collect());
    let centre = flat(light);
    for i in 0..24 {
        let out = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0);
        shape = cut(&shape, out, out.dot(centre) + reach);
    }
    in_box(shape, plane.min, plane.max)
}

/// The part of a shape around a point, at most `half` away in x and in z.
pub fn around(shape: &[Vec2], at: Vec3, half: f32) -> Vec<Vec2> {
    let (at, half) = (flat(at), Vec2::splat(half));
    in_box(shape.to_vec(), at - half, at + half)
}

fn in_box(mut shape: Vec<Vec2>, min: Vec2, max: Vec2) -> Vec<Vec2> {
    for (out, limit) in [
        (Vec2::X, max.x),
        (-Vec2::X, -min.x),
        (Vec2::Y, max.y),
        (-Vec2::Y, -min.y),
    ] {
        shape = cut(&shape, out, limit);
    }
    if area(&shape) < LEAST_AREA {
        return Vec::new();
    }
    shape
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// The corners of the part of a cube between two heights.
fn between(part: &Transform, low: f32, high: f32) -> Vec<Vec3> {
    let corner = |i: usize| {
        let side = |bit: usize| if i & bit == 0 { -0.5 } else { 0.5 };
        part.position + part.rotation * (Vec3::new(side(1), side(2), side(4)) * part.scale)
    };
    let mut points: Vec<Vec3> = (0..8)
        .map(corner)
        .filter(|p| p.y >= low && p.y <= high)
        .collect();
    for (a, bit) in (0..8).flat_map(|a| [1, 2, 4].map(|bit| (a, bit))) {
        if a & bit != 0 {
            continue;
        }
        let (from, to) = (corner(a), corner(a | bit));
        for level in [low, high] {
            if (from.y - level) * (to.y - level) < 0.0 {
                points.push(from + (to - from) * ((level - from.y) / (to.y - from.y)));
            }
        }
    }
    points
}

/// The convex hull of points, by the monotone chain of Andrew.
fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-4);
    if points.len() < 3 {
        return Vec::new();
    }
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut chain: Vec<Vec2> = Vec::new();
        for p in points {
            while let [.., a, b] = chain[..] {
                if (b - a).perp_dot(p - b) > 1e-6 {
                    break;
                }
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        chain
    };
    let mut around = half(&mut points.iter().copied());
    around.extend(half(&mut points.iter().rev().copied()));
    around
}

/// The part of a convex polygon with `out · p <= limit`.
fn cut(shape: &[Vec2], out: Vec2, limit: f32) -> Vec<Vec2> {
    let mut kept = Vec::with_capacity(shape.len() + 1);
    for (i, &a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (from, to) = (out.dot(a) - limit, out.dot(b) - limit);
        if from <= 0.0 {
            kept.push(a);
        }
        if from * to < 0.0 {
            kept.push(a + (b - a) * (from / (from - to)));
        }
    }
    kept
}

pub fn area(shape: &[Vec2]) -> f32 {
    let next = shape.iter().cycle().skip(1);
    let twice: f32 = shape.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
    twice.abs() / 2.0
}

/// The polygon as level strips across its longest side: the middle of each strip, half its
/// length, and the direction of its length.
pub fn strips(shape: &[Vec2], step: f32) -> Vec<(Vec2, f32, Vec2)> {
    let sides = (0..shape.len()).map(|i| shape[(i + 1) % shape.len()] - shape[i]);
    let Some(longest) = sides.max_by(|a, b| a.length().total_cmp(&b.length())) else {
        return Vec::new();
    };
    let along = longest.normalize_or_zero();
    let across = along.perp();
    let ends = |axis: Vec2, points: &[Vec2]| {
        let on = points.iter().map(|p| axis.dot(*p));
        on.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)))
    };
    let (start, end) = ends(along, shape);
    let count = ((end - start) / step).ceil().max(1.0);
    let step = (end - start) / count;
    let mut found = Vec::new();
    for i in 0..count as usize {
        let middle = start + (i as f32 + 0.5) * step;
        let slice = cut(&cut(shape, along, middle + 0.001), -along, 0.001 - middle);
        if slice.len() < 2 {
            continue;
        }
        let (low, high) = ends(across, &slice);
        let at = along * middle + across * low.midpoint(high);
        found.push((at, (high - low) / 2.0, across));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANE: ShadowPlane = ShadowPlane {
        y: 0.0,
        min: Vec2::new(-50.0, -50.0),
        max: Vec2::new(50.0, 50.0),
    };

    fn post() -> Transform {
        Transform::from_xyz(0.0, 0.55, 0.0).with_scale(Vec3::new(0.6, 1.1, 0.001))
    }

    fn farthest(shape: &[Vec2]) -> f32 {
        shape.iter().map(|p| -p.y).fold(f32::MIN, f32::max)
    }

    #[test]
    fn a_post_throws_a_path_that_grows_with_the_distance_of_the_light() {
        for distance in [1.0, 2.0, 3.0] {
            let light = Vec3::new(0.0, 1.5, distance);
            let shape = shadow_of(&post(), light, &PLANE, 40.0);
            let length = farthest(&shape);
            assert!(
                (length - 2.75 * distance).abs() < 0.02,
                "{distance}: {length}"
            );
        }
    }

    #[test]
    fn a_level_bar_that_turns_turns_its_shadow_by_the_same_angle() {
        let light = Vec3::new(0.3, 1.5, 1.0);
        let bar = |angle: f32| {
            Transform::from_xyz(0.0, 1.0, 0.0)
                .with_rotation(Quat::from_rotation_y(angle))
                .with_scale(Vec3::new(0.2, 0.001, 3.0))
        };
        for angle in [0.0, 0.4, 1.0] {
            let shape = shadow_of(&bar(angle), light, &PLANE, 40.0);
            let (_, _, across) = strips(&shape, 0.5)[0];
            let expected = bar(angle).rotation * Vec3::X;
            let aligned = across.dot(Vec2::new(expected.x, expected.z)).abs();
            assert!(aligned > 0.9999, "{angle}: {aligned}");
            assert!(
                (area(&shape) - 0.6 * 9.0).abs() < 0.05,
                "three times as large"
            );
        }
    }

    #[test]
    fn a_post_taller_than_the_light_reaches_as_far_as_allowed() {
        let tall = post().with_scale(Vec3::new(0.6, 6.0, 0.1));
        let shape = shadow_of(&tall, Vec3::new(0.0, 1.5, 2.0), &PLANE, 9.0);
        assert!((farthest(&shape) - 7.0).abs() < 0.2, "{}", farthest(&shape));
    }

    #[test]
    fn the_strips_cover_the_shadow() {
        let shape = shadow_of(&post(), Vec3::new(0.7, 1.5, 2.0), &PLANE, 40.0);
        let strips = strips(&shape, 0.05);
        let covered: f32 = strips.iter().map(|(_, half, _)| half * 2.0 * 0.05).sum();
        assert!((covered - area(&shape)).abs() < 0.1 * area(&shape));
    }
}
