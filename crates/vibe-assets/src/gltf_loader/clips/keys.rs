//! The keys of a value that changes over time, and the value between them.

use gltf::animation::Interpolation;

/// How late a key may be against the time asked for and still count as reached, in seconds. It
/// takes up the rounding of the times, so that a step comes in the pose that it belongs to.
const ROUNDING: f32 = 1e-4;

/// Values of `N` numbers at times, as an animation of glTF has them.
pub(super) struct Keys<const N: usize> {
    times: Vec<f32>,
    /// One value for each time, or three for [`Interpolation::CubicSpline`]: the slope before
    /// the key, the value and the slope after it.
    values: Vec<[f32; N]>,
    how: Interpolation,
}

impl<const N: usize> Keys<N> {
    /// The keys, or what is wrong with them.
    pub fn new(times: Vec<f32>, values: Vec<[f32; N]>, how: Interpolation) -> Result<Self, String> {
        let for_each = if how == Interpolation::CubicSpline {
            3
        } else {
            1
        };
        if times.is_empty() || times.len().checked_mul(for_each) != Some(values.len()) {
            let (times, values) = (times.len(), values.len());
            return Err(format!("has {values} values for {times} times"));
        }
        let rises = times.windows(2).all(|pair| pair[0] < pair[1]);
        if !rises || !times.iter().all(|time| time.is_finite() && *time >= 0.0) {
            return Err("has times that do not rise from 0".into());
        }
        if !values.iter().flatten().all(|value| value.is_finite()) {
            return Err("has a value that is not a number".into());
        }
        Ok(Self { times, values, how })
    }

    /// The value at `time`. Before the first key and after the last one it does not change.
    /// `between` gives the value a part of the way from one key to the next.
    pub fn at(&self, time: f32, between: impl Fn([f32; N], [f32; N], f32) -> [f32; N]) -> [f32; N] {
        let next = self.times.partition_point(|key| *key <= time + ROUNDING);
        if next == 0 {
            return self.value(0);
        }
        let key = next - 1;
        if next == self.times.len() || self.how == Interpolation::Step {
            return self.value(key);
        }
        let length = self.times[next] - self.times[key];
        let part = ((time - self.times[key]) / length).clamp(0.0, 1.0);
        if self.how == Interpolation::CubicSpline {
            self.on_curve(key, part, length)
        } else {
            between(self.value(key), self.value(next), part)
        }
    }

    /// The value of a key.
    fn value(&self, key: usize) -> [f32; N] {
        if self.how == Interpolation::CubicSpline {
            self.values[3 * key + 1]
        } else {
            self.values[key]
        }
    }

    /// The value on the curve of the third degree that has the values and the slopes of the key
    /// and of the next one, as glTF defines it.
    fn on_curve(&self, key: usize, part: f32, length: f32) -> [f32; N] {
        let (from, to) = (self.value(key), self.value(key + 1));
        let (leaving, arriving) = (self.values[3 * key + 2], self.values[3 * key + 3]);
        let (square, cube) = (part * part, part * part * part);
        std::array::from_fn(|i| {
            (2.0 * cube - 3.0 * square + 1.0) * from[i]
                + length * (cube - 2.0 * square + part) * leaving[i]
                + (3.0 * square - 2.0 * cube) * to[i]
                + length * (cube - square) * arriving[i]
        })
    }
}

impl Keys<3> {
    /// The values at `times`, on straight lines between the keys.
    pub fn at_all(&self, times: &[f32]) -> Vec<[f32; 3]> {
        let straight = |a: [f32; 3], b: [f32; 3], part: f32| {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
        };
        times.iter().map(|&time| self.at(time, straight)).collect()
    }
}
