//! FLIP: a difference that follows what a person sees when two pictures are
//! shown in turn at the same place.
//!
//! Written after the code that NVIDIA published with the papers, and checked
//! against it:
//!
//! - Andersson et al., *FLIP: A Difference Evaluator for Alternating Images*, 2020
//! - Andersson et al., *Visualizing Errors in Rendered High Dynamic Range Images*, 2021
//! - <https://github.com/NVlabs/flip>, Copyright (c) 2020-2025, NVIDIA CORPORATION
//!   & AFFILIATES, BSD 3-Clause. The licence is in `LICENSE-FLIP` of this crate.
//!
//! HDR pictures are shown with a row of exposures. The result of a pixel is its
//! largest difference over all of them.

use std::f32::consts::{PI, SQRT_2};

/// Pixels in one degree of sight, for a 4K screen that is 0.7 m wide and 0.7 m away.
const PIXELS_PER_DEGREE: f32 = 3840.0 * PI / 180.0;

// Constants of the papers.
const COLOUR_EXPONENT: f32 = 0.7;
const FEATURE_EXPONENT: f32 = 0.5;
const COLOUR_KNEE: f32 = 0.4;
const COLOUR_KNEE_VALUE: f32 = 0.95;
const EDGE_WIDTH: f32 = 0.082;
/// Brightness on the screen that the first and the last exposure aim at.
const TONE_TARGET: f32 = 0.85;

const WHITE: [f32; 3] = [0.950_428_55, 1.0, 1.088_900_4];

type Colour = [f32; 3];

/// A picture with linear colours, row by row.
#[derive(Clone)]
pub struct Picture {
    pub width: usize,
    pub pixels: Vec<Colour>,
}

/// The exposures that a picture is judged with, in stops.
#[derive(Clone, Copy, Debug)]
pub struct Exposures {
    pub start: f32,
    pub stop: f32,
}

impl Exposures {
    /// From an exposure that shows the brightest place to one that shows a place
    /// of typical brightness.
    pub fn from_light(brightest: f32, typical: f32) -> Self {
        // The light that the tone curve turns into the target.
        let [k0, k1, k2, k3, k4, k5] = TONE_CURVE;
        let a = k0 - k3 * TONE_TARGET;
        let half = 0.5 * (k1 - k4 * TONE_TARGET) / a;
        let light = -half + (half * half - (k2 - k5 * TONE_TARGET) / a).sqrt();
        Self {
            start: (light / brightest).log2(),
            stop: (light / typical.max(f32::EPSILON)).log2(),
        }
    }

    fn all(self) -> Vec<f32> {
        let count = (self.stop - self.start).ceil().max(2.0);
        let step = (self.stop - self.start) / (count - 1.0);
        (0..count as u32)
            .map(|i| self.start + i as f32 * step)
            .collect()
    }
}

/// Brightness of a colour.
pub fn luminance(c: Colour) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// The difference of each pixel, from 0 (none) to 1.
pub fn hdr(reference: &Picture, test: &Picture, exposures: Exposures) -> Vec<f32> {
    let exposures = exposures.all();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let parts = exposures.chunks(exposures.len().div_ceil(threads));
    let results: Vec<Vec<f32>> = std::thread::scope(|scope| {
        let workers: Vec<_> = parts
            .map(|part| scope.spawn(|| largest_over(reference, test, part)))
            .collect();
        let finished = workers.into_iter().map(|worker| worker.join());
        finished
            .map(|result| result.expect("comparing pictures does not panic"))
            .collect()
    });
    largest(results.into_iter())
}

fn largest_over(reference: &Picture, test: &Picture, exposures: &[f32]) -> Vec<f32> {
    largest(exposures.iter().map(|exposure| {
        let show = |picture: &Picture| Picture {
            width: picture.width,
            pixels: picture
                .pixels
                .iter()
                .map(|c| c.map(|light| tone_map(light, *exposure)))
                .collect(),
        };
        ldr(&show(reference), &show(test))
    }))
}

fn largest(maps: impl Iterator<Item = Vec<f32>>) -> Vec<f32> {
    maps.reduce(|mut all, map| {
        for (a, b) in all.iter_mut().zip(map) {
            *a = a.max(b);
        }
        all
    })
    .unwrap_or_default()
}

/// The ACES curve as approximated by Narkowicz, with its exposure built in.
const TONE_CURVE: [f32; 6] = [
    0.6 * 0.6 * 2.51,
    0.6 * 0.03,
    0.0,
    0.6 * 0.6 * 2.43,
    0.6 * 0.59,
    0.14,
];

fn tone_map(light: f32, exposure: f32) -> f32 {
    let [k0, k1, k2, k3, k4, k5] = TONE_CURVE;
    let x = light.clamp(0.0, 65536.0) * exposure.exp2();
    ((k0 * x * x + k1 * x + k2) / (k3 * x * x + k4 * x + k5)).clamp(0.0, 1.0)
}

/// The same for pictures with linear values from 0 to 1, shown as they are.
pub fn ldr(reference: &Picture, test: &Picture) -> Vec<f32> {
    let (reference, test) = (opponent(reference), opponent(test));
    let (colours_a, colours_b) = (seen_colours(&reference), seen_colours(&test));
    let (features_a, features_b) = (features(&reference), features(&test));
    let largest = colour_distance(lab([0.0, 1.0, 0.0]), lab([0.0, 0.0, 1.0]));

    let colours = colours_a.into_iter().zip(colours_b);
    let features = features_a.into_iter().zip(features_b);
    colours
        .zip(features)
        .map(|((a, b), (feature_a, feature_b))| {
            let colour = spread(colour_distance(a, b), largest);
            let edge = (feature_a[0] - feature_b[0]).abs();
            let point = (feature_a[1] - feature_b[1]).abs();
            let feature = (edge.max(point) / SQRT_2).powf(FEATURE_EXPONENT);
            colour.powf(1.0 - feature)
        })
        .collect()
}

/// Distance of two colours. Large distances count less than in proportion.
fn colour_distance(a: Colour, b: Colour) -> f32 {
    let distance = (a[0] - b[0]).abs() + (a[1] - b[1]).hypot(a[2] - b[2]);
    distance.powf(COLOUR_EXPONENT)
}

/// Brings a distance to the range from 0 to 1, with most of it for small ones.
fn spread(distance: f32, largest: f32) -> f32 {
    let knee = COLOUR_KNEE * largest;
    if distance < knee {
        COLOUR_KNEE_VALUE / knee * distance
    } else {
        COLOUR_KNEE_VALUE + (distance - knee) / (largest - knee) * (1.0 - COLOUR_KNEE_VALUE)
    }
}

/// The colours that an eye sees from a distance, where fine detail is blurred.
/// The eye sees detail in brightness best, and in blue and yellow worst.
fn seen_colours(opponent: &Picture) -> Vec<Colour> {
    let radius = (3.0 * (0.04 / (2.0 * PI * PI)).sqrt() * PIXELS_PER_DEGREE).ceil() as i32;
    let gauss = |b: f32| {
        let kernel = kernel(radius, |x| {
            (-PI * PI * (x / PIXELS_PER_DEGREE).powi(2) / b).exp()
        });
        let sum: f32 = kernel.iter().sum();
        (kernel.iter().map(|v| v / sum).collect::<Vec<_>>(), sum)
    };
    let channel = |i: usize| -> Vec<f32> { opponent.pixels.iter().map(|p| p[i]).collect() };
    let blur = |values: &[f32], b: f32| {
        let (kernel, _) = gauss(b);
        filter(values, opponent.width, &kernel, &kernel)
    };

    let brightness = blur(&channel(0), 0.0047);
    let red_green = blur(&channel(1), 0.0053);
    // The filter of the last channel is the sum of two.
    let (near, far) = (blur(&channel(2), 0.04), blur(&channel(2), 0.025));
    let weight = |a: f32, b: f32| a * (PI / b).sqrt() * gauss(b).1.powi(2);
    let (near_weight, far_weight) = (weight(34.1, 0.04), weight(13.5, 0.025));
    let part = near_weight / (near_weight + far_weight);

    (0..brightness.len())
        .map(|i| {
            let blue_yellow = near[i] * part + far[i] * (1.0 - part);
            let colour = from_opponent([brightness[i], red_green[i], blue_yellow]);
            lab(colour.map(|v| v.clamp(0.0, 1.0)))
        })
        .collect()
}

/// How strong the edge and the point at each pixel are.
fn features(opponent: &Picture) -> Vec<[f32; 2]> {
    let deviation = 0.5 * EDGE_WIDTH * PIXELS_PER_DEGREE;
    let radius = (3.0 * deviation).ceil() as i32;
    let gauss = |x: f32| (-x * x / (2.0 * deviation * deviation)).exp();
    let across = balanced(kernel(radius, gauss));
    let edge = balanced(kernel(radius, |x| -x * gauss(x)));
    let point = balanced(kernel(radius, |x| {
        (x * x / (deviation * deviation) - 1.0) * gauss(x)
    }));

    let brightness: Vec<f32> = opponent
        .pixels
        .iter()
        .map(|p| (p[0] + 16.0) / 116.0)
        .collect();
    let strength = |along: &[f32]| -> Vec<f32> {
        let x = filter(&brightness, opponent.width, along, &across);
        let y = filter(&brightness, opponent.width, &across, along);
        x.into_iter().zip(y).map(|(x, y)| x.hypot(y)).collect()
    };
    let points = strength(&point);
    let edges = strength(&edge);
    edges.into_iter().zip(points).map(|(e, p)| [e, p]).collect()
}

fn kernel(radius: i32, weight: impl Fn(f32) -> f32) -> Vec<f32> {
    (-radius..=radius).map(|x| weight(x as f32)).collect()
}

/// Makes the positive weights add up to 1, and the negative ones to -1.
fn balanced(kernel: Vec<f32>) -> Vec<f32> {
    let positive: f32 = kernel.iter().filter(|v| **v > 0.0).sum();
    let negative: f32 = -kernel.iter().filter(|v| **v < 0.0).sum::<f32>();
    let balance = |v: f32| if v < 0.0 { v / negative } else { v / positive };
    kernel.into_iter().map(balance).collect()
}

/// Filters rows with `x` and columns with `y`. Pixels at the border are repeated.
fn filter(values: &[f32], width: usize, x: &[f32], y: &[f32]) -> Vec<f32> {
    let height = values.len() / width;
    let sum = |kernel: &[f32], centre: usize, size: usize, at: &dyn Fn(usize) -> f32| {
        let radius = kernel.len() / 2;
        let place = |i: usize| (centre + i).saturating_sub(radius).min(size - 1);
        let weighted = kernel.iter().enumerate().map(|(i, w)| w * at(place(i)));
        weighted.sum::<f32>()
    };
    let rows: Vec<f32> = (0..values.len())
        .map(|i| {
            let row = i / width * width;
            sum(x, i % width, width, &|column| values[row + column])
        })
        .collect();
    (0..values.len())
        .map(|i| sum(y, i / width, height, &|row| rows[row * width + i % width]))
        .collect()
}

/// Converts to brightness, red against green, and blue against yellow. The
/// values are linear, so that they can be blurred.
fn opponent(picture: &Picture) -> Picture {
    let convert = |c: &Colour| {
        let [x, y, z] = xyz(*c);
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    };
    Picture {
        width: picture.width,
        pixels: picture.pixels.iter().map(convert).collect(),
    }
}

fn from_opponent(c: Colour) -> Colour {
    let y = (c[0] + 16.0) / 116.0;
    let (x, z) = ((y + c[1] / 500.0) * WHITE[0], (y - c[2] / 200.0) * WHITE[2]);
    [
        3.241_003_3 * x - 1.537_398_9 * y - 0.498_615_86 * z,
        -0.969_224_33 * x + 1.875_930_1 * y + 0.041_554_224 * z,
        0.055_639_423 * x - 0.204_011_2 * y + 1.057_148_9 * z,
    ]
}

/// CIE XYZ of a linear colour, relative to white.
fn xyz([r, g, b]: Colour) -> Colour {
    let x = (10_135_552.0 * r + 8_788_810.0 * g + 4_435_075.0 * b) / 24_577_794.0;
    let y = (2_613_072.0 * r + 8_788_810.0 * g + 887_015.0 * b) / 12_288_897.0;
    let z = (1_425_312.0 * r + 8_788_810.0 * g + 70_074_185.0 * b) / 73_733_382.0;
    [x / WHITE[0], y / WHITE[1], z / WHITE[2]]
}

/// CIE L*a*b*, where equal distances look equally different. Dark colours look
/// less colourful than bright ones (Hunt effect).
fn lab(colour: Colour) -> Colour {
    const DELTA: f32 = 6.0 / 29.0;
    let [x, y, z] = xyz(colour).map(|v| {
        if v > DELTA.powi(3) {
            v.cbrt()
        } else {
            v / (3.0 * DELTA * DELTA) + 4.0 / 29.0
        }
    });
    let lightness = 116.0 * y - 16.0;
    let hunt = 0.01 * lightness;
    [lightness, hunt * 500.0 * (x - y), hunt * 200.0 * (y - z)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 48;
    const HEIGHT: usize = 32;

    /// Two pictures made by formulas. `bright` gives them a range above 1.
    fn pictures(bright: bool) -> [Picture; 2] {
        let pixel = |i: usize, changed: bool| {
            let (column, row) = (i % WIDTH, i / WIDTH);
            let (x, y) = (column as f32, row as f32);
            let mut colour = [
                0.5 + 0.5 * (0.7 * x + 0.3 * y).sin(),
                0.5 + 0.5 * (0.2 * x - 0.9 * y).sin(),
                0.5 + 0.5 * (0.4 * x + 0.5 * y).cos(),
            ];
            if changed {
                colour = colour.map(|v| v * (1.0 + 0.3 * (1.3 * x).sin()));
                if column >= WIDTH / 2 {
                    colour[1] *= 0.8;
                }
                colour = colour.map(|v| v.clamp(0.0, 1.0));
            }
            let scale = if bright { 1 + (column + row) % 7 } else { 1 };
            colour.map(|v| v * scale as f32)
        };
        [false, true].map(|changed| Picture {
            width: WIDTH,
            pixels: (0..WIDTH * HEIGHT).map(|i| pixel(i, changed)).collect(),
        })
    }

    /// Compares the mean and four pixels with the output of `flip-evaluator` 1.7,
    /// the tool of NVIDIA, for the same formulas.
    fn assert_official(map: &[f32], mean: f32, pixels: [f32; 4]) {
        let found = map.iter().sum::<f32>() / map.len() as f32;
        assert!((found - mean).abs() < 2e-4, "mean {found}, official {mean}");
        for ((x, y), expected) in [(0, 0), (7, 5), (24, 16), (47, 31)].into_iter().zip(pixels) {
            let found = map[y * WIDTH + x];
            assert!(
                (found - expected).abs() < 1e-3,
                "pixel {x}, {y}: {found}, official {expected}"
            );
        }
    }

    // REQ-RND-019, criterion 4
    #[test]
    fn flip_agrees_with_the_official_tool() {
        let [reference, test] = pictures(false);
        let map = ldr(&reference, &test);
        assert_official(&map, 0.280_308, [0.13792, 0.11658, 0.32444, 0.73780]);
    }

    // REQ-RND-019, criterion 4
    #[test]
    fn hdr_flip_agrees_with_the_official_tool() {
        let [reference, test] = pictures(true);
        let (start, stop) = (-3.0, 2.0);
        let map = hdr(&reference, &test, Exposures { start, stop });
        assert_official(&map, 0.205_129, [0.14182, 0.07912, 0.23998, 0.54097]);

        // The official tool finds these exposures from the brightest place and
        // the median.
        let mut light: Vec<f32> = reference.pixels.iter().map(|c| luminance(*c)).collect();
        light.sort_by(f32::total_cmp);
        let found = Exposures::from_light(light[light.len() - 1], light[(light.len() - 1) / 2]);
        assert!((found.start + 1.660_043).abs() < 1e-3, "{found:?}");
        assert!((found.stop - 0.449_637).abs() < 2e-2, "{found:?}");
    }

    #[test]
    fn equal_pictures_look_equal() {
        let [reference, _] = pictures(true);
        let (start, stop) = (-3.0, 2.0);
        let map = hdr(&reference, &reference, Exposures { start, stop });
        assert!(map.iter().all(|v| *v == 0.0));
    }
}
