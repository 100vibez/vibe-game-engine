use super::settings::{border, level_weights};
use super::*;

fn sum(weights: &[f32]) -> f32 {
    weights.iter().sum()
}

#[test]
fn the_default_is_the_five_equal_levels_of_1080_lines() {
    let weights = level_weights(1080, BloomSettings::default().width);
    assert_eq!(weights.len(), 5);
    assert!(
        weights.iter().all(|w| (w - 0.2).abs() < 1e-6),
        "{weights:?}"
    );
}

// REQ-RND-097, criterion 1
#[test]
fn req_rnd_097_twice_the_height_or_the_width_moves_the_levels_by_one() {
    let moved = [level_weights(2160, 4.5), level_weights(1080, 9.0)];
    for weights in moved {
        assert_eq!(weights.len(), 6);
        assert!(weights[0].abs() < 1e-6, "{weights:?}");
        assert!((weights[5] - 0.2).abs() < 1e-6, "{weights:?}");
    }
}

// REQ-RND-097, criterion 2
#[test]
fn req_rnd_097_the_levels_add_no_light_at_any_height_and_width() {
    for height in [1, 2, 90, 270, 720, 1080, 1440, 2160, 4320] {
        for width in [-1.0, 0.0, 0.1, 1.0, 4.5, 7.3, 20.0, 100.0, 1e9] {
            let weights = level_weights(height, width);
            assert!(!weights.is_empty(), "{height} {width}");
            assert!(
                (sum(&weights) - 1.0).abs() < 1e-5,
                "{height} {width}: {weights:?}"
            );
            assert!(
                weights.iter().all(|w| *w >= 0.0),
                "{height} {width}: {weights:?}"
            );
            assert!(
                1u32 << (weights.len() - 1) <= height.max(2),
                "{height} {width}"
            );
        }
    }
}

// REQ-RND-097, criterion 1
#[test]
fn req_rnd_097_a_little_more_width_changes_the_weights_a_little() {
    let mut before = level_weights(1080, 1.0);
    let mut width = 1.0;
    while width < 30.0 {
        width *= 1.01;
        let now = level_weights(1080, width);
        for level in 0..now.len().max(before.len()) {
            let of = |weights: &[f32]| weights.get(level).copied().unwrap_or(0.0);
            assert!((of(&now) - of(&before)).abs() < 0.01, "{width}: {now:?}");
        }
        before = now;
    }
}

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_the_border_is_a_part_of_the_height_and_none_at_an_edge_of_0() {
    let edge = BloomSettings::default().edge;
    let borders = [540, 720, 1080, 1440, 2160].map(|height| border(height, edge));
    assert_eq!(borders, [32, 32, 64, 96, 128]);
    for height in [0, 1, 20, 90, 1080, 4320] {
        for none in [0.0, -3.0, f32::NAN] {
            assert_eq!(border(height, none), 0, "{height} lines at {none}");
        }
        assert!(border(height, f32::INFINITY) <= height, "{height} lines");
    }
}

// The levels lie on the same pixels as without the border, so the glow in the middle is the same.
#[test]
fn req_rnd_106_the_border_is_a_whole_number_of_pixels_of_every_level() {
    for height in [135, 270, 540, 1080] {
        let (border, levels) = (border(height, 6.0), level_weights(height, 4.5).len());
        assert!(border > 0, "{height} lines");
        assert!(border.is_multiple_of(1 << levels), "{height}: {border}");
    }
}

#[test]
fn a_scene_sets_the_strength_the_width_and_the_edge_and_leaves_the_threshold() {
    let game = BloomSettings {
        threshold: 0.5,
        ..BloomSettings::default()
    };
    let scene = SceneBloom {
        strength: 5.0,
        width: 9.0,
        edge: 3.0,
    };
    let both = game.in_scene(Some(scene));
    assert_eq!((both.strength, both.width, both.edge), (5.0, 9.0, 3.0));
    assert_eq!(both.threshold, 0.5);
    assert_eq!(game.in_scene(None), game);
    assert_eq!(
        BloomSettings::default().in_scene(Some(SceneBloom::default())),
        BloomSettings::default()
    );
}

#[test]
fn the_part_of_the_light_is_between_none_and_all() {
    let part = |strength| {
        BloomSettings {
            strength,
            ..BloomSettings::default()
        }
        .part()
    };
    assert_eq!(
        [part(-5.0), part(0.0), part(100.0), part(400.0)],
        [0.0, 0.0, 1.0, 1.0]
    );
}
