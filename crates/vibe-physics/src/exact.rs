//! Functions of an angle that give the same bits on every machine (REQ-PHYS-044).
//!
//! The sine and the cosine of the standard library come from the library of the machine,
//! and that may round the last digit another way on another machine. These are made of
//! sums, products and divisions only, which a processor rounds alike everywhere.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The sine and the cosine of an angle in radians, to seven digits.
pub(crate) fn sin_cos(angle: f32) -> (f32, f32) {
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
    let s = x * x;
    // The series of each, as far as the digits of `f32` go at a quarter turn.
    let sine = 1.0 / 6_227_020_800.0;
    let sine = sine * s - 1.0 / 39_916_800.0;
    let sine = sine * s + 1.0 / 362_880.0;
    let sine = sine * s - 1.0 / 5040.0;
    let sine = sine * s + 1.0 / 120.0;
    let sine = sine * s - 1.0 / 6.0;
    let sine = x + x * s * sine;
    let cosine = 1.0 / 479_001_600.0;
    let cosine = cosine * s - 1.0 / 3_628_800.0;
    let cosine = cosine * s + 1.0 / 40320.0;
    let cosine = cosine * s - 1.0 / 720.0;
    let cosine = cosine * s + 1.0 / 24.0;
    let cosine = cosine * s - 0.5;
    (sine, sign * (1.0 + s * cosine))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sine_and_the_cosine_are_those_of_the_machine_to_seven_digits() {
        for step in -2000..=2000 {
            let angle = step as f32 * 0.005;
            let (sine, cosine) = sin_cos(angle);
            assert!((sine - angle.sin()).abs() < 5.0e-7, "sin {angle}: {sine}");
            assert!(
                (cosine - angle.cos()).abs() < 5.0e-7,
                "cos {angle}: {cosine}"
            );
        }
    }
}
