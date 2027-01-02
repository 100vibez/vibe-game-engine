//! The two numbers in `f64` that the distance to a triangle lies between (REQ-PHYS-018, Notes). If
//! they left it out, a nearer triangle would be passed over before the exact order is asked. So
//! they are held against the exact distance in whole numbers, without a tolerance, and for
//! triangles of the kinds that rounding is hard on (the fifth reading of pull request 1730).

use std::cmp::Ordering;

use super::super::exact::{parts, square, steps, Place, Square};
use super::super::nearest::{to_triangle, Apart};
use super::super::whole::Whole;
use super::*;

/// How many triangles of each kind.
const OF_A_KIND: usize = 4_000;

impl Numbers {
    /// A place up to `size` from zero along each axis.
    fn place(&mut self, size: f32) -> Vec3 {
        Vec3::from([0; 3].map(|_| self.next(-size, size)))
    }

    /// Two to a power between the two, of either sign.
    fn of_any_size(&mut self, least: f32, most: f32) -> f32 {
        let size = 2.0_f32.powf(self.next(least, most));
        if self.next(-1.0, 1.0) < 0.0 {
            -size
        } else {
            size
        }
    }
}

/// A number with any bits that an `f32` can have, but for those that are not finite, and often one
/// of the ends: the largest, the smallest, the smallest with all its digits, and zero.
fn any_number(numbers: &mut Numbers) -> f32 {
    const ENDS: [f32; 5] = [f32::MAX, f32::MIN_POSITIVE, f32::from_bits(1), 0.0, 1.0];
    let end = numbers.next(0.0, 15.0) as usize;
    let sign = numbers.of_any_size(0.0, 0.0);
    if let Some(end) = ENDS.get(end) {
        return sign * end;
    }
    // Below the bits of what is not finite, in two parts: one draw has 24 bits.
    let high = numbers.next(0.0, 32_640.0) as u32;
    let low = numbers.next(0.0, 65_536.0) as u32;
    sign * f32::from_bits(high << 16 | low)
}

fn any_place(numbers: &mut Numbers) -> Vec3 {
    Vec3::from([0; 3].map(|_| any_number(numbers)))
}

/// A triangle and the middle of a shape.
type Case = ([Vec3; 3], Vec3);

/// A way to make one at random.
type Make = fn(&mut Numbers) -> Case;

const KINDS: [(&str, Make); 10] = [
    ("of about a metre", |numbers| {
        ([0; 3].map(|_| numbers.place(1.0)), numbers.place(0.5))
    }),
    ("with corners on a grid", |numbers| {
        let mut on_grid = || (numbers.place(4.5).round()) * 0.25;
        ([0; 3].map(|_| on_grid()), on_grid())
    }),
    ("large", |numbers| {
        let size = numbers.of_any_size(0.0, 20.0);
        ([0; 3].map(|_| numbers.place(size)), numbers.place(0.5))
    }),
    ("a needle", |numbers| {
        let (width, length) = (
            numbers.of_any_size(-23.0, -3.0),
            numbers.of_any_size(-3.0, 10.0),
        );
        let first = numbers.place(2.0);
        let corners = [
            first,
            first + numbers.place(width),
            first + numbers.place(length),
        ];
        (corners, numbers.place(0.5))
    }),
    ("nearly on one line", |numbers| {
        let line = numbers.place(1.0);
        (
            [0; 3].map(|_| line * numbers.next(-3.0, 3.0)),
            numbers.place(0.5),
        )
    }),
    (
        "with a side shorter than a step of the distance",
        |numbers| {
            let (short, long) = (
                numbers.of_any_size(-130.0, -40.0),
                numbers.of_any_size(-10.0, 3.0),
            );
            let corners = [Vec3::ZERO, numbers.place(short), numbers.place(long)];
            let first = numbers.next(0.0, 3.0) as usize;
            let turned = [0, 1, 2].map(|corner| corners[(first + corner) % 3]);
            (turned, numbers.place(0.5))
        },
    ),
    ("of any sizes of an f32", |numbers| {
        let mut any = || Vec3::from([0; 3].map(|_| numbers.of_any_size(-148.0, 127.0)));
        ([0; 3].map(|_| any()), any())
    }),
    ("of any bits of an f32", |numbers| {
        ([0; 3].map(|_| any_place(numbers)), any_place(numbers))
    }),
    ("with two or three equal corners", |numbers| {
        let (one, two) = (any_place(numbers), any_place(numbers));
        let corners = [[one, one, two], [one, two, one], [two, one, one], [one; 3]];
        let middle = if numbers.next(0.0, 2.0) < 1.0 {
            one.lerp(Vec3::ZERO, 0.5)
        } else {
            any_place(numbers)
        };
        (corners[numbers.next(0.0, 4.0) as usize], middle)
    }),
    ("on one line to the last bit", |numbers| {
        // Whole steps of 24 bits at most, so that no place on the line is rounded.
        let way = numbers.place(1_000.0).round();
        let scale = 2.0_f32.powi(numbers.next(-120.0, 90.0) as i32);
        let corners = [0; 3].map(|_| way * numbers.next(-4_000.0, 4_000.0).round() * scale);
        (corners, numbers.place(4e6) * scale)
    }),
];

/// The order of the square of `number`, which is zero or more, and an exact square of `unit`s.
fn order_of_square(number: f64, (over, under): &Square, unit: i32) -> Ordering {
    assert!(number >= 0.0, "a square does not tell the sign: {number:e}");
    let bits = number.abs().to_bits();
    let (power, digits) = ((bits >> 52) as i32, bits & ((1 << 52) - 1));
    // The smallest numbers have no digit before the point, and the power of those above them.
    let (power, size) = if power == 0 {
        (-1_074, digits)
    } else {
        (power - 1_075, digits | 1 << 52)
    };
    let lowest = power.min(unit);
    let part = |digits: u64, more: i32| {
        Whole::shifted(digits as i32, (power + more - lowest).unsigned_abs())
    };
    let whole = &part(size >> 27, 27) + &part(size & ((1 << 27) - 1), 0);
    let units = Whole::shifted(1, 2 * (unit - lowest).unsigned_abs());
    (&(&whole * &whole) * under).cmp(&(over * &units))
}

/// Whether the two numbers hold the exact distance. Both are lengths: one below zero is wrong,
/// even where it would be a lower bound.
fn hold_it(case: &Case) -> bool {
    let (corners, middle) = case;
    hold(
        to_triangle(corners.map(|at| at.as_dvec3()), middle.as_dvec3()),
        case,
    )
}

/// Whether the exact distance lies between the two numbers of `apart`, and these are lengths.
fn hold(apart: Apart, (corners, middle): &Case) -> bool {
    let places = corners.map(|at| -> Place { at.to_array() });
    let numbers = places.iter().flatten().copied().chain(middle.to_array());
    // Zero has no power of its own. If all are zero, any unit will do.
    let numbers = numbers.filter(|number| *number != 0.0);
    let unit = numbers.map(|number| parts(number).1).min().unwrap_or(-149);
    let exact = square(&places, &steps(middle.to_array(), unit), unit);
    let is_length = |number: f64| number.is_finite() && number >= 0.0;
    is_length(apart.least)
        && is_length(apart.most)
        && order_of_square(apart.least, &exact, unit) != Ordering::Greater
        && order_of_square(apart.most, &exact, unit) != Ordering::Less
}

/// The property that the choice of the nearest triangle rests on: for every triangle and every
/// middle, the exact distance lies between the two numbers.
#[test]
fn req_phys_018_the_exact_distance_to_every_triangle_lies_between_the_two_numbers() {
    let mut numbers = Numbers(97);
    let wrong = KINDS.map(|(kind, make)| {
        let cases = (0..OF_A_KIND).map(|_| make(&mut numbers));
        (kind, cases.filter(|case| !hold_it(case)).count())
    });
    let none = wrong.iter().all(|(_, count)| *count == 0);
    assert!(none, "of {OF_A_KIND} each: {wrong:#?}");
}

/// Triangles whose corners cancel out in the place under the middle, which is zero: that place is
/// so near that its squares are too small for an `f64`. Measured, its length is zero, a third too
/// long, and a sixth too short (the sixth reading of pull request 1730). And all twelve numbers zero.
#[test]
fn req_phys_018_the_two_numbers_hold_where_a_length_is_too_small_to_be_measured() {
    // The bits of the corners: one above zero on an axis, and one below zero on the axis before.
    let cases = [
        ([1, 1, 1], [0xd680_0000; 2]),
        ([3, 1, 1], [0xd680_0000; 2]),
        ([0x3a, 1, 1], [0xd760_0000; 2]),
        ([0; 3], [0; 2]),
    ];
    for (above, below) in cases {
        let [x, y, z] = above.map(f32::from_bits);
        let [before_y, before_z] = below.map(f32::from_bits);
        let corners = [
            Vec3::new(x, 0.0, 0.0),
            Vec3::new(before_y, y, 0.0),
            Vec3::new(0.0, before_z, z),
        ];
        for first in 0..3 {
            for way in [[0, 1, 2], [0, 2, 1]] {
                let turned = way.map(|corner| corners[(first + corner) % 3]);
                let case = (turned, Vec3::ZERO);
                assert!(hold_it(&case), "{above:x?}, {way:?} from {first}");
            }
        }
    }
}

/// The check itself: two numbers that do not hold the distance are refused, whichever it is and
/// whichever way it is wrong.
#[test]
fn req_phys_018_two_numbers_that_do_not_hold_the_distance_are_told() {
    let corners = [Vec3::X, Vec3::X + Vec3::Y, Vec3::X + Vec3::Z];
    let (case, zero) = ((corners, Vec3::ZERO), ([Vec3::ZERO; 3], Vec3::ZERO));
    let smallest = f64::from_bits(1);
    let apart = |least: f64, most: f64| Apart { least, most };
    assert!(hold(apart(1.0, 1.0), &case) && hold(apart(0.0, 2.0), &case));
    assert!(hold(apart(smallest, 1.0), &case) && hold(apart(0.0, smallest), &zero));
    let wrong = [
        (1.0, 1.0_f64.next_down()),
        (1.0_f64.next_up(), 2.0),
        (1.0, -1.0),
        (-1.0, 1.0),
        (0.0, smallest),
        (0.0, f64::INFINITY),
        (f64::NAN, 1.0),
    ];
    for (least, most) in wrong {
        assert!(!hold(apart(least, most), &case), "{least:e} to {most:e}");
    }
    assert!(
        !hold(apart(smallest, 1.0), &zero),
        "above a distance of zero"
    );
}
