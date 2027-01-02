//! The two numbers in `f64` that the distance to a triangle lies between (REQ-PHYS-018, Notes). If
//! they left it out, a nearer triangle would be passed over before the exact order is asked. So
//! they are held against the exact distance in whole numbers, without a tolerance, and for
//! triangles of the kinds that rounding is hard on (the fifth reading of pull request 1730).

use std::cmp::Ordering;

use super::super::exact::{parts, square, steps, Place, Square};
use super::super::nearest::to_triangle;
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
    let bits = number.to_bits();
    let power = (bits >> 52) as i32 - 1_075;
    let size = if number == 0.0 {
        0
    } else {
        bits & ((1 << 52) - 1) | 1 << 52
    };
    let lowest = power.min(unit);
    let part = |digits: u64, more: i32| {
        Whole::shifted(digits as i32, (power + more - lowest).unsigned_abs())
    };
    let whole = &part(size >> 27, 27) + &part(size & ((1 << 27) - 1), 0);
    let units = Whole::shifted(1, 2 * (unit - lowest).unsigned_abs());
    (&(&whole * &whole) * under).cmp(&(over * &units))
}

/// Whether the two numbers hold the exact distance.
fn hold_it((corners, middle): &Case) -> bool {
    let places = corners.map(|at| -> Place { at.to_array() });
    let numbers = places.iter().flatten().copied().chain(middle.to_array());
    let unit = numbers.map(|number| parts(number).1).min();
    let unit = unit.expect("twelve numbers");
    let exact = square(&places, &steps(middle.to_array(), unit), unit);
    let apart = to_triangle(corners.map(|at| at.as_dvec3()), middle.as_dvec3());
    let least = apart.least.max(0.0);
    apart.least.is_finite()
        && apart.most.is_finite()
        && order_of_square(least, &exact, unit) != Ordering::Greater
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
