//! A caster strictly below the light projects to finite points. Their two
//! monotone chains bound the shadow before clipping it to the receiver.
use super::{cut, Path, Receiver, Vec2};

fn chain(points: impl Iterator<Item = Vec2>) -> Vec<Vec2> {
    let mut hull: Vec<Vec2> = Vec::new();
    for p in points {
        while let [.., a, b] = hull.as_slice() {
            if (*b - *a).perp_dot(p - *b) > 0.0 {
                break;
            }
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop(); // The opposite chain includes this endpoint.
    hull
}

pub(super) fn footprint(mut points: Vec<Vec2>, plane: Receiver) -> Option<Path> {
    points.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    points.dedup();
    let mut hull = chain(points.iter().copied());
    hull.extend(chain(points.iter().rev().copied()));
    for (normal, limit) in [
        (Vec2::NEG_X, -plane.min.x),
        (Vec2::X, plane.max.x),
        (Vec2::NEG_Y, -plane.min.y),
        (Vec2::Y, plane.max.y),
    ] {
        hull = cut(&hull, normal, limit);
    }
    let area: f32 = hull
        .iter()
        .zip(hull.iter().cycle().skip(1))
        .map(|(&a, &b)| a.perp_dot(b))
        .sum();
    (area > 1e-6).then_some(Path(hull))
}
