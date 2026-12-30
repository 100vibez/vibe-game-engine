//! The ripples that a wind makes on level water (REQ-RND-164).

use std::f64::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Lets a wind make the ripples of [`LevelWater`](crate::LevelWater): how steep and how long they
/// are, where they go, and where the water lies still for a while.
///
/// It belongs on the entity that has the `LevelWater`. That one alone does not change without it.
/// [`LevelWater::ripples`](crate::LevelWater::ripples) multiplies the slopes here, too: at 0 the
/// water is still in any wind, and takes the time of a wind all the same.
///
/// ```
/// use vibe_renderer::WaterWind;
///
/// // A light wind over a pond of 60 m, with still patches.
/// let pond = WaterWind {
///     speed: 2.5,
///     toward: [1.0, 0.3],
///     gusts: 0.8,
///     open_water: 60.0,
/// };
/// assert!(pond.speed > 1.0, "under 1 m/s water stays smooth");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterWind {
    /// The mean speed of the wind over the water, in m/s.
    pub speed: f32,
    /// Where the wind blows to, along X and Z of the world. Its length does not matter.
    pub toward: [f32; 2],
    /// How much stronger and weaker than the mean the wind is from place to place, as a part of
    /// it: 0 for an even wind, 1 for one that stops in some places and is twice as strong in others.
    pub gusts: f32,
    /// How far the wind has gone over open water, in metres. The waves of a pond are short, also
    /// in a strong wind.
    pub open_water: f32,
}
vibe_core::component!(WaterWind);

impl Default for WaterWind {
    fn default() -> Self {
        Self {
            speed: 3.0,
            toward: [1.0, 0.0],
            gusts: 0.6,
            open_water: 100.0,
        }
    }
}

/// The most waves that a frame draws.
pub(super) const MOST: usize = 16;

const GRAVITY: f64 = 9.81;
/// The surface tension of water over its density, in m³/s².
const TENSION: f64 = 7.4e-5;
/// The shortest waves that count, in metres.
const SHORTEST: f64 = 0.01;
/// The steepest that the drawn waves come together, in standard deviations of their slope. Steeper
/// ones are as rare as 1 in 90, and are held there.
pub(super) const STEEPEST_WAVES: f32 = 3.0;
/// How far the small ripples are tilted, in standard deviations of their slope.
pub(super) const WIDEST_TILT: f32 = 2.5;
/// The size of the larger gusts in metres.
const GUST: f64 = 22.0;
/// The gusts repeat after so many of their size.
const GUSTS: f64 = 1024.0;

/// The part of `WaterView` in `surface/level_water.wgsl` that tells the wind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct WindUniform {
    /// Of each wave: the number of turns in 2π metres along X and Z, where it is at the origin,
    /// and its height in a wind that makes a mean square slope of 1.
    waves: [[f32; 4]; MOST],
    /// The place that the waves are counted from, along X and Z, and where the gusts are (zw).
    origin: [f32; 4],
    /// The mean speed (x), the gusts (y), the mean square slope of the waves that are too short
    /// to be drawn, in the same wind (z), and the size of the gusts (w).
    air: [f32; 4],
}

/// The angular speed of a wave with `k` turns in 2π metres.
fn turning(k: f64) -> f64 {
    (GRAVITY * k + TENSION * k.powi(3)).sqrt()
}

/// The number of turns in 2π metres of the strongest waves of a wind that has blown over so many
/// metres of water (Hasselmann and others, 1973), and of those of the open sea.
fn strongest(speed: f64, open_water: f64) -> (f64, f64) {
    let sea = 0.77 * GRAVITY / (speed * speed);
    let reach = GRAVITY * open_water / (speed * speed);
    let turning = TAU * 3.5 * GRAVITY / speed * reach.powf(-0.33);
    (turns_of(turning).max(sea), sea)
}

/// The number of turns in 2π metres of a wave with an angular speed: what [`turning`] undoes.
fn turns_of(turning: f64) -> f64 {
    let square = turning * turning;
    // Newton's way. It begins above the answer and the curve bends upwards, so each step comes
    // nearer from the same side.
    let mut k = square / GRAVITY;
    for _ in 0..12 {
        let over = GRAVITY * k + TENSION * k.powi(3) - square;
        k -= over / (GRAVITY + 3.0 * TENSION * k * k);
    }
    k
}

/// The mean square slope that a wind gives open water (Cox and Munk, 1954). Below 1 m/s a wind
/// makes no ripples.
pub(super) fn mean_square_slope(speed: f32) -> f32 {
    let begun = ((speed - 0.8) / 1.7).clamp(0.0, 1.0);
    begun * begun * (3.0 - 2.0 * begun) * (0.003 + 0.00512 * speed)
}

impl WaterWind {
    fn mean(&self) -> f64 {
        f64::from(self.speed.clamp(0.0, 25.0))
    }

    /// The mean speed for the lengths of the waves, which a wind of no speed does not have.
    fn that_makes_waves(&self) -> f64 {
        self.mean().max(0.5)
    }

    /// The turns in 2π metres of the longest waves that count, and the logarithm of how many
    /// times longer they are than the shortest.
    fn waves(&self) -> (f64, f64) {
        let (peak, _) = strongest(
            self.that_makes_waves(),
            f64::from(self.open_water.clamp(1.0, 1e5)),
        );
        let longest = peak / 1.5;
        (longest, (TAU / SHORTEST / longest).ln())
    }

    /// The part of the mean square slope of open sea that this water has: each octave of waves is
    /// as steep as the next, and a pond has fewer of them.
    fn share(&self) -> f64 {
        let (longest, all) = self.waves();
        let (_, sea) = strongest(self.that_makes_waves(), 1.0);
        all / (TAU / SHORTEST / sea.min(longest)).ln()
    }

    /// The waves for a frame at `time`, counted from `eye`.
    pub(super) fn uniform(&self, count: usize, time: f64, eye: Vec3) -> WindUniform {
        let count = count.clamp(1, MOST);
        let speed = self.mean();
        let (longest, all) = self.waves();
        let share = self.share();
        let drawn = (1.2 + 0.125 * count as f64).min(all);
        let step = drawn / count as f64;
        let slope = (2.0 * share * step / all).sqrt();
        let [x, z] = self.toward.map(f64::from);
        let toward = if x == 0.0 && z == 0.0 {
            0.0
        } else {
            z.atan2(x)
        };
        let mut waves = [[0.0; 4]; MOST];
        for (number, wave) in waves.iter_mut().take(count).enumerate() {
            let n = number as f64;
            // Numbers that lie apart from each other, however many are taken.
            let [aside, begin, off] =
                [0.618_034, 0.754_878, 0.569_84].map(|part| (n + 1.0) * part % 1.0);
            let k = longest * (step * (n + off)).exp();
            let angle = toward + (aside * 2.0 - 1.0) * (0.6 + 0.5 * n / count as f64);
            let (kx, kz) = (k * angle.cos(), k * angle.sin());
            let turned = kx * f64::from(eye.x) + kz * f64::from(eye.z) - turning(k) * time;
            let phase = (turned + begin * TAU).rem_euclid(TAU);
            *wave = [kx, kz, phase, slope / k].map(|v| v as f32);
        }
        let drift = |along: f64| (-along * speed * time / GUST).rem_euclid(GUSTS) as f32;
        WindUniform {
            waves,
            origin: [eye.x, eye.z, drift(toward.cos()), drift(toward.sin())],
            air: [
                speed as f32,
                self.gusts.clamp(0.0, 1.0),
                (share * (1.0 - drawn / all)) as f32,
                GUST as f32,
            ],
        }
    }

    /// The steepest slope that a part of the water can have: the waves up to
    /// [`STEEPEST_WAVES`], and the small ripples on them up to [`WIDEST_TILT`].
    pub(super) fn steepest(&self, ripples: f32) -> f32 {
        let speed = self.speed.clamp(0.0, 25.0) * (1.0 + self.gusts.clamp(0.0, 1.0));
        let along = 0.5 * mean_square_slope(speed) * self.share() as f32;
        let one = ripples * along.sqrt();
        let waves = STEEPEST_WAVES * one;
        waves + WIDEST_TILT * one * waves.hypot(1.0)
    }
}

#[cfg(test)]
mod slope_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn wind(speed: f32) -> WaterWind {
        WaterWind {
            speed,
            ..WaterWind::default()
        }
    }

    // REQ-RND-164, criterion 2
    #[test]
    fn req_rnd_164_each_wave_goes_at_the_speed_of_its_length() {
        let step = 0.01;
        for toward in [[1.0, 0.0], [-1.0, 2.0]] {
            let wind = WaterWind {
                toward,
                ..wind(4.0)
            };
            let now = wind.uniform(MOST, 100.0, Vec3::ZERO).waves;
            let later = wind.uniform(MOST, 100.0 + step, Vec3::ZERO).waves;
            for ([x, z, begin, _], [.., end, _]) in now.into_iter().zip(later) {
                let k = f64::from(x.hypot(z));
                let turned = f64::from(begin - end).rem_euclid(TAU);
                // Gravity for the long ones, surface tension for the short ones.
                let speed = (9.81 / k + 7.4e-5 * k).sqrt();
                let gone = turned / k / step;
                assert!((gone / speed - 1.0).abs() < 0.01, "{gone} m/s, not {speed}");
                assert!(x * toward[0] + z * toward[1] > 0.0, "against the wind");
            }
        }
        // The slowest wave of water is 1.7 cm long and goes 23 cm in a second.
        let slowest = turning(TAU / 0.017) / (TAU / 0.017);
        assert!((slowest - 0.231).abs() < 0.002, "{slowest} m/s");
    }

    // REQ-RND-164, criteria 3, 4 and 8: also a puddle in the weakest wind has waves.
    #[test]
    fn req_rnd_164_every_wind_and_size_of_water_gives_numbers() {
        for speed in [0.0, 0.5, 0.9, 1.0, 3.0, 25.0, 90.0] {
            for open_water in [0.0, 1.0, 3.0, 100.0, 1e7] {
                let wind = WaterWind {
                    open_water,
                    ..wind(speed)
                };
                let uniform = wind.uniform(12, 1.2, Vec3::ZERO);
                let mut numbers = uniform.waves[..12].iter().flatten().chain(&uniform.air);
                assert!(numbers.all(|number| number.is_finite()), "{wind:?}");
                assert!(uniform.waves[..12].iter().all(|wave| wave[3] > 0.0));
                assert!(wind.steepest(1.0).is_finite() && wind.steepest(1.0) >= 0.0);
                let (longest, all) = wind.waves();
                assert!(TAU / longest > 1.3 * SHORTEST && all > 0.0, "{wind:?}");
            }
        }
        for asked in [0.5, 5.0, 60.0, 130.0, 600.0] {
            let found = turning(turns_of(asked));
            assert!((found / asked - 1.0).abs() < 1e-9, "{found} for {asked}");
        }
    }

    // REQ-RND-164, criterion 4
    #[test]
    fn req_rnd_164_without_a_wind_nothing_moves() {
        let still = WaterWind {
            gusts: 1.0,
            ..wind(0.0)
        };
        let uniform = |time| still.uniform(12, time, Vec3::ZERO);
        assert_eq!(uniform(8.0).air[0], 0.0, "the gusts make a wind of it");
        assert_eq!(uniform(8.0).origin, uniform(8.5).origin);
        assert_eq!(still.steepest(2.0), 0.0);
    }

    // REQ-RND-164, criterion 3
    #[test]
    fn req_rnd_164_all_counts_of_waves_are_as_steep_as_the_wind() {
        for wind in [wind(1.5), wind(3.0), wind(12.0)] {
            for count in [4, 8, 12, 16] {
                let uniform = wind.uniform(count, 0.0, Vec3::ZERO);
                let slopes = uniform
                    .waves
                    .iter()
                    .map(|[x, z, _, high]| x.hypot(*z) * high);
                let drawn: f32 = slopes.map(|slope| 0.5 * slope * slope).sum();
                let all = drawn + uniform.air[2];
                assert!((all - wind.share() as f32).abs() < 1e-4, "{count}: {all}");
                assert!(uniform.air[2] >= 0.0);
            }
        }
        // Cox and Munk: open sea in 10 m/s.
        assert!((mean_square_slope(10.0) - 0.0542).abs() < 1e-4);
        assert_eq!(mean_square_slope(0.7), 0.0);
    }

    // REQ-RND-164, criterion 8: the shader tilts the normal of a wave, whose length is 1.
    #[test]
    fn req_rnd_164_the_steepest_slope_is_that_of_a_small_ripple_on_a_steep_wave() {
        for (speed, gusts, ripples) in [(1.5, 0.0, 1.0), (3.0, 0.6, 0.5), (25.0, 1.0, 2.0)] {
            let wind = WaterWind {
                gusts,
                ..wind(speed)
            };
            let strongest = mean_square_slope(speed * (1.0 + gusts)) * wind.share() as f32;
            let deviation = ripples * (strongest / 2.0).sqrt();
            let wave = Vec3::new(3.0 * deviation, 1.0, 0.0).normalize();
            let tilted = wave + Vec3::X * 2.5 * deviation;
            let found = wind.steepest(ripples) / (tilted.x / tilted.y);
            assert!((found - 1.0).abs() < 1e-3, "{speed} m/s: {found} times");
        }
    }

    // REQ-RND-164, criterion 4
    #[test]
    fn req_rnd_164_a_pond_has_shorter_waves_than_a_lake() {
        let longest = |speed, open_water| {
            let wind = WaterWind {
                open_water,
                ..wind(speed)
            };
            TAU / wind.waves().0
        };
        assert!(
            (0.3..0.5).contains(&longest(3.0, 100.0)),
            "{}",
            longest(3.0, 100.0)
        );
        assert!(longest(3.0, 5000.0) > 3.0 * longest(3.0, 100.0));
        assert!(longest(8.0, 100.0) > longest(3.0, 100.0));
    }
}
