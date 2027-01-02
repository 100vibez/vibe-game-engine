//! The sky of the morning after the shower, as a picture that the engine shows and takes its
//! fill and its reflections from: pale blue overhead, a warm glow where the sun stands, and
//! bands of cloud that the low sun lights from the side.
//!
//! The picture is made here, by a rule and not by hand, and written once at the start. It
//! shows every direction, by longitude and latitude, with its middle towards -Z.

use std::f32::consts::PI;
use std::io::Write;
use std::path::PathBuf;

use vibe_engine::prelude::*;

/// The size of the picture: a little under six pixels a degree.
const WIDTH: usize = 2048;
const HEIGHT: usize = 1024;
/// The sky overhead and near the horizon away from the sun, with 1 for the brightness of
/// the first: the horizon of a damp morning is pale and brighter.
const OVERHEAD: Vec3 = Vec3::new(0.20, 0.33, 0.60);
const HORIZON: Vec3 = Vec3::new(0.95, 1.02, 1.12);
/// The glow around the sun, which falls off with the angle, and the land below the horizon
/// as the fill sees it.
const GLOW: Vec3 = Vec3::new(4.2, 2.5, 1.15);
/// The band of peach and pale gold that lies low over the horizon on the side of the sun.
const BAND: Vec3 = Vec3::new(2.9, 1.85, 1.0);
const LAND: Vec3 = Vec3::new(0.10, 0.11, 0.09);
/// A cloud in its own shade, and where the sun reaches it.
const CLOUD_SHADE: Vec3 = Vec3::new(0.46, 0.47, 0.56);
const CLOUD_LIT: Vec3 = Vec3::new(2.6, 1.7, 0.95);

/// Writes the picture of the sky for a sun in the direction `towards_sun` and gives its
/// path, or nothing where the folder for temporary files cannot be written.
pub fn picture(towards_sun: Vec3) -> Option<PathBuf> {
    write("copper-cut-sky", |direction| {
        light_from(direction, towards_sun)
    })
}

/// Writes a picture of the light that comes from each direction to the folder for temporary
/// files and gives its path, or nothing where that folder cannot be written.
pub fn write(name: &str, light: impl Fn(Vec3) -> Vec3) -> Option<PathBuf> {
    let path = std::env::temp_dir().join(format!("{name}.hdr"));
    let mut bytes =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {HEIGHT} +X {WIDTH}\n").into_bytes();
    bytes.reserve(4 * WIDTH * HEIGHT);
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            bytes.extend_from_slice(&shared_exponent(light(direction_of(column, row))));
        }
    }
    // Written beside and moved, so that a second start never reads half a picture.
    let beside = path.with_extension(format!("{}.part", std::process::id()));
    let written = std::fs::File::create(&beside)
        .and_then(|mut file| file.write_all(&bytes))
        .and_then(|()| std::fs::rename(&beside, &path));
    match written {
        Ok(()) => Some(path),
        Err(error) => {
            log::warn!("the picture of a sky was not written: {error}");
            None
        }
    }
}

/// The direction that a pixel of the picture shows.
fn direction_of(column: usize, row: usize) -> Vec3 {
    let turn = ((column as f32 + 0.5) / WIDTH as f32 - 0.5) * 2.0 * PI;
    let down = (row as f32 + 0.5) / HEIGHT as f32 * PI;
    Vec3::new(
        turn.sin() * down.sin(),
        down.cos(),
        -turn.cos() * down.sin(),
    )
}

/// The light that comes from a direction.
fn light_from(direction: Vec3, sun: Vec3) -> Vec3 {
    let high = direction.y;
    let from_sun = direction.dot(sun).clamp(-1.0, 1.0).acos();
    let low = (1.0 - high.max(0.0)).powi(4);
    let glow = (-from_sun / 0.32).exp() * (1.0 - high.max(0.0)).powi(2);
    let core = (-(from_sun / 0.05).powi(2)).exp();
    let band = (-from_sun / 0.85).exp() * (1.0 - high.max(0.0)).powi(7);
    let clear = OVERHEAD.lerp(HORIZON, low) + BAND * band + GLOW * glow + GLOW * 5.0 * core;
    if high < 0.0 {
        let under = smooth(0.0, -0.12, high);
        return clear.lerp(LAND, under);
    }
    let (cover, lit) = cloud(direction, sun);
    // The sun stands in a gap of the clouds.
    let cover = cover * (1.0 - 0.9 * (-(from_sun / 0.2).powi(2)).exp());
    let warm = 1.0 + 3.0 * (-from_sun / 0.5).exp();
    let colour = CLOUD_SHADE.lerp(CLOUD_LIT * warm, lit);
    clear.lerp(colour, cover)
}

/// How much of a direction a cloud covers, and how much of that cloud the sun lights. The
/// clouds lie in one level layer, so that they draw together into bands towards the horizon.
fn cloud(direction: Vec3, sun: Vec3) -> (f32, f32) {
    let reach = 1.0 / (direction.y + 0.16);
    let place = Vec2::new(direction.x, direction.z) * reach;
    let across = Vec2::new(sun.x, sun.z).normalize_or_zero();
    let along = Vec2::new(-across.y, across.x);
    // Longer across the light than along it: bands, not heaps.
    let stretched = Vec2::new(place.dot(along) * 0.7, place.dot(across) * 1.15);
    let thick = layers(stretched + Vec2::new(11.3, 4.7));
    let nearer_sun = layers(stretched + Vec2::new(11.3, 4.7 + 0.22));
    let cover = smooth(0.43, 0.63, thick) * smooth(0.015, 0.10, direction.y) * 0.9;
    // The side of a cloud that thins out towards the sun is its bright rim.
    let lit = (0.35 + 3.5 * (thick - nearer_sun)).clamp(0.0, 1.0) * (1.0 - 0.5 * cover);
    (cover, lit)
}

/// Five layers of noise, each of half the size and half the weight of the one before.
fn layers(place: Vec2) -> f32 {
    let (mut sum, mut weight, mut at) = (0.0, 0.5, place);
    for _ in 0..5 {
        sum += weight * noise(at);
        weight *= 0.5;
        at = at * 2.03 + Vec2::new(17.1, 9.4);
    }
    sum / 0.96875
}

/// Noise from 0 to 1 that is smooth between the corners of a grid of 1.
fn noise(place: Vec2) -> f32 {
    let corner = place.floor();
    let within = place - corner;
    let ease = within * within * (Vec2::splat(3.0) - 2.0 * within);
    let (x, y) = (corner.x as i32, corner.y as i32);
    let below = lerp(chance(x, y), chance(x + 1, y), ease.x);
    let above = lerp(chance(x, y + 1), chance(x + 1, y + 1), ease.x);
    lerp(below, above, ease.y)
}

/// A number from 0 to 1 for a corner of the grid, the same at every start.
fn chance(x: i32, y: i32) -> f32 {
    let mut bits = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    bits ^= bits >> 15;
    bits = bits.wrapping_mul(0x2C1B_3C6D);
    bits ^= bits >> 12;
    bits = bits.wrapping_mul(0x297A_2D39);
    bits ^= bits >> 15;
    (bits >> 8) as f32 / 16_777_216.0
}

fn lerp(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

/// 0 at `from`, 1 at `to`, smooth between; `from` may be the larger.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// A colour as three bytes with one exponent for all, as the picture format keeps it.
fn shared_exponent(light: Vec3) -> [u8; 4] {
    let most = light.max_element();
    if most < 1e-30 {
        return [0; 4];
    }
    let exponent = most.log2().floor() as i32 + 1;
    let scale = 256.0 / 2f32.powi(exponent);
    let byte = |value: f32| (value.max(0.0) * scale).min(255.0) as u8;
    [
        byte(light.x),
        byte(light.y),
        byte(light.z),
        (exponent + 128) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_the_picture_looks_along_minus_z() {
        let middle = direction_of(WIDTH / 2, HEIGHT / 2);
        assert!(middle.z < -0.99, "{middle}");
        assert!(direction_of(WIDTH / 2, 0).y > 0.99);
    }

    #[test]
    fn the_sky_is_brightest_where_the_sun_stands_and_has_clouds() {
        let sun = Vec3::new(0.45, 0.28, 0.85).normalize();
        let at_sun = light_from(sun, sun).max_element();
        let overhead = light_from(Vec3::Y, sun).max_element();
        assert!(at_sun > 8.0 * overhead, "{at_sun} against {overhead}");
        let covered = (0..400)
            .filter(|step| {
                let turn = *step as f32 * 0.0157;
                cloud(Vec3::new(turn.sin(), 0.5, turn.cos()).normalize(), sun).0 > 0.3
            })
            .count();
        assert!(
            (40..320).contains(&covered),
            "{covered} of 400 directions are cloud"
        );
    }

    #[test]
    fn a_colour_keeps_its_value_in_four_bytes() {
        let [red, green, blue, exponent] = shared_exponent(Vec3::new(3.0, 1.5, 0.75));
        let scale = 2f32.powi(i32::from(exponent) - 128) / 256.0;
        assert!((f32::from(red) * scale - 3.0).abs() < 0.02);
        assert!((f32::from(green) * scale - 1.5).abs() < 0.02);
        assert!((f32::from(blue) * scale - 0.75).abs() < 0.02);
    }
}
