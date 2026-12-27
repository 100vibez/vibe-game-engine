//! Lamps that are brighter than bloom reads, or than the picture can store (REQ-RND-106).

use super::*;

/// How many times more a lamp of 3 pixels glows when it is `brighter` times as bright as one of
/// `strength` times white, at a place past the edge.
fn more(smoothing: Smoothing, outside: f32, strength: f32, brighter: f32) -> Option<f32> {
    let way = Way { size: 3.0, ..WAY };
    // So dark that the glow is not white. Bloom reads the light before this exposure.
    let stops = match smoothing {
        Smoothing::Temporal => -17.0,
        _ => -8.0,
    };
    let light = |strength: f32| {
        let mut config = RenderConfig::default();
        config.debug.uniform_sky = Some(0.0);
        config.tonemapping = Tonemapping::None;
        config.bloom = Bloom::Glow(only_glow());
        config.smoothing = smoothing;
        config.output.exposure = stops;
        let doc = way.scene(glowing(Vec3::ONE, strength)).doc;
        let mut view = gpu_driver::open(|| {
            HeadlessRenderer::new(doc.clone(), config.clone(), way.lines * 16 / 9, way.lines)
        })?;
        view.move_camera(Vec3::ZERO, way.turned(outside));
        let picture = view.render(40).expect("frames should render");
        let white = picture.pixels().filter(|pixel| pixel.0[1] > 250).count();
        assert_eq!(white, 0, "the glow is white at {strength}");
        Some(
            picture
                .pixels()
                .map(|pixel| linear(pixel.0[1]))
                .sum::<f32>(),
        )
    };
    Some(light(strength * brighter)? / light(strength)?)
}

// REQ-RND-106, criterion 11: without a smoothing over time bloom reads up to 128 times white, so
// lamps far above it glow alike, and beside the picture as in it.
#[test]
fn req_rnd_106_a_lamp_above_the_limit_of_bloom_glows_no_more_beside_the_picture() {
    let more = |outside| more(Smoothing::None, outside, 1_000.0, 10.0);
    let (inside, beside) = (require_gpu!(more(-100.0)), more(8.0).expect("a GPU"));
    println!(
        "Ten times as bright: {inside:.3} times the glow in the picture, {beside:.3} beside it"
    );
    assert!(
        beside < 1.05,
        "{beside} times the glow, {inside} in the picture"
    );
}

// REQ-RND-106, criterion 11: a lamp above the largest number of the picture has a glow with an end.
#[test]
fn req_rnd_106_a_lamp_without_a_number_glows_beside_the_picture() {
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        for outside in [-100.0, 8.0] {
            let more = require_gpu!(more(smoothing, outside, 60_000.0, 20.0));
            println!("{smoothing:?}, {outside} pixels outside: {more:.3} times the glow");
            assert!(
                (0.9..1.3).contains(&more),
                "{smoothing:?}, {outside}: {more}"
            );
        }
    }
}
