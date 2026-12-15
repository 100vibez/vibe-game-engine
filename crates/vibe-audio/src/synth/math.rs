//! The few functions of a computed sound that are not plain arithmetic, written with additions
//! and multiplications only.
//!
//! The sine, power and tangent of the standard library come from the system's math library,
//! whose last bits differ between systems. Addition, multiplication and division of IEEE 754
//! numbers are exact to the bit everywhere, so a sound computed with these functions is the
//! same on every machine.

/// The largest whole number not above `x`, for `x` within ±2^31. The conversion to an
/// integer is one instruction, where `f32::floor` is a call into the math library on
/// processors without SSE 4.1; both are exact.
pub(crate) fn floor(x: f32) -> f32 {
    let whole = x as i32 as f32;
    if whole > x {
        whole - 1.0
    } else {
        whole
    }
}

/// `x` less the largest whole number not above it: from 0 to below 1.
pub(crate) fn fract(x: f32) -> f32 {
    x - floor(x)
}

/// `2^x`, within about 2 parts in 10^7. `x` is clamped to [-126, 127].
pub(crate) fn exp2(x: f32) -> f32 {
    let x = x.clamp(-126.0, 127.0);
    let whole = floor(x + 0.5);
    // e^y with y = (x - whole) ln 2 in [-0.35, 0.35]: the series to y^7 is within 1e-8.
    let y = (x - whole) * std::f32::consts::LN_2;
    let mut sum = 1.0 / 5040.0;
    for divisor in [720.0, 120.0, 24.0, 6.0, 2.0, 1.0, 1.0] {
        sum = sum * y + 1.0 / divisor;
    }
    // 2^whole, built from its exponent bits: `whole` is in [-126, 127].
    let scale = f32::from_bits(((whole as i32 + 127) as u32) << 23);
    sum * scale
}

/// `sin(2π t)`: the sine of `t` turns, within about 1 part in 10^7.
pub(crate) fn sin_turns(t: f32) -> f32 {
    let mut t = t - floor(t + 0.5);
    // Fold [-0.5, 0.5] onto [-0.25, 0.25], where the series converges fast.
    if t > 0.25 {
        t = 0.5 - t;
    } else if t < -0.25 {
        t = -0.5 - t;
    }
    let x = std::f32::consts::TAU * t;
    let x2 = x * x;
    // x - x^3/3! + ... - x^11/11! + x^13/13!, within 1e-9 for |x| <= π/2.
    let mut sum = 1.0 / 6_227_020_800.0;
    for (sign, divisor) in [
        (-1.0, 39_916_800.0),
        (1.0, 362_880.0),
        (-1.0, 5_040.0),
        (1.0, 120.0),
        (-1.0, 6.0),
        (1.0, 1.0),
    ] {
        sum = sum * x2 + sign / divisor;
    }
    sum * x
}

/// `tan(π x)` for `x` in [0, 0.5): the warped gain of a filter whose cutoff is `x` times the
/// rate.
pub(crate) fn tan_half_turns(x: f32) -> f32 {
    let half = 0.5 * x;
    sin_turns(half) / sin_turns(half + 0.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(ours: f32, theirs: f64, relative: f64) -> bool {
        (f64::from(ours) - theirs).abs() <= relative * theirs.abs().max(1e-3)
    }

    #[test]
    fn floor_and_fract_follow_the_standard_library() {
        for x in [
            -3.5_f32,
            -2.0,
            -0.25,
            -0.0,
            0.0,
            0.75,
            1.0,
            7.999,
            1e6 + 0.5,
        ] {
            assert_eq!(floor(x), x.floor(), "{x}");
            assert_eq!(fract(x), x - x.floor(), "{x}");
        }
    }

    #[test]
    fn exp2_follows_the_power_of_the_standard_library() {
        for step in -4000..=4000 {
            let x = step as f32 * 0.01;
            let theirs = f64::from(x).exp2();
            assert!(close(exp2(x), theirs, 3e-7), "2^{x}: {} {theirs}", exp2(x));
        }
        assert_eq!(exp2(0.0), 1.0);
        assert!(exp2(500.0).is_finite() && exp2(-500.0) > 0.0);
    }

    #[test]
    fn sin_turns_follows_the_sine_of_the_standard_library() {
        for step in -3000..=3000 {
            let t = step as f32 * 0.001;
            let theirs = (std::f64::consts::TAU * f64::from(t)).sin();
            let ours = sin_turns(t);
            assert!(
                (f64::from(ours) - theirs).abs() < 3e-7,
                "sin {t}: {ours} {theirs}"
            );
        }
    }

    #[test]
    fn tan_half_turns_follows_the_tangent_of_the_standard_library() {
        for step in 1..450 {
            let x = step as f32 * 0.001;
            let theirs = (std::f64::consts::PI * f64::from(x)).tan();
            assert!(close(tan_half_turns(x), theirs, 1e-6), "tan {x}");
        }
    }
}
