//! The sine and the cosine of an angle, made of sums and products only.
//!
//! A processor gives the same bits for a sum and a product on every machine. The sine of
//! the standard library comes from the library of the machine, which may round its last
//! digit another way. A road is made from its document on each machine, and has to be the
//! same road on all of them: a race is the same race only then (issue #1597).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// One over the factorials of the odd numbers from 3 to 21, for the sine.
const SINE: [f64; 10] = [
    1.0 / 6.0,
    1.0 / 120.0,
    1.0 / 5040.0,
    1.0 / 362_880.0,
    1.0 / 39_916_800.0,
    1.0 / 6_227_020_800.0,
    1.0 / 1_307_674_368_000.0,
    1.0 / 355_687_428_096_000.0,
    1.0 / 121_645_100_408_832_000.0,
    1.0 / 51_090_942_171_709_440_000.0,
];
/// One over the factorials of the even numbers from 2 to 20, for the cosine.
const COSINE: [f64; 10] = [
    1.0 / 2.0,
    1.0 / 24.0,
    1.0 / 720.0,
    1.0 / 40_320.0,
    1.0 / 3_628_800.0,
    1.0 / 479_001_600.0,
    1.0 / 87_178_291_200.0,
    1.0 / 20_922_789_888_000.0,
    1.0 / 6_402_373_705_728_000.0,
    1.0 / 2_432_902_008_176_640_000.0,
];

/// The sine and the cosine of an angle in radians, to fifteen digits.
pub(super) fn sin_cos(angle: f64) -> (f64, f64) {
    // Into half a turn each way, then into a quarter turn: sin(pi - x) is sin(x), and the
    // cosine changes its sign.
    let mut x = angle - TAU * (angle / TAU).round();
    let mut sign = 1.0;
    if x > FRAC_PI_2 {
        x = PI - x;
        sign = -1.0;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
        sign = -1.0;
    }
    let square = x * x;
    (
        x - x * square * series(&SINE, square),
        sign * (1.0 - square * series(&COSINE, square)),
    )
}

/// `c0 - c1 s + c2 s² - ...`, from the last term to the first.
fn series(terms: &[f64; 10], square: f64) -> f64 {
    let mut sum = 0.0;
    for term in terms.iter().rev() {
        sum = term - square * sum;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sine_and_the_cosine_are_those_of_the_machine_to_fifteen_digits() {
        // Half a turn each way: a bank is less than a quarter turn.
        for step in -1280..=1280 {
            let angle = f64::from(step) * 0.0025;
            let (sine, cosine) = sin_cos(angle);
            assert!((sine - angle.sin()).abs() < 1.0e-15, "sin {angle}: {sine}");
            assert!(
                (cosine - angle.cos()).abs() < 1.0e-15,
                "cos {angle}: {cosine}"
            );
        }
    }
}
