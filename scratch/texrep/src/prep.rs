//! Texture preparation on the CPU: mip chains, Gaussianised copies and inverse tables.

use std::path::Path;

/// A picture in linear floats.
#[derive(Clone)]
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[f32; 4]>,
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

pub fn load(path: &Path, srgb: bool) -> Img {
    let im = image::open(path).expect("texture opens").to_rgba8();
    let (w, h) = im.dimensions();
    let px = im
        .pixels()
        .map(|p| {
            let f = |i: usize| p.0[i] as f32 / 255.0;
            let c = |i: usize| if srgb { srgb_to_linear(f(i)) } else { f(i) };
            [c(0), c(1), c(2), f(3)]
        })
        .collect();
    Img { w, h, px }
}

pub fn solid(w: u32, h: u32, c: [f32; 4]) -> Img {
    Img { w, h, px: vec![c; (w * h) as usize] }
}

/// Box-filtered mip chain down to 1 by 1.
pub fn mips(top: Img) -> Vec<Img> {
    let mut out = vec![top];
    loop {
        let last = out.last().expect("one level");
        if last.w == 1 && last.h == 1 {
            return out;
        }
        let (w, h) = ((last.w / 2).max(1), (last.h / 2).max(1));
        let mut px = vec![[0.0; 4]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (2 * x + dx).min(last.w - 1);
                    let sy = (2 * y + dy).min(last.h - 1);
                    let p = last.px[(sy * last.w + sx) as usize];
                    for c in 0..4 {
                        acc[c] += p[c] * 0.25;
                    }
                }
                px[(y * w + x) as usize] = acc;
            }
        }
        out.push(Img { w, h, px });
    }
}

/// Rounds to 8 bits as the GPU stores it; returns the linear values the GPU decodes.
pub fn quantize(img: &Img, srgb: bool) -> (Vec<u8>, Img) {
    let mut bytes = Vec::with_capacity(img.px.len() * 4);
    let mut px = Vec::with_capacity(img.px.len());
    for p in &img.px {
        let mut q = [0.0; 4];
        for c in 0..4 {
            let enc = if srgb && c < 3 { linear_to_srgb(p[c]) } else { p[c].clamp(0.0, 1.0) };
            let b = (enc * 255.0).round() as u8;
            bytes.push(b);
            let f = b as f32 / 255.0;
            q[c] = if srgb && c < 3 { srgb_to_linear(f) } else { f };
        }
        px.push(q);
    }
    (bytes, Img { w: img.w, h: img.h, px })
}

fn erf(x: f64) -> f64 {
    // Abramowitz and Stegun 7.1.26.
    let s = x.signum();
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-x * x).exp();
    s * y
}

pub fn phi(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

fn inv_phi(u: f64) -> f64 {
    let (mut lo, mut hi) = (-8.0, 8.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if phi(mid) < u { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

/// Rank transform of each of the first `channels` channels to N(0.5, 1/6), clamped to [0, 1].
pub fn gaussianize(top: &Img, channels: usize) -> Img {
    let n = top.px.len();
    let table: Vec<f32> =
        (0..n).map(|r| (0.5 + inv_phi((r as f64 + 0.5) / n as f64) / 6.0).clamp(0.0, 1.0) as f32).collect();
    let mut out = solid(top.w, top.h, [0.5, 0.5, 0.5, 1.0]);
    for c in 0..channels {
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by(|&a, &b| top.px[a][c].total_cmp(&top.px[b][c]));
        for (r, &i) in idx.iter().enumerate() {
            out.px[i][c] = table[r];
        }
    }
    out
}

/// Inverse table, one row per mip level: Gaussian value -> original value at the same quantile.
pub fn inverse_lut(orig: &[Img], gauss: &[Img], channels: usize) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; 256 * orig.len()];
    for (level, (o, g)) in orig.iter().zip(gauss).enumerate() {
        for c in 0..channels {
            let mut ov: Vec<f32> = o.px.iter().map(|p| p[c]).collect();
            ov.sort_by(f32::total_cmp);
            let n = ov.len();
            let mean = g.px.iter().map(|p| p[c] as f64).sum::<f64>() / n as f64;
            let var = g.px.iter().map(|p| (p[c] as f64 - mean).powi(2)).sum::<f64>() / n as f64;
            let sd = var.sqrt();
            for i in 0..256 {
                let x = i as f64 / 255.0;
                let v = if sd < 1e-6 {
                    ov[n / 2]
                } else {
                    let q = phi((x - mean) / sd);
                    ov[((q * n as f64) as usize).min(n - 1)]
                };
                out[level * 256 + i][c] = v;
            }
        }
    }
    out
}

pub fn f16_bits(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let man = b & 0x7f_ffff;
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (man | 0x80_0000) >> (1 - exp + 13);
        return sign | m as u16;
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    sign | ((exp as u16) << 10) | ((man >> 13) as u16)
}

