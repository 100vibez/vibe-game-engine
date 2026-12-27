//! Angles made of sums, products and divisions only, so that the same keys give the same
//! lap on every machine (issue #1597). The sine of the standard library comes from the
//! library of the machine, which may round its last digit another way.

use std::f32::consts::FRAC_PI_2;

/// The tangent of an angle in radians, for less than a quarter turn each way.
pub fn tangent(angle: f32) -> f32 {
    let s = angle * angle;
    let sine = 1.0 / 362_880.0;
    let sine = sine * s - 1.0 / 5040.0;
    let sine = sine * s + 1.0 / 120.0;
    let sine = sine * s - 1.0 / 6.0;
    let sine = angle + angle * s * sine;
    let cosine = 1.0 / 40320.0;
    let cosine = cosine * s - 1.0 / 720.0;
    let cosine = cosine * s + 1.0 / 24.0;
    let cosine = cosine * s - 0.5;
    sine / (1.0 + s * cosine)
}

/// The angle in radians of a tangent (Abramowitz and Stegun 1964, "Handbook of
/// Mathematical Functions", 4.4.49).
pub fn angle(tangent: f32) -> f32 {
    let wide = tangent.abs();
    let x = if wide <= 1.0 { wide } else { 1.0 / wide };
    let s = x * x;
    let sum = 0.002_866_225_8;
    let sum = sum * s - 0.016_165_737;
    let sum = sum * s + 0.042_909_615;
    let sum = sum * s - 0.075_289_64;
    let sum = sum * s + 0.106_562_64;
    let sum = sum * s - 0.142_089;
    let sum = sum * s + 0.199_935_51;
    let sum = sum * s - 0.333_331_47;
    let small = x + x * s * sum;
    let angle = if wide <= 1.0 {
        small
    } else {
        FRAC_PI_2 - small
    };
    angle.copysign(tangent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_angles_are_those_of_the_machine_to_six_digits() {
        for step in -100..=100 {
            let x = step as f32 * 0.01;
            assert!((tangent(x) - x.tan()).abs() < 2.0e-6, "tan {x}");
            assert!(
                (angle(x * 3.0) - (x * 3.0).atan()).abs() < 1.0e-6,
                "atan {x}"
            );
        }
    }
}
