//! The order of distances without rounding (REQ-PHYS-018, Notes): the whole numbers that it is made
//! from, at the sizes of an `f32`, and which triangle is the nearest.

use std::cmp::Ordering;

use super::super::exact::{self, nearest, order, square, steps, Place};
use super::super::nearest::to_triangle;
use super::super::whole::Whole;
use super::*;

fn whole(number: i128) -> Whole {
    let digit = |at: u32| Whole::shifted((number >> (16 * at)) as u16 as i32, 16 * at);
    // The highest part has the sign, as in the two's complement.
    let high = Whole::shifted((number >> 112) as i32, 112);
    (0..7).fold(high, |sum, at| &sum + &digit(at))
}

fn random(numbers: &mut Numbers, bits: f32) -> i128 {
    let size = 2.0_f64.powf(numbers.next(0.0, bits).into());
    let high = (f64::from(numbers.next(-1.0, 1.0)) * size) as i128;
    high + numbers.next(-3.0, 3.0) as i128
}

#[test]
fn req_phys_018_whole_numbers_of_any_length_add_multiply_and_compare() {
    let mut numbers = Numbers(7);
    for _ in 0..50_000 {
        let [a, b] = [random(&mut numbers, 62.0), random(&mut numbers, 62.0)];
        let (one, two) = (whole(a), whole(b));
        assert_eq!(&one + &two, whole(a + b), "{a} + {b}");
        assert_eq!(&one - &two, whole(a - b), "{a} - {b}");
        assert_eq!(&one * &two, whole(a * b), "{a} * {b}");
        assert_eq!(one.cmp(&two), a.cmp(&b), "{a} and {b}");
        assert_eq!(one.is_negative(), a < 0, "{a}");
        assert_eq!((&one - &one).bits(), 0, "{a}");
        // (a + b)^2 - (a - b)^2 = 4 a b, with numbers longer than any of the above.
        let long = &(&one * &one) * &(&two * &two);
        let [sum, less] = [&(&long + &one), &(&long - &one)].map(|number| number * number);
        let four = Whole::shifted(4, 0);
        assert_eq!(&sum - &less, &(&long * &one) * &four, "{a}, {b}");
    }
}

/// The longest and the shortest numbers of an `f32` together in one comparison: the numbers in it
/// get 2,700 bits long, and a last bit still decides.
#[test]
fn req_phys_018_the_order_of_distances_holds_at_the_ends_of_an_f32() {
    let (large, small) = (f32::MAX, f32::from_bits(1));
    // The plane through these three is at an angle, and the middle is over the triangle.
    let plane = |corner: f32| {
        [
            [corner, -small, small],
            [-small, corner, -small],
            [small, -small, corner],
        ]
    };
    let (near, far) = (plane(large.next_down()), plane(large));
    for middle in [[0.0; 3], [small, -small, small]] {
        assert_eq!(nearest(&[far, near], middle), Some(1));
        assert_eq!(nearest(&[near, far], middle), Some(0));
        assert_eq!(nearest(&[far, far], middle), Some(0), "as near");
    }
    let unit = exact::parts(small).1;
    let bits = |[one, two]: [[Place; 3]; 2], middle: Place, expected: Ordering| {
        let middle = steps(middle, unit);
        let [one, two] = [one, two].map(|corners| square(&corners, &middle, unit));
        assert_eq!(order(&one, &two), expected);
        (&one.0 * &two.1).bits().max((&two.0 * &one.1).bits())
    };
    let cube = [
        [large, large, large],
        [-large, -large, large],
        [-large, large, -large],
    ];
    let longest = [
        bits([near, far], [small, -small, small], Ordering::Less),
        bits([cube; 2], [small; 3], Ordering::Equal),
    ];
    println!("the longest numbers have {longest:?} bits");
    assert!(longest.iter().all(|bits| *bits > 2_700), "{longest:?}");

    // And at the small end: a step of the smallest number there is.
    let floor = |down: u32| {
        let down = -f32::from_bits(down);
        [[-1.0, down, -1.0], [0.0, down, 2.0], [2.0, down, -1.0]]
    };
    assert_eq!(nearest(&[floor(2), floor(1)], [0.0; 3]), Some(1));
}

/// The square of the exact distance from zero to a triangle with corners in whole numbers, as a
/// fraction, in 128 bits: written apart from the order that it is held against.
fn by_128_bits([a, b, c]: [[i128; 3]; 3]) -> (i128, i128) {
    let less = |a: [i128; 3], b: [i128; 3]| [0, 1, 2].map(|axis| a[axis] - b[axis]);
    let dot = |a: [i128; 3], b: [i128; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // The nearest place is a + p (b - a) + q (c - a), by the least square of its length.
    let (one, two) = (less(b, a), less(c, a));
    let (oo, tt, ot) = (dot(one, one), dot(two, two), dot(one, two));
    let (ao, at) = (dot(a, one), dot(a, two));
    let under = oo * tt - ot * ot;
    let (p, q) = (ot * at - tt * ao, ot * ao - oo * at);
    if under > 0 && p >= 0 && q >= 0 && p + q <= under {
        // dot(a, a) + (p ao + q at) / under
        return (dot(a, a) * under + p * ao + q * at, under);
    }
    let sides = [(a, b), (b, c), (c, a)].map(|(from, to)| {
        let way = less(to, from);
        let (length, along) = (dot(way, way), -dot(from, way));
        if length == 0 || along <= 0 {
            (dot(from, from), 1)
        } else if along >= length {
            (dot(to, to), 1)
        } else {
            (dot(from, from) * length - along * along, length)
        }
    });
    let nearer = |one: (i128, i128), other: (i128, i128)| {
        if other.0 * one.1 < one.0 * other.1 {
            other
        } else {
            one
        }
    };
    nearer(nearer(sides[0], sides[1]), sides[2])
}

/// Triangles of whole numbers, of every thinness, most of them close to zero.
fn triangle(numbers: &mut Numbers) -> [[i128; 3]; 3] {
    let size = 2.0_f32.powf(numbers.next(0.0, 9.0));
    let mut place = |by: f32| Vec3::from([0; 3].map(|_| numbers.next(-by, by)));
    let (a, to, aside, off) = (place(size), place(size), place(2.0), place(3.0));
    let (part, other) = (numbers.next(-0.2, 1.2), numbers.next(0.0, 1.0));
    let (b, c) = (a + to, a + to * part + aside);
    let middle = a.lerp(b, other).lerp(c, numbers.next(0.0, 1.0)) + off;
    [a, b, c].map(|at| (at - middle).round().to_array().map(|axis| axis as i128))
}

/// Of 50,000 pairs of triangles the order gives the nearer one, and the first of two that are as
/// near. And the two numbers in `f64` that sort out the clear cases hold the exact distance.
#[test]
fn req_phys_018_the_exact_order_is_that_of_the_true_distances() {
    let mut numbers = Numbers(41);
    let (mut as_near, mut under) = (0, 0);
    for _ in 0..50_000 {
        let pair = [triangle(&mut numbers), triangle(&mut numbers)];
        let [one, two] = pair.map(by_128_bits);
        let (left, right) = (two.0 * one.1, one.0 * two.1);
        let places = pair.map(|corners| corners.map(|at| -> Place { at.map(|axis| axis as f32) }));
        let found = nearest(&places, [0.0; 3]);
        assert_eq!(found, Some(usize::from(left < right)), "{pair:?}");
        as_near += u32::from(left == right);
        under += u32::from(one.1 > 1);
        let distance = (one.0 as f64 / one.1 as f64).sqrt();
        // That number itself is rounded four times.
        let rounded = distance * 2.0 * f64::EPSILON;
        let apart = to_triangle(places[0].map(|at| Vec3::from(at).as_dvec3()), DVec3::ZERO);
        let holds = apart.least <= distance + rounded && distance - rounded <= apart.most;
        assert!(holds, "{apart:?} without {distance:e}: {:?}", pair[0]);
    }
    assert!(
        as_near > 50 && under > 20_000,
        "{as_near} as near, {under} on a side or the plane"
    );
}
