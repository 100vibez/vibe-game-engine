//! Bake the soft aperture, rim and tapered edge contact into a single opacity sheet.
use std::{env, fs, path::PathBuf};
const SIZE: usize = 160;
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn opacity(tile: usize, x: usize, y: usize) -> f32 {
    let axis = |p: usize| (2.0 * p as f32 + 1.0) / SIZE as f32 - 1.0;
    let (u, v) = (axis(x), axis(y));
    if tile == 0 {
        return (1.0 - smooth((u.hypot(v) - 0.18) / 0.82)).powi(2);
    }
    let rim = 1.0 - smooth((u.abs() - 0.26) / 0.74);
    if tile == 1 {
        rim
    } else {
        rim * (1.0 - smooth(v.abs()))
    }
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let (w, h) = (3 * SIZE, SIZE);
    let mut image =
        format!("P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n")
            .into_bytes();
    for y in 0..h {
        for x in 0..w {
            let tile = x / SIZE;
            let alpha = (255.0 * opacity(tile, x % SIZE, y % SIZE).clamp(0.0, 1.0)).round() as u8;
            image.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output"));
    fs::write(dir.join("footlight.pam"), image).expect("write light pattern");
}
