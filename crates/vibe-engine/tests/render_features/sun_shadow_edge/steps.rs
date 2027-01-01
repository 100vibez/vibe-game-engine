//! What few reads do to an edge: the light beside a straight one and under a thin thing, at every
//! pixel and not at chosen places (REQ-RND-173).

use super::*;

/// A slab so high that its edge is 0.74 m wide, which its reads miss most easily.
fn high_up(angle: f32) -> Slab {
    Slab {
        height: 79.98,
        thickness: 0.01,
        angle,
        ..Slab::at(0.0, 0.0)
    }
}

/// The largest step between two pixels and the largest error under a slab at each of the angles.
fn worst(floor: &Floor, name: &str, angles: &[f32]) -> (f32, f32) {
    angles.iter().fold((0.0, 0.0), |(step, error), &angle| {
        let slab = high_up(angle);
        let shares = floor.under(&format!("{name}_{angle}"), &[slab]);
        let (own_step, own_error) = (shares.largest_step(), shares.largest_error(&slab));
        println!("{name}, {angle} radians: step {own_step:.4}, error {own_error:.4}");
        (step.max(own_step), error.max(own_error))
    })
}

/// Of 124 directions of the edge, those with the largest step or error, and the one where half as
/// many reads have theirs.
const HIGH: [f32; 4] = [0.052_36, 2.094_4, 3.193_95, -2.656_5];
const MEDIUM: [f32; 3] = [-2.656_5, 3.665_2, 2.061_8];
const SMOOTHED: [f32; 3] = [1.780_2, 2.061_8, 4.398_2];

// REQ-RND-173: no line beside a straight edge
#[test]
fn req_rnd_173_a_straight_edge_has_no_hard_line_beside_it() {
    for (tier, angles, step, error) in [
        (QualityTier::High, &HIGH[..], 0.06, 0.08),
        (QualityTier::Medium, &MEDIUM[..], 0.14, 0.13),
    ] {
        let floor = require_gpu!(Floor::from_near(config(tier.csm_config())));
        let found = worst(&floor, &format!("sun_edge_line_{tier:?}"), angles);
        assert!(
            found.0 < step && found.1 < error,
            "{tier:?}: step and error are {found:?}"
        );
    }
}

// REQ-RND-173, criterion 6: with smoothing over time each pixel and each frame has other reads,
// so the line of one frame is in none of the others.
#[test]
fn req_rnd_173_frames_that_are_smoothed_turn_the_reads() {
    let mut config = config(QualityTier::Medium.csm_config());
    config.smoothing = Smoothing::Temporal;
    let floor = require_gpu!(Floor::from_near(config));
    let (step, error) = worst(&floor, "sun_edge_smoothed", &SMOOTHED);
    assert!(
        step < 0.09 && error < 0.12,
        "step {step}, error {error} after 16 frames"
    );
}

// REQ-RND-173: a wire (issue #1332)
#[test]
fn req_rnd_173_a_thin_wire_has_a_wide_faint_shadow() {
    let floor = require_gpu!(Floor::from_near(high()));
    for (height, least, most_off) in [(0.99, 0.95, 0.03), (4.99, 0.7, 0.07)] {
        let (mut blocked, mut right, mut off, mut count) = (0.0, 0.0, 0.0, 0.0);
        for angle in [2.156, 0.485, 1.1] {
            let wire = Slab {
                height,
                thickness: 0.01,
                angle,
                edge: 0.005,
                width: 0.01,
            };
            let shares = floor.under(&format!("sun_edge_wire_{height}_{angle}"), &[wire]);
            let near = |place: Vec3| place.dot(wire.towards()).abs() < 0.03;
            for (place, part) in shares.all().filter(|(place, _)| near(*place)) {
                let wanted = 1.0 - wire.leaves_open(place);
                blocked += 1.0 - part;
                right += wanted;
                off += (1.0 - part - wanted).abs();
                count += 1.0;
            }
        }
        let [blocked, right, off] = [blocked, right, off].map(|sum: f32| sum / count);
        println!("{height} m: {blocked:.4} of the sun, right is {right:.4}, off by {off:.4}");
        assert!(
            (least * right..1.1 * right).contains(&blocked) && off < most_off,
            "at {height} m the wire takes {blocked}, right is {right}, off by {off}"
        );
    }
}
