//! The panel on the CPU, with each way to keep the width of its highlight that
//! `devlog/research/study-normal-spread.md` compares.
//!
//! It is drawn here and not in the engine, because a candidate has no place in the renderer
//! before it is chosen (ADR-0005). [`Way::Today`] has to give what the engine gives, which
//! shows that the model can be trusted.

use image::Rgba32FImage;
use vibe_engine::math::{Vec2, Vec3};

use super::bumps::SIDE;
use super::panel::{self, Panel};

/// `MIN_ROUGHNESS` and `DIELECTRIC_F0` of `surface/shared.wgsl`.
const MIN_ROUGHNESS: f32 = 0.04;
const F0: f32 = 0.04;
/// Tokuyoshi and Kaplanyan 2021, listing 5: the variance of the filter of a pixel, and the
/// most that is added to the square of alpha.
const PIXEL_VARIANCE: f32 = 0.159_154_94;
const MOST_ADDED: f32 = 0.18;

/// A way to draw the panel, with its number in the study.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// 0: the smaller sizes of the normal map, and the roughness of the material.
    Today,
    /// 1: the spread of the directions in each texel is added.
    Sizes,
    /// 2a: the change of the normal between pixels is added, with the sum of the paper.
    Sum,
    /// 2b: the same with the mean, which is half of it.
    Mean,
    /// 3a: 1 and 2a.
    SizesAndSum,
    /// 3b: 1 and 2b.
    SizesAndMean,
}

impl Way {
    pub const ALL: [Self; 6] = [
        Self::Today,
        Self::Sizes,
        Self::Sum,
        Self::Mean,
        Self::SizesAndSum,
        Self::SizesAndMean,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Today => "0",
            Self::Sizes => "1",
            Self::Sum => "2a",
            Self::Mean => "2b",
            Self::SizesAndSum => "3a",
            Self::SizesAndMean => "3b",
        }
    }

    fn has_sizes(self) -> bool {
        matches!(self, Self::Sizes | Self::SizesAndSum | Self::SizesAndMean)
    }

    /// Factor of the variance between pixels.
    fn shader(self) -> f32 {
        match self {
            Self::Today | Self::Sizes => 0.0,
            Self::Sum | Self::SizesAndSum => 2.0,
            Self::Mean | Self::SizesAndMean => 1.0,
        }
    }
}

/// A size of the normal map.
struct Level {
    side: usize,
    /// X and Y of the direction, as the engine stores them, and the spread that is added to
    /// the square of alpha.
    texels: Vec<(Vec2, f32)>,
}

/// The panel with all sizes of its normal map.
pub struct Model<'a> {
    panel: &'a Panel,
    levels: Vec<Level>,
}

impl<'a> Model<'a> {
    pub fn new(panel: &'a Panel) -> Self {
        Self {
            panel,
            levels: levels(&panel.pixels),
        }
    }

    /// The same frames as [`Panel::drawn`].
    pub fn drawn(&self, way: Way) -> Vec<Rgba32FImage> {
        let frame = |step| {
            let eye = panel::eye(panel::moved(step));
            Rgba32FImage::from_fn(panel::SIZE, panel::SIZE, |x, y| {
                let light = self.light(way, eye, [x, y]);
                image::Rgba([light, light, light, 1.0])
            })
        };
        (0..panel::STEPS).map(frame).collect()
    }

    fn light(&self, way: Way, eye: Vec3, pixel: [u32; 2]) -> f32 {
        let place = |pixel: [u32; 2]| {
            let part = pixel.map(|p| (p as f32 + 0.5) / panel::SIZE as f32 - 0.5);
            let [across, down] = part.map(|part| part * panel::VIEW);
            Vec3::new(eye.x + across, eye.y - down, 0.0)
        };
        let at = |x: u32, y: u32| self.surface(place([x, y]));
        let [x, y] = pixel;
        let (normal, spread) = at(x, y);
        let mut square = self.panel.roughness.powi(4);
        if way.has_sizes() {
            square += spread;
        }
        // A GPU takes both differences inside of a block of 2x2 pixels.
        let across = at(x | 1, y).0 - at(x & !1, y).0;
        let down = at(x, y | 1).0 - at(x, y & !1).0;
        let variance = PIXEL_VARIANCE * (across.length_squared() + down.length_squared());
        square += (way.shader() * variance).min(MOST_ADDED);
        let roughness = stored(square.min(1.0).powf(0.25));
        let square = roughness.max(MIN_ROUGHNESS).powi(4);
        reflected(normal, (eye - place(pixel)).normalize(), square)
    }

    /// The normal and the spread at a place of the panel, mixed from four texels.
    fn surface(&self, place: Vec3) -> (Vec3, f32) {
        let Level { side, texels } = &self.levels[self.panel.distance.max(0) as usize];
        let turns = Vec2::new(place.x, -place.y) * self.panel.repeats();
        let uv = turns * *side as f32 - 0.5;
        // A GPU has 8 bits for the place between two texels.
        let uv = (uv * 256.0).round() / 256.0;
        let (corner, part) = (uv.floor(), uv - uv.floor());
        let texel = |x: f32, y: f32| {
            let wrapped = |v: f32| v.rem_euclid(*side as f32) as usize % side;
            texels[wrapped(corner.y + y) * side + wrapped(corner.x + x)]
        };
        let mix =
            |a: (Vec2, f32), b: (Vec2, f32), t: f32| (a.0.lerp(b.0, t), a.1 + (b.1 - a.1) * t);
        let top = mix(texel(0.0, 0.0), texel(1.0, 0.0), part.x);
        let bottom = mix(texel(0.0, 1.0), texel(1.0, 1.0), part.x);
        let (direction, spread) = mix(top, bottom, part.y);
        (unfolded(direction).normalize(), spread)
    }
}

/// Z follows from the length, which is 1.
fn unfolded(direction: Vec2) -> Vec3 {
    direction.extend((1.0 - direction.length_squared()).max(0.0).sqrt())
}

/// All sizes of the normal map, as `gpu_texture/mipmaps.rs` makes them, with the spread of
/// the full directions in each texel.
fn levels(pixels: &[u8]) -> Vec<Level> {
    let stored = |direction: Vec2| ((direction + 1.0) * 127.5).round() / 127.5 - 1.0;
    let full = pixels.as_chunks::<4>().0.iter().map(|&[x, y, _, _]| {
        let [x, y] = [x, y].map(|value| f32::from(value) / 127.5 - 1.0);
        Vec2::new(x, y)
    });
    let mut side = SIDE as usize;
    let mut directions: Vec<Vec2> = full.collect();
    // The mean of the full directions, which gets shorter the more they differ.
    let mut means: Vec<Vec3> = directions.iter().map(|d| unfolded(*d)).collect();
    let mut levels = Vec::new();
    loop {
        let texels = directions.iter().zip(&means);
        levels.push(Level {
            side,
            texels: texels.map(|(d, mean)| (*d, spread(*mean))).collect(),
        });
        if side == 1 {
            return levels;
        }
        let half = side / 2;
        let four = |i: usize| {
            let (x, y) = (2 * (i % half), 2 * (i / half));
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, below)| (y + below) * side + x + right)
        };
        (directions, means) = (0..half * half)
            .map(|i| {
                let sum: Vec3 = four(i).iter().map(|i| unfolded(directions[*i])).sum();
                let mean = four(i).iter().map(|i| means[*i]).sum::<Vec3>() / 4.0;
                (stored(sum.normalize().truncate()), mean)
            })
            .unzip();
        side = half;
    }
}

/// What directions with this mean add to the square of alpha. `(1 - r) / r` is their variance
/// along one direction (Toksvig 2005, formula 1), and the square of alpha is that of both.
fn spread(mean: Vec3) -> f32 {
    let length = mean.length();
    // One direction has no spread, and its length is 1 but for the last bits of a float.
    if length > 1.0 - 1e-6 {
        return 0.0;
    }
    2.0 * (1.0 - length) / length
}

/// A roughness after the G-buffer, which has 8 bits for it. The RTX 2080 Super rounds a half
/// down: it draws a roughness of 0.1, which is 25.5 of 255, exactly as 25.
fn stored(roughness: f32) -> f32 {
    (roughness * 255.0 - 0.5).ceil() / 255.0
}

/// The light of the sun that a black surface reflects to the camera, as `shared.wgsl`
/// calculates it. `square` is the square of alpha.
fn reflected(normal: Vec3, viewer: Vec3, square: f32) -> f32 {
    let sun = -panel::SUN.normalize();
    let half = (viewer + sun).normalize();
    let facing = normal.dot(sun);
    if facing <= 0.0 {
        return 0.0;
    }
    let seen = normal.dot(viewer).max(1e-4);
    let middle = normal.dot(half).max(0.0);
    let denominator = middle * middle * (square - 1.0) + 1.0;
    let facets = square / (std::f32::consts::PI * denominator * denominator);
    let light = facing * (seen * seen * (1.0 - square) + square).sqrt();
    let view = seen * (facing * facing * (1.0 - square) + square).sqrt();
    let open = 0.5 / (light + view).max(1e-6);
    let fresnel = F0 + (1.0 - F0) * (1.0 - half.dot(viewer).clamp(0.0, 1.0)).powi(5);
    facets * open * fresnel * facing * panel::IRRADIANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_directions_add_nothing_and_a_spread_adds_its_mean_square() {
        assert_eq!(spread(Vec3::Z), 0.0);
        // Tilted by 0.1 to both sides along both directions: the mean square of the slope
        // over both is 0.1 * 0.1.
        let tilted = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
        let mean = tilted.map(|to| (to * 0.1).extend(1.0).normalize());
        let mean = mean.iter().sum::<Vec3>() / 4.0;
        assert!((spread(mean) - 0.01).abs() < 2e-4, "{}", spread(mean));
    }

    #[test]
    fn a_half_is_stored_as_the_lower_value() {
        let values = [0.1, 0.2, 0.3, 0.5, 1.0, 0.0].map(|r| stored(r) * 255.0);
        assert_eq!(
            values.map(f32::round),
            [25.0, 51.0, 76.0, 127.0, 255.0, 0.0]
        );
    }

    #[test]
    fn the_spread_is_carried_to_the_smallest_size() {
        let levels = levels(&super::super::bumps::normal_map(0.2));
        assert_eq!(levels.len(), 10);
        // All directions together have the slope of the surface.
        let last = levels[9].texels[0].1;
        assert!((last - 0.04).abs() < 4e-3, "{last}");
        assert!(levels[0].texels.iter().all(|texel| texel.1 == 0.0));
    }
}
