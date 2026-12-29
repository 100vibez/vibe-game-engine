//! The air that a surface stands for, more than its distance says (REQ-RND-160).
//!
//! The grey wall of the tests of the fog by a curve names a look without bands that stands
//! for more air. The fog is not lit: its colours are its light as the camera shows it.

use crate::clear_air::{largest, middle};
use crate::common::*;
use crate::fog_curve::{assert_near, fog, knots, through, two_colours, View, AWAY, TOWARDS};
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{LookAir, Surface};

/// The air that the wall stands for: towards the sun, and away from it.
const MORE: [f32; 3] = [0.3, 0.2, 0.1];
const MORE_AWAY: [f32; 3] = [0.05, 0.15, 0.25];

fn deep(distance: f32) -> View {
    View {
        air: Some(LookAir {
            depth: MORE,
            away: Some(MORE_AWAY),
        }),
        ..View::at(distance)
    }
}

/// Criterion 1: in the fog of a curve the wall is seen through the depth of its distance and
/// the air that it stands for, with the light of that fog. In both ways to light surfaces.
#[test]
fn req_rnd_160_a_surface_stands_for_more_air_than_its_distance_says() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let view = View {
            surface,
            ..deep(30.0)
        };
        let (plain, fogged) = require_gpu!(view.pair(&fog(knots(), None)));
        assert!(luma(plain) > 0.05, "the wall is lit: {plain}");
        let expected = through(plain, [0.5, 0.6, 0.9], TOWARDS);
        assert_near(fogged, expected, "its distance and its air");
        let without = View { air: None, ..view };
        let (_, only_distance) = require_gpu!(without.pair(&fog(knots(), None)));
        assert!((fogged - only_distance).abs().max_element() > 0.02);
    }
}

/// Criterion 2: the air of the wall counts also where the fog has no depth at its distance.
#[test]
fn req_rnd_160_the_air_counts_where_the_fog_of_the_distance_is_none() {
    let (plain, fogged) = require_gpu!(deep(5.0).pair(&fog(knots(), None)));
    assert_near(fogged, through(plain, MORE, TOWARDS), "the air alone");
}

/// Criterion 3: with a second colour of the fog, the wall seen away from the sun stands for
/// its second air, with the second colour.
#[test]
fn req_rnd_160_the_air_has_a_second_depth_away_from_the_sun() {
    let fog = fog(knots(), two_colours());
    let (plain, fogged) = require_gpu!(deep(30.0).with_sun(0.0).pair(&fog));
    let towards = through(plain, [0.5, 0.6, 0.9], TOWARDS);
    assert_near(fogged, towards, "towards the sun");
    let (plain, fogged) = require_gpu!(deep(30.0).with_sun(180.0).pair(&fog));
    let away = through(plain, [0.15, 0.35, 0.55], AWAY);
    assert_near(fogged, away, "away from the sun");
}

/// Criterion 4: in the other modes of the fog the air of the wall is added to the fog of its
/// distance in the same way.
#[test]
fn req_rnd_160_the_air_is_added_in_every_mode_of_the_fog() {
    let exponential = FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: TOWARDS,
        density: 0.01,
        height_falloff: 0.0,
        lit: false,
        ..FogSettings::default()
    };
    let (plain, fogged) = require_gpu!(deep(30.0).pair(&exponential));
    let expected = through(plain, MORE.map(|more| more + 0.3), TOWARDS);
    assert_near(fogged, expected, "exponential fog");
    let linear = FogSettings {
        mode: FogMode::Linear,
        start: 10.0,
        end: 50.0,
        ..exponential
    };
    let (plain, fogged) = require_gpu!(deep(30.0).pair(&linear));
    let half = -(0.5_f32.ln());
    let expected = through(plain, MORE.map(|more| more + half), TOWARDS);
    assert_near(fogged, expected, "linear fog, half way");
}

/// Criterion 5: without fog the air of a look changes no pixel, and a look without bands
/// lights a surface as no look does.
#[test]
fn req_rnd_160_without_fog_there_is_no_air_and_no_bands_is_no_look() {
    let plain = require_gpu!(View::at(30.0).picture(None));
    let deep = require_gpu!(deep(30.0).picture(None));
    assert!(luma(middle(&plain)) > 0.05, "the wall is lit");
    assert_eq!(largest(&plain, &deep), 0.0);
}
