//! The film grain.

use super::*;
use vibe_engine::renderer::{FxaaSettings, LocalExposure, LocalExposureSettings};

/// The grain that `film` puts on the grey `value`, at a height of `height` lines.
fn grain_on(value: f32, film: SceneFilm, height: u32, config: &RenderConfig) -> Option<Difference> {
    let mut renderer = wall(value).renderer(config)?;
    renderer.resize(height * 16 / 9, height);
    renderer.run(2).expect("frame should render");
    let plain = with(&mut renderer, NOTHING);
    Some(Difference::of(&with(&mut renderer, film), &plain))
}

// REQ-RND-101, criterion 3
#[test]
fn req_rnd_101_grain_keeps_the_brightness_and_leaves_black_and_white_alone() {
    let greys = [0.0, 4.0, 20.0, 64.0, 128.0, 192.0, 240.0, 255.0];
    let mut spreads = Vec::new();
    for grey in greys {
        let grain = require_gpu!(grain_on(grey, GRAIN, 720, &plain()));
        let mean = grain.mean();
        assert!(mean.abs() < 0.25, "grey {grey} moved by {mean} of 255");
        spreads.push(grain.spread());
    }
    assert_eq!((spreads[0], spreads[7]), (0.0, 0.0), "{spreads:?}");
    assert!((14.0..17.0).contains(&spreads[4]), "{spreads:?}");
    let most = spreads.iter().copied().fold(0.0, f32::max);
    assert_eq!(most, spreads[4], "most in the middle: {spreads:?}");
    let mild = SceneFilm {
        grain: 0.25,
        ..GRAIN
    };
    let mild = grain_on(128.0, mild, 720, &plain())
        .expect("a GPU")
        .spread();
    let part = mild / spreads[4];
    assert!((part - 0.25).abs() < 0.02, "a quarter as strong: {part}");
}

/// The spread of the grain in each column and in each row, less than which all have.
fn uneven(grain: &Difference) -> [f32; 2] {
    let (width, height) = (grain.width, grain.values.len() / grain.width);
    let spreads = |lines: usize, along: usize, at: &dyn Fn(usize, usize) -> f32| {
        let spread = |line: usize| {
            let squares: f32 = (0..along).map(|i| at(line, i).powi(2)).sum();
            (squares / along as f32).sqrt()
        };
        let all: Vec<_> = (0..lines).map(spread).collect();
        let mean = all.iter().sum::<f32>() / lines as f32;
        // Neighbours together, so that chance is less and a beat is not.
        let groups = all
            .as_chunks::<8>()
            .0
            .iter()
            .map(|g| g.iter().sum::<f32>() / 8.0);
        groups.map(|g| (g / mean - 1.0).abs()).fold(0.0, f32::max)
    };
    let columns = spreads(width, height, &|x, y| grain.values[y * width + x]);
    let rows = spreads(height, width, &|y, x| grain.values[y * width + x]);
    [columns, rows]
}

/// How alike two pixels `far` from each other are when the values of a bell whose spread is
/// half of `pixels` softened random numbers.
fn alike_of_bell(pixels: f32, far: usize) -> f32 {
    let bell = |at: i32| (-(at as f32).powi(2) / (2.0 * (0.5 * pixels).powi(2))).exp();
    let both = |far: i32| (-30..=30).map(|at| bell(at) * bell(at + far)).sum::<f32>();
    both(far as i32) / both(0)
}

// REQ-RND-101, criterion 4
#[test]
fn req_rnd_101_grains_are_the_same_part_of_the_picture_at_every_height() {
    let film = |grain_size| SceneFilm {
        grain_size,
        ..GRAIN
    };
    // As wide at 540 lines as the size 1 is at 1080, and so on.
    for (height, size) in [(1080, 1.0), (1440, 1.0), (1201, 1.0), (540, 2.0)] {
        let grain = require_gpu!(grain_on(128.0, film(size), height, &plain()));
        let pixels = size * height as f32 / 1080.0;
        for (right, down) in [(1, 0), (0, 1), (2, 0)] {
            let alike = grain.alike(&grain, right, down);
            let expected = alike_of_bell(pixels, right + down);
            assert!(
                (alike - expected).abs() < 0.03,
                "{height} lines, {right} {down}: {alike} and {expected}"
            );
        }
        let uneven = uneven(&grain);
        assert!(uneven.iter().all(|v| *v < 0.09), "{height}: {uneven:?}");
    }
}

// REQ-RND-101, criterion 4
#[test]
fn req_rnd_101_no_edge_of_a_block_and_no_repeat_shows() {
    let film = SceneFilm {
        grain_size: 2.0,
        ..GRAIN
    };
    let grain = require_gpu!(grain_on(128.0, film, 1080, &plain()));
    let (width, height) = (grain.width, 1080);
    let step = |x: usize| {
        let row = |y: usize| &grain.values[y * width..][..width];
        let squares = (0..height).map(|y| (row(y)[x + 1] - row(y)[x]).powi(2));
        squares.sum::<f32>() / height as f32
    };
    let steps: Vec<_> = (0..width - 1).map(step).collect();
    let inside = steps.iter().sum::<f32>() / steps.len() as f32;
    let edges: Vec<_> = steps.iter().skip(127).step_by(128).collect();
    let edge = edges.iter().copied().sum::<f32>() / edges.len() as f32;
    let ratio = edge / inside;
    assert!((0.85..1.15).contains(&ratio), "edge of a block: {ratio}");
    // The tile is 256 pixels wide: read in one piece it would show again after each.
    for (right, down) in [(128, 0), (0, 128), (256, 0), (0, 256), (256, 256)] {
        let alike = grain.alike(&grain, right, down);
        assert!(alike.abs() < 0.08, "{right} {down}: {alike}");
    }
}

// REQ-RND-101, criterion 5
#[test]
fn req_rnd_101_the_pattern_changes_24_times_a_second_and_repeats_for_the_same_time() {
    let frames = || {
        let mut renderer = wall(128.0).renderer(&plain())?;
        renderer.run(2).expect("frame should render");
        let plain = with(&mut renderer, NOTHING);
        renderer.world_mut().insert_resource(GRAIN);
        let mut picture = || renderer.render(1).expect("frame should render");
        let pictures = (0..60).map(|_| Difference::of(&picture(), &plain));
        Some(pictures.collect::<Vec<_>>())
    };
    let one = require_gpu!(frames());
    let mut changes = 0;
    for pair in one.windows(2) {
        let alike = pair[0].alike(&pair[1], 0, 0);
        assert!(alike > 0.99 || alike.abs() < 0.05, "{alike}");
        changes += usize::from(alike < 0.5);
    }
    // 59 steps of a sixtieth of a second.
    assert!((23..=24).contains(&changes), "{changes} new patterns");
    let again = frames().expect("a GPU");
    for (one, again) in one.iter().zip(&again) {
        assert!(one.alike(again, 0, 0) > 0.99);
    }
}

// REQ-RND-101, criterion 6
#[test]
fn req_rnd_101_the_grain_is_the_same_whichever_pass_is_the_last() {
    let mut fast = plain();
    fast.smoothing = Smoothing::Fast(FxaaSettings::default());
    let mut local = plain();
    local.local_exposure = LocalExposure::BilateralGrid(LocalExposureSettings::default());
    let mut small = plain();
    small.output.scale = 0.5;
    let mut temporal = plain();
    temporal.smoothing = Smoothing::Temporal;
    let own = require_gpu!(grain_on(128.0, GRAIN, 720, &plain()));
    let cases = [("fast", fast), ("local", local), ("half size", small)];
    for (name, config) in cases.into_iter().chain([("temporal", temporal)]) {
        let grain = grain_on(128.0, GRAIN, 720, &config).expect("a GPU");
        let alike = grain.alike(&own, 0, 0);
        assert!(alike > 0.98, "{name}: {alike}");
        let part = grain.spread() / own.spread();
        assert!((part - 1.0).abs() < 0.05, "{name}: {part} as strong");
    }
}

// REQ-RND-101, criterion 10: the grain is added before the picture is rounded, whichever pass
// is the last. Fast smoothing changes nothing where there is no edge, so the picture with it
// is the picture without it.
#[test]
fn req_rnd_101_fast_smoothing_leaves_a_grained_picture_without_edges_as_it_is() {
    let mut fast = plain();
    fast.smoothing = Smoothing::Fast(FxaaSettings::default());
    for (value, grain) in [(2.3, 0.25), (20.3, 0.25), (128.0, 0.25), (128.0, 1.0)] {
        let film = SceneFilm { grain, ..NOTHING };
        let picture = |config: &RenderConfig| {
            let mut renderer = wall(value).renderer(config)?;
            renderer.run(2).expect("frame should render");
            Some(with(&mut renderer, film))
        };
        let own = require_gpu!(picture(&plain()));
        let smoothed = picture(&fast).expect("a GPU");
        let pairs = own.pixels().zip(smoothed.pixels());
        let differ = pairs.filter(|(own, smoothed)| own != smoothed).count();
        let pixels = (own.width() * own.height()) as usize;
        println!("grey {value}, grain {grain}: {differ} of {pixels} pixels differ");
        assert!(
            differ * 100 <= pixels,
            "{value} {grain}: {differ} of {pixels}"
        );
    }
}

// REQ-RND-101, criterion 9
#[test]
fn req_rnd_101_another_height_gets_its_grains_and_no_frame_is_without() {
    let mut renderer = require_gpu!(wall(128.0).renderer(&plain()));
    renderer.resize(1280, 720);
    renderer.world_mut().insert_resource(GRAIN);
    renderer.run(2).expect("frame should render");
    let expected = grain_on(128.0, GRAIN, 1440, &plain()).expect("a GPU");
    let expected = expected.alike(&expected, 1, 0);
    renderer.resize(2560, 1440);
    let mut last = 0.0;
    for frame in 0..6 {
        let picture = renderer.render(1).expect("frame should render");
        let flat = RgbaImage::from_pixel(2560, 1440, image::Rgba([128; 4]));
        let grain = Difference::of(&picture, &flat);
        let spread = grain.spread();
        assert!((14.0..17.0).contains(&spread), "frame {frame}: {spread}");
        last = grain.alike(&grain, 1, 0);
        assert!(
            frame > 0 || last < expected - 0.2,
            "the old grains at first"
        );
    }
    assert!((last - expected).abs() < 0.02, "{last} and {expected}");
}
