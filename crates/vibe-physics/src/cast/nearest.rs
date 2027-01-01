//! How near a part of a collider is to the middle of a shape, and which of two hits of one
//! cast is the one to keep (REQ-PHYS-018, Notes; REQ-PHYS-046, criterion 8).

use crate::rapier::math::Vector;
use crate::rapier::parry::query::ShapeCastHit;
use crate::rapier::parry::shape::Shape;

/// A hit of a cast against one part of a collider, with what it is compared by.
#[derive(Clone, Copy)]
pub(super) struct Met {
    pub hit: ShapeCastHit,
    /// How far the part is from the middle of the shape when the cast begins, in metres.
    /// Only for a hit at the start: later ones are told apart by their time.
    apart: f64,
}

impl Met {
    /// The hit of a cast against `part`. `middle` is that of the shape when the cast begins,
    /// in the frame of the part.
    pub(super) fn new(hit: ShapeCastHit, part: &dyn Shape, middle: Vector) -> Self {
        let apart = if hit.time_of_impact == 0.0 {
            from_the_middle(part, middle)
        } else {
            0.0
        };
        Self { hit, apart }
    }

    /// Whether this hit is the one to keep in place of `found`, which was found before it.
    ///
    /// The earlier hit is kept, and of two at one later time the one that was found first.
    /// A shape that lies in several parts when its cast begins meets each of them at the
    /// time 0. The part that is nearest to the middle of the shape is the one that it lies in
    /// most, and its normal is that of the ground there; of two as near it is the one that was
    /// found first. It is the nearest place of the part itself that counts, and not the place of
    /// the hit: of a long shape that is where the shape lies deepest, which can be far from
    /// its middle. It only chooses: a hit is what the cast against its part alone gives.
    pub(super) fn is_before(&self, found: &Self) -> bool {
        let [time, before] = [self, found].map(|met| met.hit.time_of_impact);
        if time == 0.0 && before == 0.0 {
            return self.apart < found.apart;
        }
        time < before
    }
}

/// The distance from `middle` to the nearest place of a part, in metres.
#[cfg(dim3)]
fn from_the_middle(part: &dyn Shape, middle: Vector) -> f64 {
    let Some(triangle) = part.as_triangle() else {
        return f64::from((part.project_local_point(middle, false).point - middle).length());
    };
    // Counted from the middle, which is far from the origin of a large collider.
    let middle = middle.as_dvec3();
    let corners = [triangle.a, triangle.b, triangle.c].map(|corner| corner.as_dvec3() - middle);
    to_triangle(corners).length()
}

/// The distance from `middle` to the nearest place of a part, in metres.
#[cfg(dim2)]
fn from_the_middle(part: &dyn Shape, middle: Vector) -> f64 {
    f64::from((part.project_local_point(middle, false).point - middle).length())
}

/// The place of a triangle that is nearest to the origin (Ericson, Real-Time Collision
/// Detection, 2005, 5.1.5).
#[cfg(dim3)]
fn to_triangle([a, b, c]: [glam::DVec3; 3]) -> glam::DVec3 {
    let (ab, ac) = (b - a, c - a);
    // The way from each corner to the origin, along the two sides at `a`.
    let [(d1, d2), (d3, d4), (d5, d6)] = [a, b, c].map(|from| (ab.dot(-from), ac.dot(-from)));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let beside_ab = d1 * d4 - d3 * d2;
    if beside_ab <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let beside_ac = d5 * d2 - d1 * d6;
    if beside_ac <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let beside_bc = d3 * d6 - d5 * d4;
    if beside_bc <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let all = beside_ab + beside_ac + beside_bc;
    a + ab * (beside_ac / all) + ac * (beside_ab / all)
}
