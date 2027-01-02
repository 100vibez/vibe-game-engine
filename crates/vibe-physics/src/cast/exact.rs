//! Which of several triangles is the nearest to a place, without rounding (REQ-PHYS-018, Notes).
//!
//! Every finite `f32` is a whole number times a power of two. With the lowest of these powers as
//! the unit, the corners are whole numbers, and the square of the distance from a place to a
//! triangle is a fraction of two whole numbers. Two fractions are compared by multiplying them
//! out. So the answer depends on where the triangles are and on nothing else: not on the corner
//! that is written first, the winding, or how a surface is cut.
//!
//! It is slow beside the same in `f64`, so it is asked only where that leaves the answer open
//! ([`super::nearest`]).

use std::cmp::Ordering;

use super::whole::Whole;

/// A place, or the corner of a triangle. In 2D the last number is zero.
pub(super) type Place = [f32; 3];

/// A place as whole numbers of one unit.
pub(super) type Steps = [Whole; 3];

/// The square of a distance: the first number divided by the second, which is above zero.
pub(super) type Square = (Whole, Whole);

/// The index of the triangle that is nearest to `middle`, and of several that are exactly as near
/// the first. `None` only for no triangles.
pub(super) fn nearest(triangles: &[[Place; 3]], middle: Place) -> Option<usize> {
    #[cfg(test)]
    tests::note(triangles.len());
    let corners = triangles.iter().flatten().chain([&middle]).flatten();
    let unit = corners.map(|number| parts(*number).1).min()?;
    let middle = steps(middle, unit);
    let squares = triangles
        .iter()
        .map(|corners| square(corners, &middle, unit));
    let numbered = squares.enumerate();
    let nearest = numbered.reduce(|found, next| {
        if order(&next.1, &found.1) == Ordering::Less {
            next
        } else {
            found
        }
    });
    nearest.map(|(index, _)| index)
}

/// A finite number as a whole one and the power of two that it is multiplied by. For zero, which
/// every power gives, the power is the highest.
pub(super) fn parts(number: f32) -> (i32, i32) {
    let bits = number.to_bits();
    let (power, fraction) = ((bits >> 23 & 0xff) as i32, (bits & 0x7f_ffff) as i32);
    let (size, power) = if power == 0 {
        (fraction, -149)
    } else {
        (fraction | 1 << 23, power - 150)
    };
    if size == 0 {
        return (0, i32::MAX);
    }
    // As short as it can be, so that the unit is no smaller than it has to be.
    let zeros = size.trailing_zeros();
    let size = size >> zeros;
    let sign = if number.is_sign_negative() { -1 } else { 1 };
    (sign * size, power + zeros as i32)
}

pub(super) fn steps(place: Place, unit: i32) -> Steps {
    place.map(|number| {
        let (size, power) = parts(number);
        let over = if size == 0 { 0 } else { power - unit };
        Whole::shifted(size, over as u32)
    })
}

fn less(one: &Steps, other: &Steps) -> Steps {
    [0, 1, 2].map(|axis| &one[axis] - &other[axis])
}

fn dot(one: &Steps, other: &Steps) -> Whole {
    let [x, y, z] = [0, 1, 2].map(|axis| &one[axis] * &other[axis]);
    &(&x + &y) + &z
}

fn cross(one: &Steps, other: &Steps) -> Steps {
    [(1, 2), (2, 0), (0, 1)].map(|(a, b)| &(&one[a] * &other[b]) - &(&one[b] * &other[a]))
}

pub(super) fn order(one: &Square, other: &Square) -> Ordering {
    (&one.0 * &other.1).cmp(&(&other.0 * &one.1))
}

/// The square of the distance from `middle` to a triangle: to its plane where the triangle lies
/// under the middle, and else to the nearest of its sides. In the plane a triangle is its three
/// sides, as in [`super::nearest`].
pub(super) fn square(corners: &[Place; 3], middle: &Steps, unit: i32) -> Square {
    let [a, b, c] = corners.map(|corner| less(&steps(corner, unit), middle));
    let across = cross(&less(&b, &a), &less(&c, &a));
    let sides = [(&a, &b), (&b, &c), (&c, &a)];
    let area = dot(&across, &across);
    let is_under = |(from, to): &(&Steps, &Steps)| !dot(&cross(from, to), &across).is_negative();
    if cfg!(dim3) && !area.is_zero() && sides.iter().all(is_under) {
        let up = dot(&a, &across);
        return (&up * &up, area);
    }
    let [one, two, three] = sides.map(|(from, to)| to_side(from, to));
    let nearer = |one: Square, other: Square| {
        if order(&other, &one) == Ordering::Less {
            other
        } else {
            one
        }
    };
    nearer(nearer(one, two), three)
}

/// The square of the distance from zero to a side.
fn to_side(from: &Steps, to: &Steps) -> Square {
    let way = less(to, from);
    let length = dot(&way, &way);
    let past_the_first = dot(from, &way).is_negative();
    let before_the_last = !dot(to, &way).is_negative() && !dot(to, &way).is_zero();
    if past_the_first && before_the_last {
        let apart = cross(from, &way);
        return (dot(&apart, &apart), length);
    }
    let end = if past_the_first { to } else { from };
    (dot(end, end), Whole::shifted(1, 0))
}

/// How often the exact order is asked, for the tests that count it.
#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    thread_local! {
        static ASKED: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
    }

    pub(super) fn note(triangles: usize) {
        ASKED.with(|asked| asked.set([asked.get()[0] + 1, asked.get()[1] + triangles]));
    }

    #[cfg(dim3)]
    /// How often it was asked on this thread since the last call, and of how many triangles.
    pub(in crate::cast) fn asked() -> [usize; 2] {
        ASKED.with(|asked| asked.replace([0; 2]))
    }
}
