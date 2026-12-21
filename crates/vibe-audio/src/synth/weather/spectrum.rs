//! Spectrum shared by the model checks and the offline output tests.
fn transform(data: &mut [(f64, f64)]) {
    let n = data.len();
    assert!(n.is_power_of_two());
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
        if j > i {
            data.swap(i, j);
        }
    }
    let mut width = 2;
    while width <= n {
        let (sin, cos) = (-std::f64::consts::TAU / width as f64).sin_cos();
        for block in data.chunks_exact_mut(width) {
            let (mut re, mut im) = (1., 0.);
            let (left, right) = block.split_at_mut(width / 2);
            for (a, b) in left.iter_mut().zip(right) {
                let (x, y) = (re * b.0 - im * b.1, re * b.1 + im * b.0);
                *b = (a.0 - x, a.1 - y);
                *a = (a.0 + x, a.1 + y);
                (re, im) = (re * cos - im * sin, re * sin + im * cos);
            }
        }
        width *= 2;
    }
}

/// Welch power, omitting the common scale which cancels in ratios and peaks.
pub(crate) fn welch(samples: &[f32], rate: u32, n: usize) -> Vec<(f64, f64)> {
    let window: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let mut block = vec![(0., 0.); n];
    let mut power: Vec<_> = (0..=n / 2)
        .map(|i| (i as f64 * f64::from(rate) / n as f64, 0.))
        .collect();
    for frame in samples.windows(n).step_by(n / 2) {
        for ((bin, &x), &w) in block.iter_mut().zip(frame).zip(&window) {
            *bin = (f64::from(x) * w, 0.);
        }
        transform(&mut block);
        for ((_, sum), &(re, im)) in power.iter_mut().zip(&block) {
            *sum += re * re + im * im;
        }
    }
    power
}
