//! How near a part of a collider is to the middle of a shape, and which of two hits of one
//! cast is the one to keep (REQ-PHYS-018, Notes; REQ-PHYS-046, criterion 8).

use glam::DVec3;

use crate::rapier::math::Vector;
use crate::rapier::parry::query::ShapeCastHit;
use crate::rapier::parry::shape::Shape;

/// A hit of a cast against one part of a collider, with what it is compared by.
#[derive(Clone, Copy)]
pub(super) struct Met {
    pub hit: ShapeCastHit,
    /// How far the part is from the middle of the shape when the cast begins.
    /// Only for a hit at the start: later ones are told apart by their time.
    apart: Apart,
}

impl Met {
    /// The hit of a cast against `part`. `middle` is that of the shape when the cast begins,
    /// in the frame of the part.
    pub(super) fn new(hit: ShapeCastHit, part: &dyn Shape, middle: Vector) -> Self {
        let apart = if hit.time_of_impact == 0.0 {
            from_the_middle(part, middle)
        } else {
            Apart::ZERO
        };
        Self { hit, apart }
    }

    /// Whether this hit is the one to keep in place of `found`, which was found before it.
    ///
    /// The earlier hit is kept, and of two at one later time the one that was found first.
    /// A shape that lies in several parts when its cast begins meets each of them at the
    /// time 0. The part that is nearest to the middle of the shape is the one that it lies in
    /// most, and its normal is that of the ground there; of two as near, as far as the
    /// arithmetic can tell, it is the one that was found first. It is the nearest place of the part itself that counts, and not the place of
    /// the hit: of a long shape that is where the shape lies deepest, which can be far from
    /// its middle. It only chooses: a hit is what the cast against its part alone gives.
    pub(super) fn is_before(&self, found: &Self) -> bool {
        let [time, before] = [self, found].map(|met| met.hit.time_of_impact);
        if time == 0.0 && before == 0.0 {
            return self.apart.is_nearer(&found.apart);
        }
        time < before
    }
}

/// How far a part is from the middle of a shape, in metres, and by how much the arithmetic can
/// have it wrong.
#[derive(Clone, Copy)]
struct Apart {
    metres: f64,
    error: f64,
}

impl Apart {
    const ZERO: Self = Self {
        metres: 0.0,
        error: 0.0,
    };

    /// Whether this is nearer than `other` by more than both can be wrong. Two parts that are
    /// equally far give lengths that differ in their last bits, each by its own shape.
    fn is_nearer(&self, other: &Self) -> bool {
        self.metres + self.error < other.metres - other.error
    }
}

/// The distance from `middle` to the nearest place of a part.
fn from_the_middle(part: &dyn Shape, middle: Vector) -> Apart {
    if let Some(triangle) = part.as_triangle() {
        let corners = [triangle.a, triangle.b, triangle.c].map(in_space);
        return to_triangle(corners, in_space(middle));
    }
    if let Some(line) = part.as_segment() {
        let (a, b) = (in_space(line.a), in_space(line.b));
        let from = in_space(middle);
        return rounded(
            to_line(a - from, b - a),
            (a - from).length() + (b - a).length(),
        );
    }
    let to = part.project_local_point(middle, false).point - middle;
    let size = f64::from(middle.length() + to.length());
    Apart {
        metres: f64::from(to.length()),
        error: size * 16.0 * f64::from(f32::EPSILON),
    }
}

/// A place in numbers of 64 bits, which hold the differences of places in 32 bits.
#[cfg(dim3)]
fn in_space(at: Vector) -> DVec3 {
    at.as_dvec3()
}

/// A place in numbers of 64 bits, which hold the differences of places in 32 bits.
#[cfg(dim2)]
fn in_space(at: Vector) -> DVec3 {
    at.as_dvec2().extend(0.0)
}

/// A distance made from places that are up to `size` metres from where it is counted. The
/// steps below round fewer than 32 times, each by at most half of the last bit of `size`.
fn rounded(metres: f64, size: f64) -> Apart {
    Apart {
        metres,
        error: size * 16.0 * f64::EPSILON,
    }
}

/// The distance from `middle` to a triangle: to its plane where the triangle lies under the
/// middle, and else to the nearest of its sides. In the plane a triangle is its three sides.
fn to_triangle([a, b, c]: [DVec3; 3], middle: DVec3) -> Apart {
    // Counted from the middle, which is far from the origin of a large collider.
    let from = [a, b, c].map(|corner| corner - middle);
    let sides = [b - a, c - b, a - c];
    let size = from.iter().map(|at| at.length()).fold(0.0, f64::max);
    let nearest_side = (0..3).map(|side| to_line(from[side], sides[side]));
    let to_sides = rounded(nearest_side.fold(f64::INFINITY, f64::min), 2.0 * size);
    if cfg!(dim2) {
        return to_sides;
    }
    let across = sides[0].cross(c - a);
    let area = across.length();
    let is_under = |side: usize| from[side].cross(sides[side]).dot(across) >= 0.0;
    if area <= 0.0 || !(0..3).all(is_under) {
        return to_sides;
    }
    // The direction of the plane of a thin triangle is known less well.
    let thin = sides[0].length() * (c - a).length() / area;
    rounded(from[0].dot(across).abs() / area, size * thin)
}

/// The distance from the origin to the line from `a` along `side`.
fn to_line(a: DVec3, side: DVec3) -> f64 {
    let length = side.length_squared();
    if length <= 0.0 {
        return a.length();
    }
    (a + side * (-a.dot(side) / length).clamp(0.0, 1.0)).length()
}
