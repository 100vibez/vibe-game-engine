//! Bake the footfall and star opacity into one sheet; the game colours it in linear space.
use std::{env, fs, path::PathBuf};
const SIZE: usize = 160;
fn dust(x: usize, y: usize) -> f32 {
    let n = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    let mix = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
    ((mix ^ (mix >> 15)) & 65535) as f32 / 65535.0
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn opacity(tile: usize, x: usize, y: usize) -> f32 {
    let axis = |p: usize| (2.0 * p as f32 + 1.0) / SIZE as f32 - 1.0;
    let (u, v) = (axis(x), axis(y));
    let r = u.hypot(v);
    if tile >= 56 {
        let rim = 1.0 - smooth((u.abs() - 0.26) / 0.74);
        return if tile == 56 {
            rim
        } else {
            rim * (1.0 - smooth(v.abs()))
        };
    }
    if tile == 55 {
        return (1.0 - smooth((r - 0.18) / 0.82)).powi(2);
    }
    let sec = tile as f32 / 60.0;
    let contact = (1.0 - smooth(r / 0.145)) * (1.0 - smooth((sec - 0.05) / 0.09));
    let angle = v.atan2(u);
    let warp = 0.024 * (3.0 * angle + 0.4).sin()
        + 0.014 * (7.0 * angle - 0.8).cos()
        + 0.008 * (13.0 * angle).sin();
    let progress = smooth((sec - 0.075) / 0.61);
    let front = 0.082 + progress * (0.89 + warp);
    let behind = front - r;
    let band = smooth((behind + 0.027) / 0.048) * (1.0 - smooth(behind / 0.19));
    let grain = 0.40 + 0.60 * dust(x, y);
    let patch = 0.79 + 0.21 * (19.0 * u + 7.0 * (6.0 * v).sin()).cos();
    (contact * 0.85 + band * grain * patch * smooth((sec - 0.065) / 0.07))
        * (1.0 - smooth((sec - 0.50) / 0.40))
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let (w, h) = (8 * SIZE, 8 * SIZE);
    let mut image =
        format!("P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n")
            .into_bytes();
    for y in 0..h {
        for x in 0..w {
            let tile = (y / SIZE) * 8 + x / SIZE;
            let alpha = (255.0 * opacity(tile, x % SIZE, y % SIZE).clamp(0.0, 1.0)).round() as u8;
            image.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output"));
    fs::write(dir.join("footlight.pam"), image).expect("write light pattern");
}
