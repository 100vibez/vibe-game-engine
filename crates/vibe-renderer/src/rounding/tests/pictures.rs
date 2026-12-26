//! The pictures of REQ-RND-108, drawn by the tone mapping pass.

use super::*;

/// The most that the noise may leave of the rounding in the mean of 13 by 13 pixels, in
/// steps. Plain random numbers of the same shape leave 0.038, and no noise leaves 0.29 where
/// the bands are wider than the square.
pub(super) const LEFT_AT_MOST: f32 = 0.02;
/// How far the mean of a colour may be from the colour, in steps.
const MEAN_WITHIN: f32 = 0.02;
pub(super) const NOISES: [Dithering; 2] = [Dithering::Still, Dithering::NewEachFrame];

/// A dark wall whose colour changes slowly, for a target with `steps` steps: 3 to 5 of them
/// over 512 pixels, each colour at its own level and green also from top to bottom.
pub(super) fn dark_wall(steps: f32) -> Light {
    Light::shown_as(512, 64, |x, y| {
        let (across, down) = (x as f32 / 512.0, y as f32 / 64.0);
        let levels = [
            7.2 + 3.0 * across,
            5.0 + 4.0 * across + down,
            30.4 - 4.0 * across,
        ];
        levels.map(|level| level / steps)
    })
}

/// Stripes of 64 by 64 pixels, each of one grey from black to white, in steps of 8 bits.
const GREYS: [f32; 16] = [
    0.0, 0.1, 0.25, 0.45, 0.5, 0.55, 0.75, 1.0, 1.5, 20.3, 77.77, 127.5, 200.9, 254.45, 254.75,
    255.0,
];

pub(super) fn stripes() -> Light {
    Light::shown_as(64 * GREYS.len() as u32, 64, |x, _| {
        [GREYS[x as usize / 64] / 255.0; 3]
    })
}

/// The mean of each stripe and colour.
fn means(steps: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let width = 64 * GREYS.len();
    let mean = |stripe: usize| {
        let mut sums = [0.0; 3];
        for at in (0..64 * 64).map(|at| at / 64 * width + stripe * 64 + at % 64) {
            for colour in 0..3 {
                sums[colour] += steps[at][colour];
            }
        }
        sums.map(|sum: f32| sum / (64.0 * 64.0))
    };
    (0..GREYS.len()).map(mean).collect()
}

// REQ-RND-108, criterion 1
#[test]
fn req_rnd_108_a_slow_dark_change_has_bands_without_the_noise_and_none_with_it() {
    let wall = dark_wall(255.0);
    let Some(plain) = drawn(&wall, SRGB, Dithering::Off, 0) else {
        return;
    };
    let wanted = wall.wanted(255.0);
    let left = |bytes: &[u8]| left_of_rounding(&steps_of_bytes(bytes), &wanted, 512);
    let without = left(&plain);
    assert!(without > 0.15, "without the noise: {without}");
    for noise in NOISES {
        let with = left(&drawn(&wall, SRGB, noise, 7).expect("there is a GPU"));
        assert!(with < LEFT_AT_MOST, "{noise:?}: {with}");
    }
}

// REQ-RND-108, criterion 2
#[test]
fn req_rnd_108_the_mean_of_a_colour_is_the_colour_over_the_whole_range() {
    let stripes = stripes();
    let Some(plain) = drawn(&stripes, SRGB, Dithering::Off, 0) else {
        return;
    };
    let wanted = means(&stripes.wanted(255.0));
    // Without the noise a grey of 20.3 steps is 20 everywhere.
    let rounded = means(&steps_of_bytes(&plain))[9];
    assert_eq!(rounded, [20.0; 3]);
    for noise in NOISES {
        let bytes = drawn(&stripes, SRGB, noise, 5).expect("there is a GPU");
        let means = means(&steps_of_bytes(&bytes));
        for (stripe, (mean, wanted)) in means.iter().zip(&wanted).enumerate() {
            for colour in 0..3 {
                let off = mean[colour] - wanted[colour];
                let grey = GREYS[stripe];
                assert!(
                    off.abs() < MEAN_WITHIN,
                    "{noise:?}, grey {grey}: off by {off}"
                );
            }
        }
    }
}

// REQ-RND-108, criterion 2
#[test]
fn req_rnd_108_black_stays_black_and_white_stays_white() {
    // Black, white, and a light four times as bright as white.
    let lights = [0.0, 1.0, 4.0];
    let picture = Light::of(192, 64, |x, _| [lights[x as usize / 64]; 3]);
    for noise in [Dithering::Off, Dithering::Still, Dithering::NewEachFrame] {
        for format in [SRGB, PLAIN] {
            let Some(bytes) = drawn(&picture, format, noise, 3) else {
                return;
            };
            let wanted = |at: usize| [if at % 192 < 64 { 0.0 } else { 255.0 }; 3];
            let pixels = steps_of_bytes(&bytes);
            let other = (0..pixels.len()).find(|&at| pixels[at] != wanted(at));
            assert_eq!(other, None, "{noise:?}, {format:?}");
        }
    }
}

// REQ-RND-108, criterion 11
#[test]
fn req_rnd_108_a_grey_is_grey_in_every_pixel() {
    // Greys from 20 to 28 steps of 8 bits, most of them between two steps.
    let greys = Light::shown_as(256, 64, |x, _| [(20.0 + x as f32 / 32.0) / 255.0; 3]);
    for noise in NOISES {
        for format in [SRGB, PLAIN] {
            let Some(bytes) = drawn(&greys, format, noise, 3) else {
                return;
            };
            let pixels = steps_of_bytes(&bytes);
            let grey = |[red, green, blue]: &[f32; 3]| red == green && green == blue;
            let not_grey = pixels.iter().filter(|pixel| !grey(pixel)).count();
            assert_eq!(not_grey, 0, "{noise:?}, {format:?}");
            // The noise is there: a column of one grey has more than one step.
            let column = |x: usize| (0..64).map(move |y| y * 256 + x);
            let mixed = (0..256).filter(|&x| column(x).any(|at| pixels[at] != pixels[x]));
            assert!(mixed.count() > 200, "{noise:?}, {format:?}");
        }
    }
}

// REQ-RND-108, criterion 3
#[test]
fn req_rnd_108_a_still_pattern_is_the_same_in_every_frame_and_a_new_one_is_not() {
    let wall = dark_wall(255.0);
    let frame = |noise, frame| drawn(&wall, SRGB, noise, frame);
    let Some(still) = frame(Dithering::Still, 3) else {
        return;
    };
    assert_eq!(Some(&still), frame(Dithering::Still, 4).as_ref());
    let new = [3, 4, 5].map(|at| frame(Dithering::NewEachFrame, at).expect("there is a GPU"));
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let changed = new[a].iter().zip(&new[b]).filter(|(a, b)| a != b).count();
        // Three of four bytes are colours, and most of them change.
        assert!(
            changed > still.len() / 4,
            "frames {a} and {b}: {changed} bytes"
        );
    }
}

// REQ-RND-108, criterion 4
#[test]
fn req_rnd_108_a_target_that_encodes_on_write_and_one_that_does_not_hold_the_same() {
    for picture in [dark_wall(255.0), stripes()] {
        for (noise, frame) in [(Dithering::Still, 0), (Dithering::NewEachFrame, 9)] {
            let Some(encoding) = drawn(&picture, SRGB, noise, frame) else {
                return;
            };
            let plain = drawn(&picture, PLAIN, noise, frame).expect("there is a GPU");
            let differ = encoding.iter().zip(&plain).filter(|(a, b)| a != b).count();
            assert_eq!(differ, 0, "{noise:?}: bytes that differ");
        }
    }
}

// REQ-RND-108, criterion 5
#[test]
fn req_rnd_108_a_target_of_ten_bits_has_the_noise_of_its_own_steps() {
    let ten_bits = TextureFormat::Rgb10a2Unorm;
    let wall = dark_wall(1023.0);
    let Some(plain) = drawn(&wall, ten_bits, Dithering::Off, 0) else {
        return;
    };
    let wanted = wall.wanted(1023.0);
    let left = |bytes: &[u8]| left_of_rounding(&steps_of_ten_bits(bytes), &wanted, 512);
    let without = left(&plain);
    assert!(without > 0.15, "without the noise: {without}");
    for noise in NOISES {
        let bytes = drawn(&wall, ten_bits, noise, 7).expect("there is a GPU");
        let with = left(&bytes);
        assert!(with < LEFT_AT_MOST, "{noise:?}: {with}");
        // Noise of a step of 8 bits would be four of these steps to each side.
        let steps = steps_of_ten_bits(&bytes);
        let furthest = steps.iter().zip(&wanted).flat_map(|(drawn, wanted)| {
            [0, 1, 2].map(|colour| (drawn[colour] - wanted[colour]).abs())
        });
        let furthest = furthest.fold(0.0, f32::max);
        assert!(
            furthest < 1.5,
            "{noise:?}: {furthest} steps from the colour"
        );
    }
}

// REQ-RND-108, criterion 5
#[test]
fn req_rnd_108_a_target_of_floats_has_no_noise() {
    let wall = dark_wall(255.0);
    let Some(plain) = drawn(&wall, HDR, Dithering::Off, 0) else {
        return;
    };
    for noise in NOISES {
        assert_eq!(
            Some(&plain),
            drawn(&wall, HDR, noise, 7).as_ref(),
            "{noise:?}"
        );
    }
}
