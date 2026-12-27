//! The way over the edge in pictures of other kinds: more lines, a narrow view, and no smoothing
//! over time (REQ-RND-106, criteria 1 and 2).

use super::*;

/// The most of the glow that comes or goes in a frame, and the least that is left just outside, in a
/// narrow view and at 1440 lines. Less is left there than in [`goes_evenly`], and it was so before the
/// light beside the picture was smoothed over time.
const HARDER: (f32, f32) = (0.09, 0.25);

// REQ-RND-106, criteria 1 and 2: here the border is not a whole number of pixels of the last level.
#[test]
fn req_rnd_106_the_same_at_1440_lines() {
    let way = Way {
        lines: 1440,
        size: 10.0,
        step: 2.5,
        ..WAY
    };
    views_go_evenly(way, way.renderer(only_glow()), HARDER);
}

// REQ-RND-106, criteria 1 and 2: at the side of a narrow view a ball is not seen wider than in the
// middle.
#[test]
fn req_rnd_106_the_same_in_a_narrow_view() {
    let way = Way {
        view: 15.0,
        ..SMALL
    };
    views_go_evenly(way, way.renderer(only_glow()), HARDER);
}

// REQ-RND-106, criteria 1 and 2: bloom then reads the picture of the frame itself.
#[test]
fn req_rnd_106_the_same_without_a_smoothing_over_time() {
    let scene = SMALL.scene(glowing(Vec3::ONE, LIGHT));
    let views = SMALL.renderer_with(&scene, only_glow(), |config| {
        config.smoothing = Smoothing::None;
    });
    views_go_evenly(SMALL, views, (MOST_AT_ONCE, 0.3));
}
