//! What glows beside the picture, and how much, while nothing moves.

use super::*;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{AutoExposure, Exposure};

/// The glow in the picture when the lamp of `scene` is `outside` pixels past the edge.
fn glow_of(scene: &TestScene, outside: f32) -> Option<f32> {
    let mut renderer = WAY.renderer_of(scene, only_glow())?;
    Some(glow(WAY, &mut renderer, &[outside])[0])
}

impl Way {
    /// A lamp just outside the picture, as a part of the glow of a plain one there.
    pub(super) fn just_outside(
        self,
        change: impl FnOnce(&mut TestScene),
        lamp: Material,
    ) -> Option<f32> {
        let glow = |scene: &TestScene| {
            let mut renderer = self.renderer_of(scene, only_glow())?;
            Some(glow(self, &mut renderer, &[WAY.size])[0])
        };
        let plain = glow(&self.scene(glowing(Vec3::ONE, LIGHT)))?;
        assert!(plain > 10.0, "a plain lamp glows into the picture: {plain}");
        let mut scene = self.scene(lamp);
        change(&mut scene);
        Some(glow(&scene)? / plain)
    }
}

/// Puts a wall between the camera and the lamp.
fn wall(scene: &mut TestScene, material: Material) {
    let size = 6.0 * WAY.size / WAY.focal() * DISTANCE;
    scene.cube(Vec3::NEG_Z * DISTANCE / 2.0, Vec3::splat(size), material);
}

/// A picture of one colour for a material.
fn plain_picture(name: &str, colour: [u8; 4]) -> String {
    split_texture(name, colour, colour)
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_a_lamp_behind_a_wall_does_not_glow_into_the_picture() {
    let lamp = || glowing(Vec3::ONE, LIGHT);
    let dark = matte(0.0, 0.0, 0.0);
    let hidden = require_gpu!(WAY.just_outside(|scene| wall(scene, dark), lamp()));
    assert!(hidden < 0.01, "{hidden} of the glow comes through the wall");

    // A lamp of a few pixels is drawn wider than it is, and stays behind a wall close before it.
    let small = Way { size: 3.0, ..WAY };
    let close = |scene: &mut TestScene| {
        // Its front is 0.1 m before the middle of the lamp, which is 0.13 m wide.
        let wall = Vec3::new(6.0, 6.0, 0.02);
        scene.cube(Vec3::NEG_Z * (DISTANCE - 0.09), wall, matte(0.0, 0.0, 0.0));
    };
    let hidden = small.just_outside(close, lamp()).expect("a GPU");
    assert!(hidden < 0.01, "{hidden} of a small lamp comes through");

    let holes = plain_picture("edge_holes", [0, 0, 0, 0]);
    let holes = matte(0.0, 0.0, 0.0).with_base_color_texture(holes);
    let holes = holes.with_alpha_cutoff(0.5);
    let seen = WAY
        .just_outside(|scene| wall(scene, holes), lamp())
        .expect("a GPU");
    assert!(seen > 0.99, "{seen} of the glow comes through the holes");
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_only_the_parts_of_a_body_that_glow_do_so_beside_the_picture() {
    let black = plain_picture("edge_black", [0, 0, 0, 255]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_emissive_texture(black);
    let dark = require_gpu!(WAY.just_outside(|_| {}, lamp));
    assert!(dark < 0.01, "{dark} of the glow without any light");

    let grey = plain_picture("edge_grey", [188, 188, 188, 255]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_emissive_texture(grey);
    let half = WAY.just_outside(|_| {}, lamp).expect("a GPU");
    assert!((0.45..0.55).contains(&half), "{half} of the glow for half");

    let holes = plain_picture("edge_holes", [0, 0, 0, 0]);
    let lamp = glowing(Vec3::ONE, LIGHT).with_base_color_texture(holes);
    let gone = WAY
        .just_outside(|_| {}, lamp.with_alpha_cutoff(0.5))
        .expect("a GPU");
    assert!(gone < 0.01, "{gone} of the glow of holes");
}

// REQ-RND-106, criterion 4
#[test]
fn req_rnd_106_fog_hides_a_lamp_beside_the_picture_as_it_does_inside() {
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [0.0; 3],
        density: 0.1,
        lit: false,
        ..FogSettings::default()
    };
    let clear = WAY.scene(glowing(Vec3::ONE, LIGHT));
    let mut foggy = WAY.scene(glowing(Vec3::ONE, LIGHT));
    foggy
        .doc
        .spawn("Fog")
        .component("FogSettings", &fog)
        .build();
    let past = WAY.size;
    let [inside, beside] = [-4.0 * past, past].map(|place| {
        let clear = glow_of(&clear, place)?;
        Some(glow_of(&foggy, place)? / clear)
    });
    let (inside, beside) = (require_gpu!(inside), require_gpu!(beside));
    assert!((0.05..0.3).contains(&inside), "{inside} comes through");
    // Beside the picture, only the light above white counts: 12.5 of 100, and not 13.5.
    assert!(
        (beside / inside - 1.0).abs() < 0.12,
        "{inside} comes through inside, and {beside} beside the picture"
    );
}

/// Pixels that divide evenly into those of every level of the glow.
const EVEN: Way = Way { lines: 576, ..WAY };

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_a_lamp_in_the_middle_has_the_same_glow_with_and_without_an_edge() {
    let middle = |edge| {
        let bloom = BloomSettings {
            edge,
            ..BloomSettings::default()
        };
        let mut renderer = EVEN.renderer(bloom)?.swap_remove(1);
        let picture = renderer.render(20).expect("frame should render");
        Some((picture, renderer.frame_counts().draw_calls))
    };
    let (without, draws) = require_gpu!(middle(0.0));
    let (with, same) = middle(BloomSettings::default().edge).expect("a GPU");
    let bytes = without.as_raw().iter().zip(with.as_raw());
    let most = bytes.map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most <= Some(1), "the glow differs by {most:?}");
    assert_eq!(
        same, draws,
        "nothing glows at the edge, so nothing is drawn for it"
    );
}

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_at_an_edge_of_0_nothing_is_drawn_beside_the_picture() {
    let draws = |edge| {
        let bloom = BloomSettings {
            edge,
            ..BloomSettings::default()
        };
        let mut renderer = WAY.renderer(bloom)?.swap_remove(1);
        renderer.move_camera(Vec3::ZERO, WAY.turned(WAY.size));
        renderer.run(3).expect("frames should render");
        Some(renderer.frame_counts().draw_calls)
    };
    let without = require_gpu!(draws(0.0));
    let with = draws(BloomSettings::default().edge).expect("a GPU");
    // The lamp is wide enough to hide others, so it is drawn for the depth and for its light. The
    // third smooths the small picture over time.
    assert_eq!(with, without + 3);
}

// REQ-RND-106, criterion 5: light above white that is no glowing body, as that of the sky beside the
// sun or of a sunlit wall, keeps its glow at the edge.
#[test]
fn req_rnd_106_bright_places_that_are_no_lamps_do_not_get_darker_at_the_edge() {
    let lit = |x: f32, width: f32| {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        scene.sun(DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(14.0));
        let size = Vec3::new(width, 40.0, 1.0);
        scene.cube(Vec3::new(x, 0.0, -10.0), size, matte(0.8, 0.8, 0.8));
        scene
    };
    let scenes = [("everywhere", lit(0.0, 60.0)), ("a wall", lit(9.0, 10.0))];
    for (name, scene) in scenes {
        // The light in the middle line, at some pixels from the right edge.
        let line = |edge| {
            let bloom = BloomSettings {
                edge,
                ..only_glow()
            };
            let mut views = WAY.renderer_of(&scene, bloom)?;
            let picture = views[1].render(40).expect("frame should render");
            let (width, line) = (picture.width(), picture.height() / 2);
            let at = |away: u32| linear(picture.get_pixel(width - 1 - away, line).0[1]);
            Some([0, 8, 16, 32].map(|away| at(away) / STOPS[1].exp2()))
        };
        let (before, now) = (require_gpu!(line(0.0)), line(6.0).expect("a GPU"));
        assert!(before[0] > 1.5, "{name} is above white: {before:?}");
        for (before, now) in before.iter().zip(now) {
            let part = now / before;
            assert!((part - 1.0).abs() < 0.03, "{name}: {part} of the glow");
        }
    }
}

// REQ-RND-106, criterion 5: only its own light comes back from beside the picture, so only that is
// taken out of the picture, and not the light that falls on it.
#[test]
fn req_rnd_106_a_glowing_wall_in_the_sun_keeps_the_light_of_the_sun_at_the_edge() {
    let rim = |own: f32, sun: f32, edge: f32| {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        // A sun of 14 gives a wall of this colour 3.65 times white.
        let light = DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(sun / 3.65 * 14.0);
        scene.sun(light);
        let wall = Material {
            base_color: matte(0.8, 0.8, 0.8).base_color,
            roughness: 0.9,
            ..glowing(Vec3::ONE, own)
        };
        // Half of it is past the right edge.
        scene.cube(Vec3::new(10.3, 0.0, -10.0), Vec3::new(8.0, 40.0, 1.0), wall);
        let bloom = BloomSettings {
            edge,
            ..BloomSettings::default()
        };
        let mut views = WAY.renderer_of(&scene, bloom)?;
        let picture = views[1].render(40).expect("frame should render");
        let (width, line) = (picture.width(), picture.height() / 2);
        let at = |away: u32| linear(picture.get_pixel(width - 1 - away, line).0[1]);
        Some([0, 4, 8, 16].map(|away| at(away) / STOPS[1].exp2()))
    };
    let mut lost = Vec::new();
    for (own, sun) in [(3.0, 0.0), (3.0, 2.0), (1.5, 2.0), (5.0, 1.0)] {
        let before = require_gpu!(rim(own, sun, 0.0));
        let now = rim(own, sun, 6.0).expect("a GPU");
        let parts = [0, 1, 2, 3].map(|i| now[i] / before[i]);
        println!("own light {own}, of the sun {sun}: {before:?}, {parts:?}");
        assert!(before[0] > 0.9 * (own + sun), "the wall is bright");
        if parts.iter().any(|part| (part - 1.0).abs() > 0.03) {
            lost.push((own, sun, parts));
        }
    }
    assert!(lost.is_empty(), "not the same light at the edge: {lost:?}");
}

// REQ-RND-106, criterion 4: white is what the picture shows as white, also in a dark or a bright
// place where the exposure adapts. A lamp that is shown as bright glows as much.
#[test]
fn req_rnd_106_the_exposure_decides_what_is_above_white_beside_the_picture() {
    const SHOWN: f32 = 7.2;
    let glow_at = |stops: f32, outside: f32| {
        let scene = WAY.scene(glowing(Vec3::ONE, SHOWN / stops.exp2()));
        let change = |config: &mut RenderConfig| {
            config.exposure = Exposure::Adapting(AutoExposure {
                lowest: stops,
                highest: stops,
                ..AutoExposure::default()
            });
        };
        let mut views = WAY.renderer_with(&scene, only_glow(), change)?;
        Some(glow(WAY, &mut views, &[outside])[0])
    };
    for outside in [-8.0, WAY.size] {
        let plain = require_gpu!(glow_at(0.0, outside));
        for (place, stops) in [("dark", 3.0), ("bright", -3.0)] {
            let part = glow_at(stops, outside).expect("a GPU") / plain;
            assert!((part - 1.0).abs() < 0.05, "{place}: {part} of the glow");
        }
    }
}

// REQ-RND-106, criterion 5: the glow is that of the settings from the next frame on.
#[test]
fn req_rnd_106_the_edge_can_change_while_the_scene_runs() {
    let picture = |edges: [f32; 2]| {
        let config = |edge| RenderConfig {
            bloom: Bloom::Glow(BloomSettings {
                edge,
                ..only_glow()
            }),
            smoothing: Smoothing::Temporal,
            tonemapping: Tonemapping::None,
            ..RenderConfig::default()
        };
        let scene = WAY.scene(glowing(Vec3::ONE, LIGHT));
        let mut views = WAY.renderer_with(&scene, only_glow(), |all| *all = config(edges[0]))?;
        let mut view = views.swap_remove(1);
        view.move_camera(Vec3::ZERO, WAY.turned(WAY.size));
        view.run(40).expect("frames should render");
        view.set_config(config(edges[1]));
        Some(view.render(1).expect("frame should render"))
    };
    let green = |edges| {
        let picture = picture(edges)?;
        Some(picture.pixels().map(|p| u64::from(p.0[1])).sum::<u64>())
    };
    let on = require_gpu!(green([6.0, 6.0]));
    let off = green([0.0, 0.0]).expect("a GPU");
    assert!(on > 2 * off, "the lamp glows into the picture: {on}, {off}");
    // The light over time differs a little from that of the first frame.
    let changed = green([0.0, 6.0]).expect("a GPU");
    assert!(
        changed.abs_diff(on) * 500 < on,
        "from 0 to 6: {changed}, {on}"
    );
    assert_eq!(green([6.0, 0.0]), Some(off), "from 6 to 0");
}
