//! Statistics of rendered pictures.

pub type Pic = Vec<[f32; 4]>;

/// Mean absolute RGB difference between pixels `shift` apart along x (axis 0) or y (axis 1).
pub fn repeat_diff(p: &Pic, w: usize, h: usize, shift: usize, axis: usize) -> f64 {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for y in 0..h {
        for x in 0..w {
            let (x2, y2) = if axis == 0 { (x + shift, y) } else { (x, y + shift) };
            if x2 >= w || y2 >= h {
                continue;
            }
            let a = p[y * w + x];
            let b = p[y2 * w + x2];
            for c in 0..3 {
                sum += (a[c] - b[c]).abs() as f64;
                n += 1;
            }
        }
    }
    sum / n as f64
}

pub fn mean_sd(p: &Pic, c: usize) -> (f64, f64) {
    let n = p.len() as f64;
    let m = p.iter().map(|v| v[c] as f64).sum::<f64>() / n;
    let v = p.iter().map(|v| (v[c] as f64 - m).powi(2)).sum::<f64>() / n;
    (m, v.sqrt())
}

/// First Wasserstein distance between the value distributions of one channel.
pub fn w1(a: &Pic, b: &Pic, c: usize) -> f64 {
    let mut x: Vec<f32> = a.iter().map(|v| v[c]).collect();
    let mut y: Vec<f32> = b.iter().map(|v| v[c]).collect();
    x.sort_by(f32::total_cmp);
    y.sort_by(f32::total_cmp);
    x.iter().zip(&y).map(|(p, q)| (p - q).abs() as f64).sum::<f64>() / x.len() as f64
}

/// Largest per-channel difference, and the count of pixels above `tol` in any channel.
pub fn max_diff(a: &Pic, b: &Pic, tol: f32) -> (f32, usize) {
    let mut worst = 0.0f32;
    let mut count = 0;
    for (p, q) in a.iter().zip(b) {
        let d = (0..3).map(|c| (p[c] - q[c]).abs()).fold(0.0, f32::max);
        worst = worst.max(d);
        if d > tol {
            count += 1;
        }
    }
    (worst, count)
}

pub fn min_max(p: &Pic) -> (f32, f32) {
    p.iter().flat_map(|v| v[..3].to_vec()).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// Saves a picture as sRGB PNG after v / (1 + v) when `tonemap`.
pub fn save_png(path: &std::path::Path, pics: &[&Pic], w: usize, h: usize, tonemap: bool) {
    let mut out = image::RgbImage::new((w * pics.len()) as u32, h as u32);
    for (i, p) in pics.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let v = p[y * w + x];
                let px = std::array::from_fn(|c| {
                    let l = if tonemap { v[c] / (1.0 + v[c]) } else { v[c] };
                    (crate::prep::linear_to_srgb(l) * 255.0).round() as u8
                });
                out.put_pixel((i * w + x) as u32, y as u32, image::Rgb(px));
            }
        }
    }
    out.save(path).expect("png saves");
}
