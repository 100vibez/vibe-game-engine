//! The random numbers of the film grain: a tile that repeats without an edge, softened to
//! the size of a grain (ADR-0180).

/// The texels of a side of the tile. The shader has the same number.
pub(super) const SIDE: usize = 256;
/// The values of a texel: three for the colours, and one for the brightness.
const VALUES: usize = 4;
/// The values of a row.
const ROW: usize = SIDE * VALUES;
/// What stands for 1 in the tile: a spread of 1/4, so that four spreads fit.
pub(super) const SPREAD: f32 = 0.25;

/// The part of the grain in which the three colours differ. The rest is brightness.
const COLOUR: f32 = 0.35;

/// A tile that is being made, one step in each frame, so that no frame waits for all of it.
pub(super) struct Making {
    pub pixels: f32,
    weights: Vec<f32>,
    noise: Vec<f32>,
    done: Step,
}

/// What of a tile is made.
enum Step {
    Nothing,
    Noise,
    Across,
    Down,
}

impl Making {
    /// Begins a tile whose grains are `pixels` wide.
    pub fn new(pixels: f32) -> Self {
        Self {
            pixels,
            weights: weights(0.5 * pixels),
            noise: Vec::new(),
            done: Step::Nothing,
        }
    }

    /// Makes the next part. The last one returns the texels, as signed bytes: the grain of
    /// red, green and blue, each with a mean of 0 and a spread of [`SPREAD`], and a fourth
    /// value that nothing reads.
    pub fn step(&mut self) -> Option<Vec<i8>> {
        let (noise, done) = match self.done {
            Step::Nothing => (random_values(), Step::Noise),
            Step::Noise => (soften_across(&self.noise, &self.weights), Step::Across),
            Step::Across => (soften_down(&self.noise, &self.weights), Step::Down),
            Step::Down => return Some(bytes(&mut self.noise)),
        };
        (self.noise, self.done) = (noise, done);
        None
    }
}

/// The values with a mean of 0 and the spread of the tile, as signed bytes.
fn bytes(noise: &mut [f32]) -> Vec<i8> {
    let [mean, scale] = levels(noise);
    for texel in noise.as_chunks_mut::<VALUES>().0 {
        for i in 0..VALUES {
            texel[i] = ((texel[i] - mean[i]) * scale[i]).clamp(-127.0, 127.0);
        }
    }
    // Beside this number the last bits of a float are a whole number, rounded to the nearest.
    // This way the compiler makes many at once.
    let whole = |value: &f32| (value + 12_582_912.0).to_bits() as i8;
    noise.iter().map(whole).collect()
}

/// Random values around 0. The three colours of a texel share most of their value.
fn random_values() -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut values = vec![0.0; SIDE * ROW];
    let brightness = (1.0 - COLOUR * COLOUR).sqrt();
    for texel in values.as_chunks_mut::<VALUES>().0 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = state;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        bits ^= bits >> 31;
        // The sum of two random bytes is most often in the middle.
        let sums = (bits & 0x00FF_00FF_00FF_00FF) + ((bits >> 8) & 0x00FF_00FF_00FF_00FF);
        let value = |i: usize| f32::from((sums >> (16 * i)) as u16) - 255.0;
        let common = value(3) * brightness;
        for (i, to) in texel.iter_mut().enumerate() {
            *to = common + value(i) * COLOUR;
        }
    }
    values
}

/// The weights of a softening with a bell of the spread `spread`, from the middle outwards.
fn weights(spread: f32) -> Vec<f32> {
    let reach = (spread * 3.0).ceil() as usize;
    (0..=reach)
        .map(|far| (-0.5 * (far as f32 / spread).powi(2)).exp())
        .collect()
}

/// Adds `weight` parts of `from` to `to`.
fn add(to: &mut [f32], from: &[f32], weight: f32) {
    for (to, from) in to.iter_mut().zip(from) {
        *to += from * weight;
    }
}

/// Softens a row: `at` gives the values that stand some steps away from it.
fn soften<'a>(to: &mut [f32], weights: &[f32], at: impl Fn(isize) -> &'a [f32]) {
    add(to, at(0), weights[0]);
    for (far, weight) in (1..).zip(&weights[1..]) {
        add(to, at(far), *weight);
        add(to, at(-far), *weight);
    }
}

fn soften_across(noise: &[f32], weights: &[f32]) -> Vec<f32> {
    let mut soft = vec![0.0; noise.len()];
    let edge = (weights.len() - 1) * VALUES;
    let mut wide = Vec::with_capacity(ROW + 2 * edge);
    for (to, from) in soft
        .as_chunks_mut::<ROW>()
        .0
        .iter_mut()
        .zip(noise.as_chunks::<ROW>().0)
    {
        // The row goes on at its other end, so that the tile repeats without an edge.
        wide.clear();
        wide.extend_from_slice(&from[ROW - edge..]);
        wide.extend_from_slice(from);
        wide.extend_from_slice(&from[..edge]);
        let texels = |far: isize| &wide[edge.wrapping_add_signed(far * VALUES as isize)..];
        soften(to, weights, texels);
    }
    soft
}

fn soften_down(noise: &[f32], weights: &[f32]) -> Vec<f32> {
    let mut soft = vec![0.0; noise.len()];
    for (y, to) in soft.as_chunks_mut::<ROW>().0.iter_mut().enumerate() {
        let rows = |far: isize| &noise[(y + SIDE).wrapping_add_signed(far) % SIDE * ROW..][..ROW];
        soften(to, weights, rows);
    }
    soft
}

/// The sums of the values of a row, and of their squares.
fn sums_of(row: &[f32; ROW]) -> [[f32; VALUES]; 2] {
    let mut sum = [0.0_f32; VALUES];
    let mut square = [0.0_f32; VALUES];
    for texel in row.as_chunks::<VALUES>().0 {
        for i in 0..VALUES {
            sum[i] += texel[i];
            square[i] += texel[i] * texel[i];
        }
    }
    [sum, square]
}

/// The mean of each value, and the factor that gives it the spread of the tile.
fn levels(noise: &[f32]) -> [[f32; VALUES]; 2] {
    let count = (SIDE * SIDE) as f32;
    let mut sums = [0.0_f32; VALUES];
    let mut squares = [0.0_f32; VALUES];
    for row in noise.as_chunks::<ROW>().0 {
        let [sum, square] = sums_of(row);
        for i in 0..VALUES {
            sums[i] += sum[i];
            squares[i] += square[i];
        }
    }
    let mean = sums.map(|sum| sum / count);
    let scale = std::array::from_fn(|i| {
        let spread = (squares[i] / count - mean[i] * mean[i]).sqrt();
        SPREAD * f32::from(i8::MAX) / spread
    });
    [mean, scale]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texels(pixels: f32) -> Vec<i8> {
        let mut making = Making::new(pixels);
        std::iter::repeat_with(|| making.step())
            .take(4)
            .last()
            .flatten()
            .expect("four steps make a tile")
    }

    fn value(texels: &[i8], x: usize, y: usize, i: usize) -> f32 {
        f32::from(texels[(y % SIDE * SIDE + x % SIDE) * VALUES + i]) / 127.0 / SPREAD
    }

    /// The mean of `of` over all texels.
    fn mean(of: impl Fn(usize, usize) -> f32) -> f32 {
        let sum: f64 = (0..SIDE * SIDE)
            .map(|at| f64::from(of(at % SIDE, at / SIDE)))
            .sum();
        (sum / (SIDE * SIDE) as f64) as f32
    }

    /// The mean square of the steps from the column `x` to the next one.
    fn step_after(at: impl Fn(usize, usize) -> f32, x: usize) -> f32 {
        let all = (0..SIDE).map(|y| (at(x + 1, y) - at(x, y)).powi(2));
        all.sum::<f32>() / SIDE as f32
    }

    // REQ-RND-101, criterion 3
    #[test]
    fn req_rnd_101_a_tile_has_no_mean_the_same_spread_and_no_edge_at_any_size() {
        for pixels in [0.5, 1.0, 4.0 / 3.0, 2.0, 8.0] {
            let tile = texels(pixels);
            assert_eq!(tile.len(), SIDE * SIDE * 4);
            for i in 0..3 {
                let at = |x, y| value(&tile, x, y, i);
                let middle = mean(at);
                assert!(middle.abs() < 0.003, "{pixels}: the mean is {middle}");
                let spread = mean(|x, y| at(x, y).powi(2)).sqrt();
                assert!((spread - 1.0).abs() < 0.01, "{pixels}: spread {spread}");
                // Over the edge, a step is as large as elsewhere.
                let step = |x| step_after(&at, x);
                let inside = (0..SIDE - 1).map(step).sum::<f32>() / (SIDE - 1) as f32;
                let edge = step(SIDE - 1);
                assert!(edge < inside * 1.6, "{pixels}: {edge} beside {inside}");
            }
            // The colours have most in common, so the grain is nearly grey.
            let alike = mean(|x, y| value(&tile, x, y, 0) * value(&tile, x, y, 2));
            assert!((alike - 0.88).abs() < 0.02, "{pixels}: {alike}");
        }
    }

    // REQ-RND-101, criterion 3
    #[test]
    fn req_rnd_101_grains_grow_with_their_size() {
        // How alike two values are whose distance is the size of a grain.
        let alike = |pixels: usize| {
            let tile = texels(pixels as f32);
            mean(|x, y| value(&tile, x, y, 1) * value(&tile, x + pixels, y, 1))
        };
        let [small, large] = [alike(1), alike(4)];
        assert!((0.2..0.45).contains(&small), "{small}");
        assert!((0.2..0.45).contains(&large), "{large}");
        let tile = texels(4.0);
        let near = mean(|x, y| value(&tile, x, y, 1) * value(&tile, x + 1, y, 1));
        assert!(near > 0.85, "{near}");
    }

    /// Makes a tile, and adds the time of each step.
    fn time_a_tile(pixels: f32, times: &mut [Vec<std::time::Duration>]) {
        let mut making = Making::new(pixels);
        for times in times {
            let start = std::time::Instant::now();
            std::hint::black_box(making.step());
            times.push(start.elapsed());
        }
    }

    #[test]
    #[ignore = "measures the time, in a release build"]
    fn time_of_the_steps() {
        for pixels in [0.5_f32, 1.0, 4.0 / 3.0, 8.0 / 3.0, 4.0, 8.0] {
            let mut times = vec![Vec::new(); 4];
            for _ in 0..200 {
                time_a_tile(pixels, &mut times);
            }
            let median = |mut times: Vec<_>| *times.select_nth_unstable(100).1;
            let medians: Vec<std::time::Duration> = times.into_iter().map(median).collect();
            println!("{pixels:.2} pixels: {medians:?}");
        }
    }
}
