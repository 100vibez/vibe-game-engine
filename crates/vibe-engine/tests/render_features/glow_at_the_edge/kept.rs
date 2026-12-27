//! When the textures of the small picture are made (REQ-RND-106, criterion 8).

use super::*;

/// The light and the places of the small picture, both with their samples, its two depths, the
/// light of the last frames in two, and what bloom reads.
const OF_THE_SMALL_PICTURE: u64 = 9;

/// The textures of a material without any, each of one pixel. A new size makes all of
/// bloom again, and them too.
const OF_NO_MATERIAL: u64 = 3;

/// Far enough that the lamp gives nothing into the band.
const FAR: f32 = 1e6;

/// How many textures the next frame makes, with the lamp `outside` pixels past the edge.
fn made(renderer: &mut HeadlessRenderer, outside: f32) -> u64 {
    renderer.move_camera(Vec3::ZERO, WAY.turned(outside));
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts().textures
}

fn with_edge(edge: f32) -> Option<HeadlessRenderer> {
    let bloom = BloomSettings {
        edge,
        ..BloomSettings::default()
    };
    Some(WAY.renderer(bloom)?.swap_remove(0))
}

// REQ-RND-106, criterion 8
#[test]
fn req_rnd_106_the_small_picture_is_made_when_a_lamp_first_comes_near_the_edge() {
    let mut without = require_gpu!(with_edge(0.0));
    let mut renderer = require_gpu!(with_edge(6.0));
    assert_eq!(
        made(&mut renderer, FAR),
        made(&mut without, FAR),
        "the first frame makes textures for a border in which nothing glows"
    );
    assert_eq!(made(&mut renderer, FAR), 0);

    let first = OF_THE_SMALL_PICTURE + OF_NO_MATERIAL;
    assert_eq!(made(&mut renderer, 10.0), first);
    for outside in [11.0, FAR, 10.0] {
        assert_eq!(made(&mut renderer, outside), 0, "{outside} pixels outside");
    }

    for (lines, outside, more) in [(400, FAR, 0), (600, 10.0, first)] {
        renderer.resize(lines * 16 / 9, lines);
        without.resize(lines * 16 / 9, lines);
        let border = made(&mut renderer, outside) - made(&mut without, outside);
        assert_eq!(border, more, "a new size, {outside} pixels outside");
    }
}

/// How much longer the frame takes in which the first lamp comes near the edge than the next one,
/// in milliseconds: the whole frame, with reading the picture back.
fn more_in_the_first_frame(edge: f32) -> Option<f64> {
    let mut renderer = with_edge(edge)?;
    renderer.resize(2560, 1440);
    renderer.move_camera(Vec3::ZERO, WAY.turned(FAR));
    renderer.render(30).expect("frames should render");
    let [first, second] = [10.0, 10.0].map(|outside| {
        let start = std::time::Instant::now();
        renderer.move_camera(Vec3::ZERO, WAY.turned(outside));
        renderer.render(1).expect("a frame should render");
        start.elapsed().as_secs_f64() * 1000.0
    });
    Some(first - second)
}

// REQ-RND-106, criterion 8
#[test]
#[ignore = "a measurement on a quiet GPU at 1440p"]
fn time_of_the_frame_with_the_first_lamp() {
    let _ = require_gpu!(more_in_the_first_frame(6.0));
    for edge in [0.0, 6.0] {
        let mut times: Vec<f64> = (0..7)
            .filter_map(|_| more_in_the_first_frame(edge))
            .collect();
        times.sort_by(f64::total_cmp);
        println!("edge {edge}: {:.2} ms, all {times:.2?}", times[3]);
        assert!(times[3] <= 4.0, "a quarter of a frame at 60 in a second");
    }
}
