//! The picture does not depend on the unit of the light: what the exposure makes white is white
//! for the mixing too (#1655).

use super::*;

/// How wide the picture is, in pixels.
const WIDTH: u32 = 32;
/// The light is so many stops brighter, and the exposure so many lower.
const STOPS: f32 = 12.0;

/// A picture of dark and bright bars of three pixels: a trunk before the morning sky.
fn bars(times: f32) -> Vec<[u16; 4]> {
    let light = |at: u32| {
        if (at % WIDTH / 3).is_multiple_of(2) {
            0.02
        } else {
            1.5
        }
    };
    let pixel = |at| [0.8, 1.0, 0.6].map(|part: f32| f32_to_f16(part * light(at) * times));
    let pixels = (0..WIDTH * WIDTH).map(pixel);
    pixels.map(|[r, g, b]| [r, g, b, f32_to_f16(1.0)]).collect()
}

/// The green light of the bars after 40 frames, divided by `2^stops`.
fn mixed(stops: f32) -> Option<Vec<f32>> {
    let times = stops.exp2();
    let mut bench = Bench::new([WIDTH, WIDTH], 0.0)?;
    bench.resources.settings.config.output.exposure = -stops;
    let pixels = bars(times);
    let mut last = Vec::new();
    for frame in 1..=40 {
        last = bench.run(frame, &pixels);
    }
    let green = last.iter().map(|pixel| from_half(pixel[1]) / times);
    Some(green.collect())
}

#[test]
fn req_rnd_021_the_picture_does_not_depend_on_the_unit_of_the_light() {
    let (Some(near_one), Some(real)) = (mixed(0.0), mixed(STOPS)) else {
        return;
    };
    // There is something to mix: pixels at the edges lie between 0.02 and 1.5.
    let between = near_one
        .iter()
        .filter(|light| (0.03..1.45).contains(*light));
    assert!(between.count() > 100, "the bars have soft edges");
    for (at, (one, other)) in near_one.iter().zip(&real).enumerate() {
        let off = (one - other).abs();
        assert!(off < 0.01 * one + 0.001, "pixel {at}: {one} and {other}");
    }
}
