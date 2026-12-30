//! The fog by a curve of optical depth by distance, for each colour, with a second colour for
//! what is seen away from the sun (REQ-RND-159).
//!
//! A grey wall fills the view of a camera at the origin that looks along -Z, so the middle of
//! the picture is as far as the wall. The fog is not lit unless a test says so: its colours
//! are its light as the camera shows it.

pub(crate) use crate::clear_air::assert_near;
use crate::clear_air::{largest, middle};
use crate::common::*;
use image::Rgba32FImage;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::fog::{FogAway, FogCurve, FogKnot, FogMode, FogSettings};
use vibe_engine::renderer::{
    DirectionalLight, LookAir, Material, Mesh, PointLight, RenderConfig, Surface, SurfaceLook,
    SurfaceLooks,
};

mod sky;

/// The light of the fog towards the sun, and in every direction where it has one colour.
pub(crate) const TOWARDS: [f32; 3] = [0.9, 0.7, 0.5];
/// The light of the fog away from the sun.
pub(crate) const AWAY: [f32; 3] = [0.3, 0.5, 0.8];

/// Clear to 10 m, then a depth for each colour that rises to 30 m and less steeply to 70 m.
/// Away from the sun the fog is thinner.
pub(crate) fn knots() -> Vec<FogKnot> {
    vec![
        FogKnot::new(0.0, [0.0; 3]),
        FogKnot::new(10.0, [0.0; 3]),
        FogKnot::new(30.0, [0.2, 0.4, 0.8]).with_away([0.1, 0.2, 0.3]),
        FogKnot::new(70.0, [0.6, 0.8, 1.0]).with_away([0.2, 0.3, 0.5]),
    ]
}

pub(crate) fn fog(knots: Vec<FogKnot>, away: Option<FogAway>) -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Curve,
        color: TOWARDS,
        lit: false,
        curve: FogCurve { knots, away },
        ..FogSettings::default()
    }
}

pub(crate) fn two_colours() -> Option<FogAway> {
    Some(FogAway {
        color: AWAY,
        ..FogAway::default()
    })
}

/// What a picture is taken of: the wall at a distance, a sun at an angle from the ray of the
/// middle of the picture, the way surfaces are lit, and the air that the wall stands for.
#[derive(Clone, Copy)]
pub(crate) struct View {
    pub distance: f32,
    pub sun: Option<f32>,
    pub surface: Surface,
    /// The wall names a look without bands that stands for this air (REQ-RND-160).
    pub air: Option<LookAir>,
    /// Whether the lamp before the wall is lit. Without it the wall has the even light alone.
    pub lamp: bool,
    /// The wall names a look that lights it in bands, as every look did before looks had air.
    pub bands: bool,
}

impl View {
    pub fn at(distance: f32) -> Self {
        Self {
            distance,
            sun: None,
            surface: Surface::Deferred,
            air: None,
            lamp: true,
            bands: false,
        }
    }

    pub fn with_sun(self, degrees: f32) -> Self {
        Self {
            sun: Some(degrees),
            ..self
        }
    }

    /// The picture, in `fog` if any.
    pub fn picture(self, fog: Option<&FogSettings>) -> Option<Rgba32FImage> {
        self.picture_of(matte(0.5, 0.5, 0.5), fog)
    }

    /// The same with a wall of the material `grey`.
    pub fn picture_of(self, grey: Material, fog: Option<&FogSettings>) -> Option<Rgba32FImage> {
        let mut renderer = self.renderer_of(grey, fog)?;
        Some(renderer.render_hdr(1).expect("a frame should render"))
    }

    /// The renderer of that picture, before its first frame.
    pub fn renderer_of(
        self,
        mut grey: Material,
        fog: Option<&FogSettings>,
    ) -> Option<HeadlessRenderer> {
        let scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        let config = RenderConfig {
            surface: self.surface,
            ..RenderConfig::default()
        };
        let mut renderer = scene.renderer(&config)?;
        let world = renderer.world_mut();
        let place = Transform::from_position(Vec3::new(0.0, 0.0, -self.distance - 0.5));
        let size = Vec3::new(1200.0, 1200.0, 1.0);
        if self.air.is_some() || self.bands {
            grey = Material {
                look: Some("deep".to_owned()),
                ..grey
            };
            let look = SurfaceLook {
                bands: self.bands,
                air: self.air,
                ..SurfaceLook::named("deep")
            };
            world.spawn((SurfaceLooks {
                looks: vec![look],
                default_look: None,
            },));
        }
        world.spawn((place.with_scale(size), Mesh::cube(), grey));
        let lamp = PointLight::new(Vec3::ONE, 300.0)
            .with_intensity(if self.lamp { 20000.0 } else { 0.0 })
            .with_shadows(false);
        world.spawn((Transform::from_position(Vec3::new(3.0, 2.0, -5.0)), lamp));
        if let Some(degrees) = self.sun {
            let angle = degrees.to_radians();
            let towards = Vec3::new(angle.sin(), 0.0, -angle.cos());
            world.spawn((DirectionalLight::new(-towards, Vec3::ONE).with_intensity(2.0),));
        }
        if let Some(fog) = fog {
            world.spawn((fog.clone(),));
        }
        Some(renderer)
    }

    /// The middle of the picture without fog and in `fog`.
    pub fn pair(self, fog: &FogSettings) -> Option<(Vec3, Vec3)> {
        let plain = middle(&self.picture(None)?);
        Some((plain, middle(&self.picture(Some(fog))?)))
    }
}

/// The light of a place seen through fog of the optical `depth` and the light `colour`.
pub(crate) fn through(place: Vec3, depth: [f32; 3], colour: [f32; 3]) -> Vec3 {
    let seen = Vec3::from(depth).map(|d| (-d).exp());
    place * seen + Vec3::from(colour) * (Vec3::ONE - seen)
}

/// Criterion 1: at a knot the fog has the depth of the knot for each colour, and between two
/// knots the depth is straight between theirs. In both ways to light surfaces.
#[test]
fn req_rnd_159_the_fog_of_a_distance_is_that_of_the_curve_for_each_colour() {
    let fog = fog(knots(), None);
    for surface in [Surface::Deferred, Surface::Forward] {
        let view = |distance| View {
            surface,
            ..View::at(distance)
        };
        let (plain, fogged) = require_gpu!(view(30.0).pair(&fog));
        assert!(luma(plain) > 0.05, "the wall is lit: {plain}");
        assert_near(
            fogged,
            through(plain, [0.2, 0.4, 0.8], TOWARDS),
            "at a knot",
        );
        let (plain, fogged) = require_gpu!(view(50.0).pair(&fog));
        let between = through(plain, [0.4, 0.6, 0.9], TOWARDS);
        assert_near(fogged, between, "between two knots");
    }
}

/// Criterion 2: where the curve has no depth, every pixel keeps its light exactly.
#[test]
fn req_rnd_159_where_the_curve_has_no_depth_the_light_is_as_without_fog() {
    let view = View::at(5.0);
    let plain = require_gpu!(view.picture(None));
    let fogged = require_gpu!(view.picture(Some(&fog(knots(), None))));
    assert!(luma(middle(&plain)) > 0.05, "the wall is lit");
    assert_eq!(largest(&plain, &fogged), 0.0);
}

/// Criterion 3: the depth rises straight from none at the camera to the first knot, and beyond
/// the last the curve goes on with its last slope.
#[test]
fn req_rnd_159_the_curve_rises_from_the_camera_and_goes_on_beyond_its_last_knot() {
    let (plain, fogged) = require_gpu!(View::at(110.0).pair(&fog(knots(), None)));
    let beyond = through(plain, [1.0, 1.2, 1.2], TOWARDS);
    assert_near(fogged, beyond, "40 m beyond the last knot");
    let late = vec![
        FogKnot::new(40.0, [0.3, 0.5, 0.7]),
        FogKnot::new(80.0, [0.9, 0.9, 0.9]),
    ];
    let (plain, fogged) = require_gpu!(View::at(20.0).pair(&fog(late, None)));
    let before = through(plain, [0.15, 0.25, 0.35], TOWARDS);
    assert_near(fogged, before, "half the way to the first knot");
    let one = vec![FogKnot::new(40.0, [0.3, 0.5, 0.7])];
    let (plain, fogged) = require_gpu!(View::at(90.0).pair(&fog(one, None)));
    let straight = through(plain, [0.675, 1.125, 1.575], TOWARDS);
    assert_near(
        fogged,
        straight,
        "a curve of one knot is fog of one density",
    );
}

/// Criterion 8: of two knots at one distance the later one is read, so the curve has one depth
/// there and a slope that goes on: a wall a metre behind them is in the fog of 11 m.
#[test]
fn req_rnd_159_two_knots_at_one_distance_are_the_later_one() {
    let twice = vec![
        FogKnot::new(10.0, [0.1; 3]),
        FogKnot::new(10.0, [0.2, 0.4, 0.6]),
    ];
    let (plain, fogged) = require_gpu!(View::at(11.0).pair(&fog(twice, None)));
    let later = through(plain, [0.22, 0.44, 0.66], TOWARDS);
    assert_near(fogged, later, "a metre behind two knots at 10 m");
}

/// Criterion 4: towards the sun the fog has its first colour and depth, away from it the
/// second, and between the two angles the two results blended by the smooth step of the
/// cosine.
#[test]
fn req_rnd_159_the_fog_away_from_the_sun_has_its_own_colour_and_depth() {
    let fog = fog(knots(), two_colours());
    let towards = |plain| through(plain, [0.2, 0.4, 0.8], TOWARDS);
    let away = |plain| through(plain, [0.1, 0.2, 0.3], AWAY);
    for degrees in [0.0_f32, 30.0] {
        let (plain, fogged) = require_gpu!(View::at(30.0).with_sun(degrees).pair(&fog));
        assert_near(fogged, towards(plain), "towards the sun");
    }
    for degrees in [130.0_f32, 180.0] {
        let (plain, fogged) = require_gpu!(View::at(30.0).with_sun(degrees).pair(&fog));
        assert_near(fogged, away(plain), "away from the sun");
    }
    let (plain, fogged) = require_gpu!(View::at(30.0).with_sun(80.0).pair(&fog));
    let (from, to) = (130.0_f32.to_radians().cos(), 30.0_f32.to_radians().cos());
    let t = (80.0_f32.to_radians().cos() - from) / (to - from);
    let weight = t * t * (3.0 - 2.0 * t);
    let blended = away(plain).lerp(towards(plain), weight);
    assert_near(fogged, blended, "at 80 degrees from the sun");
    assert!((fogged - towards(plain)).abs().max_element() > 0.02);
    assert!((fogged - away(plain)).abs().max_element() > 0.02);
}

/// Criterion 5: without a second colour, and without a sun, the fog is that towards the sun
/// in every direction.
#[test]
fn req_rnd_159_one_colour_or_no_sun_is_the_fog_towards_the_sun_everywhere() {
    let towards = |plain| through(plain, [0.2, 0.4, 0.8], TOWARDS);
    let view = View::at(30.0).with_sun(180.0);
    let (plain, fogged) = require_gpu!(view.pair(&fog(knots(), None)));
    assert_near(fogged, towards(plain), "one colour, seen away from the sun");
    let (plain, fogged) = require_gpu!(View::at(30.0).pair(&fog(knots(), two_colours())));
    assert_near(fogged, towards(plain), "two colours without a sun");
}

/// Criterion 6: lit, the fog of the curve has the light of lit exponential fog of the same
/// depth.
#[test]
fn req_rnd_159_lit_fog_of_a_curve_has_the_light_of_other_lit_fog() {
    let density = 0.02;
    let exponential = FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [0.9, 0.8, 0.6],
        density,
        height_falloff: 0.0,
        lit: true,
        ..FogSettings::default()
    };
    let depth = [density * 100.0; 3];
    let curve = FogSettings {
        lit: true,
        color: exponential.color,
        ..fog(
            vec![FogKnot::new(0.0, [0.0; 3]), FogKnot::new(100.0, depth)],
            None,
        )
    };
    for degrees in [20.0_f32, 150.0] {
        let view = View::at(60.0).with_sun(degrees);
        let (plain, known) = require_gpu!(view.pair(&exponential));
        let by_curve = middle(&require_gpu!(view.picture(Some(&curve))));
        assert!(
            (known - plain).abs().max_element() > 0.02,
            "the fog is seen"
        );
        assert_near(by_curve, known, "lit by the sun and the surroundings");
    }
}

/// Criterion 3: the height falloff, the density and the clear distance play no part.
#[test]
fn req_rnd_159_the_other_numbers_of_the_fog_play_no_part_in_a_curve() {
    let view = View::at(50.0);
    let plain = require_gpu!(view.picture(None));
    let as_it_is = require_gpu!(view.picture(Some(&fog(knots(), None))));
    let changed = FogSettings {
        density: 5.0,
        height_falloff: 0.5,
        base_height: -30.0,
        clear_distance: 200.0,
        start: 1.0,
        end: 2.0,
        ..fog(knots(), None)
    };
    let other = require_gpu!(view.picture(Some(&changed)));
    assert_same_in_fog(&plain, [&as_it_is, &other]);
}

/// Two pictures in fog are the same, and the fog is seen in them: they differ from `plain`,
/// the picture without fog. Two pictures of nothing would be the same, too.
fn assert_same_in_fog(plain: &Rgba32FImage, [one, other]: [&Rgba32FImage; 2]) {
    let change = largest(plain, one);
    assert!(change > 0.02, "the fog is seen: it changes {change}");
    assert_eq!(largest(one, other), 0.0);
}

#[test]
#[should_panic(expected = "the fog is seen")]
fn two_black_pictures_are_not_the_same_fog() {
    let black = crate::clear_air::flat((2, 2), [0.0, 0.0, 0.0, 1.0]);
    assert_same_in_fog(&black, [&black, &black]);
}
