//! The maps of the surfaces (Rock051) and the decal layers (made here), with their mip chains.

use std::path::Path;

/// Linear RGBA, row by row.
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
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

pub fn load(path: &Path, srgb: bool) -> Img {
    let im = image::open(path).expect("texture opens").to_rgba8();
    let (w, h) = im.dimensions();
    let px = im
        .pixels()
        .map(|p| {
            let f = |i: usize| p.0[i] as f32 / 255.0;
            if srgb { [srgb_to_linear(f(0)), srgb_to_linear(f(1)), srgb_to_linear(f(2)), f(3)] } else { [f(0), f(1), f(2), f(3)] }
        })
        .collect();
    Img { w, h, px }
}

pub fn mips(top: Img) -> Vec<Img> {
    let mut chain = vec![top];
    loop {
        let last = chain.last().expect("one level");
        if last.w == 1 && last.h == 1 {
            return chain;
        }
        let (w, h) = ((last.w / 2).max(1), (last.h / 2).max(1));
        let mut px = vec![[0.0; 4]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut s = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (2 * x + dx).min(last.w - 1);
                    let sy = (2 * y + dy).min(last.h - 1);
                    let p = last.px[(sy * last.w + sx) as usize];
                    for c in 0..4 {
                        s[c] += 0.25 * p[c];
                    }
                }
                px[(y * w + x) as usize] = s;
            }
        }
        chain.push(Img { w, h, px });
    }
}

pub fn bytes(img: &Img, srgb: bool) -> Vec<u8> {
    img.px
        .iter()
        .flat_map(|p| {
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            if srgb {
                [q(linear_to_srgb(p[0])), q(linear_to_srgb(p[1])), q(linear_to_srgb(p[2])), q(p[3])]
            } else {
                [q(p[0]), q(p[1]), q(p[2]), q(p[3])]
            }
        })
        .collect()
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Value noise that repeats every `period` cells.
fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let g = |a: i32, b: i32| hash(a.rem_euclid(period), b.rem_euclid(period), seed);
    let top = g(ix, iy) + (g(ix + 1, iy) - g(ix, iy)) * s(fx);
    let bot = g(ix, iy + 1) + (g(ix + 1, iy + 1) - g(ix, iy + 1)) * s(fx);
    top + (bot - top) * s(fy)
}

fn fbm(u: f32, v: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq) = (0.0, 0.5, 8);
    for o in 0..5 {
        sum += amp * noise(u * freq as f32, v * freq as f32, freq, seed + o);
        amp *= 0.5;
        freq *= 2;
    }
    sum
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub const DECAL_SIZE: u32 = 512;

/// Colour (linear, alpha = mask), normal (xy in 0..1) and roughness-metallic (g, b) of a layer:
/// 0 dirt rising from the base of a wall, 1 a round stain, 2 wear, 3 a fine checker (the fixture
/// of the steps).
pub fn decal_layer(layer: u32) -> [Img; 3] {
    let n = DECAL_SIZE;
    let mut height = vec![0.0f32; (n * n) as usize];
    let mut col = Vec::with_capacity((n * n) as usize);
    let mut mr = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let f = fbm(u, v, 17 + layer * 31);
            let (rgb, a, h, rough) = match layer {
                0 => {
                    // v = 1 is the base of the wall (box z points down).
                    let a = smooth(0.25, 0.95, v + 0.35 * (f - 0.5));
                    ([0.09, 0.07, 0.05], a, f, 0.9)
                }
                1 => {
                    let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
                    let a = 1.0 - smooth(0.55, 0.95, r + 0.4 * (f - 0.5));
                    ([0.05, 0.06, 0.07], a, f, 0.15)
                }
                2 => {
                    let a = smooth(0.45, 0.7, f);
                    ([0.35, 0.33, 0.30], a, f, 0.5)
                }
                _ => {
                    let c = ((x / 4) + (y / 4)) % 2 == 0;
                    let g = if c { 0.9 } else { 0.02 };
                    ([g, g * 0.5, 0.02], 1.0, if c { 1.0 } else { 0.0 }, if c { 0.2 } else { 0.8 })
                }
            };
            height[(y * n + x) as usize] = h;
            col.push([rgb[0], rgb[1], rgb[2], a]);
            mr.push([0.0, rough, 0.0, 1.0]);
        }
    }
    let strength = if layer == 3 { 0.0 } else { 6.0 };
    let mut nrm = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let at = |x: u32, y: u32| height[((y % n) * n + (x % n)) as usize];
            let dx = (at(x + 1, y) - at(x + n - 1, y)) * strength;
            let dy = (at(x, y + 1) - at(x, y + n - 1)) * strength;
            let l = (dx * dx + dy * dy + 1.0).sqrt();
            nrm.push([(-dx / l) * 0.5 + 0.5, (-dy / l) * 0.5 + 0.5, 0.0, 1.0]);
        }
    }
    [Img { w: n, h: n, px: col }, Img { w: n, h: n, px: nrm }, Img { w: n, h: n, px: mr }]
}
