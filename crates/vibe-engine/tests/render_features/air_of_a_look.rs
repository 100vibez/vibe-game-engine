//! The air that a surface stands for, more than its distance says (REQ-RND-160).
//!
//! The grey wall of the tests of the fog by a curve names a look without bands that stands
//! for more air. The fog is not lit: its colours are its light as the camera shows it.

use crate::clear_air::{largest, middle};
use crate::common::*;
use crate::fog_curve::{assert_near, fog, knots, through, two_colours, View, AWAY, TOWARDS};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogKnot, FogMode, FogSettings};
use vibe_engine::renderer::{LookAir, Material, Surface};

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

/// Criterion 5: without fog the air of a look changes no pixel beside the same look without
/// air, and neither does it where another look of the scene has bands.
#[test]
fn req_rnd_160_without_fog_a_look_with_air_is_the_same_look_without_it() {
    for bands in [false, true] {
        let with = View {
            bands,
            ..deep(30.0)
        };
        let without = View {
            air: Some(LookAir::default()),
            ..with
        };
        let without = require_gpu!(without.picture(None));
        let with = require_gpu!(with.picture(None));
        assert!(luma(middle(&without)) > 0.05, "the wall is lit");
        assert_eq!(largest(&without, &with), 0.0, "bands: {bands}");
    }
}

/// Criterion 5: a material can name a look that its scene does not hold, and it keeps its
/// occlusion: in a scene without looks, and in one whose looks say nothing.
#[test]
fn req_rnd_160_a_name_without_its_look_keeps_the_occlusion_of_a_material() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let wall = |air| View {
            surface,
            air,
            lamp: false,
            ..View::at(30.0)
        };
        let named = Material {
            look: Some("gone".to_owned()),
            ..occluded(128)
        };
        let plain = require_gpu!(wall(None).picture_of(occluded(128), None));
        assert!(luma(middle(&plain)) > 0.0, "some light reaches the wall");
        let gone = require_gpu!(wall(None).picture_of(named, None));
        let change = largest(&plain, &gone);
        assert!(change == 0.0, "{surface:?}: {change}");
    }
}

/// A white wall whose occlusion texture has the value `shade` everywhere, at full strength.
fn occluded(shade: u8) -> Material {
    let name = format!("air_of_a_look_occlusion_{shade}");
    let texture = split_texture(
        &name,
        [shade, shade, shade, 255],
        [shade, shade, shade, 255],
    );
    Material {
        ao_strength: 1.0,
        ..matte(1.0, 1.0, 1.0).with_ao_texture(texture)
    }
}

/// Criterion 5: a look without bands keeps the occlusion of a material as it is, also where
/// that is none of the light around it. The wall has that light alone, so where its occlusion
/// is black it is black. In both ways to light surfaces, without fog and in it.
#[test]
fn req_rnd_160_a_look_without_bands_keeps_an_occlusion_of_none() {
    let no_air = Some(LookAir::default());
    for surface in [Surface::Deferred, Surface::Forward] {
        let wall = |air| View {
            surface,
            air,
            lamp: false,
            ..View::at(30.0)
        };
        let open = require_gpu!(wall(None).picture_of(occluded(255), None));
        assert!(luma(middle(&open)) > 0.05, "light is around the wall");
        let plain = require_gpu!(wall(None).picture_of(occluded(0), None));
        assert_eq!(middle(&plain), Vec3::ZERO, "none of it reaches the wall");
        let deep = require_gpu!(wall(deep(30.0).air).picture_of(occluded(0), None));
        let change = largest(&plain, &deep);
        assert!(change == 0.0, "{surface:?}, without fog: {change}");
        let fog = fog(knots(), None);
        let plain = require_gpu!(wall(None).picture_of(occluded(0), Some(&fog)));
        let named = require_gpu!(wall(no_air).picture_of(occluded(0), Some(&fog)));
        let change = largest(&plain, &named);
        assert!(change == 0.0, "{surface:?}, in fog: {change}");
    }
}

/// Criterion 5: so it is with every occlusion between none and all, to the last bit. Where all
/// pixels are lit at once, a look that says nothing there is not written beside the occlusion
/// (ADR-0218): without fog its air does not count, and in fog this one has none.
#[test]
fn req_rnd_160_a_look_without_bands_keeps_every_occlusion_of_a_material() {
    let no_air = Some(LookAir::default());
    let fog = fog(knots(), None);
    for (surface, shade) in [Surface::Deferred, Surface::Forward]
        .into_iter()
        .flat_map(|surface| [1, 128].map(|shade| (surface, shade)))
    {
        let wall = |air| View {
            surface,
            air,
            lamp: false,
            ..View::at(30.0)
        };
        let plain = require_gpu!(wall(None).picture_of(occluded(shade), None));
        let deep = require_gpu!(wall(deep(30.0).air).picture_of(occluded(shade), None));
        let (light, named) = (middle(&plain).x, middle(&deep).x);
        println!("{surface:?}, occlusion {shade} of 255: {light}, beside the look {named}");
        assert!(light > 0.0, "some light reaches the wall: {light}");
        let change = largest(&plain, &deep);
        assert!(change == 0.0, "{surface:?}, {shade}, without fog: {change}");
        let plain = require_gpu!(wall(None).picture_of(occluded(shade), Some(&fog)));
        let named = require_gpu!(wall(no_air).picture_of(occluded(shade), Some(&fog)));
        let change = largest(&plain, &named);
        assert!(change == 0.0, "{surface:?}, {shade}, in fog: {change}");
    }
}

/// Black exponential fog that is not lit, of the depth 0.3 at the wall.
fn black() -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [0.0; 3],
        density: 0.01,
        height_falloff: 0.0,
        lit: false,
        ..FogSettings::default()
    }
}

/// Criterion 5, with criterion 3 and ADR-0218: the air of a look away from the sun counts in
/// fog that has a second colour. Other fog does not read it, so a look without bands that has
/// this air alone says nothing there: no pixel changes with it, and where all pixels are lit
/// at once its material keeps its occlusion, as where surfaces are lit as they are drawn. The
/// wall has the light around it alone, with an occlusion of 1 of 255, in black fog that is not
/// lit: of a curve of one colour without depth, and exponential.
#[test]
fn req_rnd_160_air_away_from_the_sun_that_the_fog_does_not_read_changes_no_pixel() {
    let clear = FogSettings {
        color: [0.0; 3],
        ..fog(vec![FogKnot::new(1.0, [0.0; 3])], None)
    };
    // Both fogs are measured before one of them is judged.
    let mut walls = Vec::new();
    for (name, fog) in [("a curve", clear), ("exponential fog", black())] {
        let seen = |surface, away: f32| {
            let air = LookAir {
                depth: [0.0; 3],
                away: Some([away; 3]),
            };
            let wall = View {
                surface,
                air: Some(air),
                lamp: false,
                ..View::at(30.0)
            };
            wall.picture_of(occluded(1), Some(&fog))
        };
        let pair = |surface| Some((seen(surface, 0.0)?, seen(surface, 0.3)?));
        let (without, deferred) = require_gpu!(pair(Surface::Deferred));
        let (drawn_without, drawn) = pair(Surface::Forward).expect("a GPU");
        let reds = [&without, &deferred, &drawn_without, &drawn].map(|wall| middle(wall).x);
        println!("{name}: deferred {reds:?}, without the air and with it; then forward");
        let changes = [(&without, &deferred), (&drawn_without, &drawn)].map(|(a, b)| largest(a, b));
        walls.push((name, reds[0], changes, middle(&deferred), middle(&drawn)));
    }
    for (name, light, [deferred, forward], lit_at_once, drawn) in walls {
        assert!(light > 0.0, "{name}: some light reaches the wall: {light}");
        assert!(deferred == 0.0, "{name}, deferred: {deferred}");
        assert!(forward == 0.0, "{name}, forward: {forward}");
        assert_near(lit_at_once, drawn, name);
    }
}

/// The share of the light around a wall that the pass which lights all pixels at once gives
/// it beside a look of bands, for an occlusion of `shade` of 255: not below 1/128, which is
/// the smallest step of the number that holds the row of the look above it (ADR-0218).
fn beside_bands(shade: u8) -> f32 {
    (f32::from(shade) / 255.0).max(1.0 / 128.0)
}

/// REQ-RND-159, criterion 10, and ADR-0218: a look of bands, as every look was before looks
/// had air, shows the occlusion of its material as it did. The wall has the light around it
/// alone, in black fog that is not lit; the values of the picture as it is shown are those of
/// the engine before the air of looks.
#[test]
fn req_rnd_159_a_look_of_bands_shows_the_occlusion_of_its_material_as_before() {
    let black = black();
    let wall = View {
        bands: true,
        lamp: false,
        ..View::at(30.0)
    };
    let seen = |shade: u8| {
        let mut renderer = wall.renderer_of(occluded(shade), Some(&black))?;
        let light = middle(&renderer.render_hdr(1).expect("a frame should render"));
        let shown = renderer.render(1).expect("a frame should render");
        Some((light, shown.get_pixel(WIDTH / 2, HEIGHT / 2).0[0]))
    };
    let (open, white) = require_gpu!(seen(255));
    let shades = [0, 1, 3];
    let seen = shades.map(|shade| seen(shade).expect("a GPU"));
    let shown = seen.map(|(_, grey)| grey);
    println!("occlusions of {shades:?} and 255 of 255 are shown as {shown:?} and {white}");
    for (shade, (light, _)) in shades.into_iter().zip(seen) {
        println!("occlusion {shade} of 255: {light}, open {open}");
    }
    for (shade, (light, _)) in shades.into_iter().zip(seen) {
        assert_near(light, open * beside_bands(shade), "as before");
    }
    assert_eq!((shown, white), ([1, 1, 2], 156));
}
