//! REQ-RND-163: the bed read from the picture has its own loss for each colour, and what stands
//! in the water its own depth.
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, RenderConfig, Surface, WaterBed, WaterDepth,
    WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

const LOSS: [f32; 3] = [0.9, 0.3, 0.5];
const EYE: Vec3 = Vec3::new(0., 3., 2.);

fn config(surface: Surface, water_bed: WaterBed) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        water_bed,
        water_reflection: WaterReflection::SkyAndProbes,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    config
}

/// Water at a height of 0 over a bed at `bed_at`, seen from `eye`, both lit from above.
fn pond(eye: Vec3, bed_at: f32, bed: Material, water: Option<(Vec3, f32)>) -> TestScene {
    let mut scene = TestScene::new(eye, Vec3::ZERO);
    let ground = scene.doc.spawn_plane().scale(60., 1., 60.);
    ground.position(0., bed_at, 0.).material(bed).build();
    if let Some((colour, ripples)) = water {
        let sheet = scene.doc.spawn_plane().scale(30., 1., 30.);
        let [r, g, b] = colour.to_array();
        let sheet = sheet.material(Material {
            roughness: 0.1,
            ..matte(r, g, b)
        });
        let sheet = sheet.component("LevelWater", &LevelWater { ripples });
        let depth = WaterDepth {
            loss: LOSS,
            deepest: 4.,
            ..Default::default()
        };
        sheet.component("WaterDepth", &depth).build();
    }
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(2.));
    scene
}

fn light_at(scene: &TestScene, config: &RenderConfig, place: Vec3) -> Option<Vec3> {
    let picture = scene.renderer(config)?.render_hdr(6).expect("a picture");
    let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
    let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
    assert!(light.is_finite(), "a light of {light} at {place}");
    Some(light)
}

/// The share of the bed that is left of each colour below `depth` metres, as the requirement
/// has it.
fn left(eye: Vec3, depth: f32) -> Vec3 {
    let cosine = eye.normalize().y;
    let bent = (1. - (1. - cosine * cosine) / (1.333 * 1.333)).sqrt();
    let mirrored = 0.0204 + 0.9796 * (1. - cosine).powi(5);
    Vec3::from(LOSS.map(|loss| (-loss * depth * (1. + 1. / bent)).exp() * (1. - mirrored)))
}

// The map says 4 m everywhere. What counts is where the bed is seen.
#[test]
fn req_rnd_163_each_colour_of_the_bed_has_its_own_loss() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = config(surface, WaterBed::FromPicture);
        for depth in [0.5, 1., 2.] {
            let light = |grey: f32, is_water: bool| {
                let bed = matte(grey, grey, grey);
                let water = is_water.then_some((Vec3::ZERO, 0.));
                light_at(&pond(EYE, -depth, bed, water), &config, Vec3::ZERO)
            };
            let bare = require_gpu!(light(0.8, false)) - light(0., false).expect("same GPU");
            assert!(bare.min_element() > 0.1, "a bed without a colour");
            let seen = [0.8, 0.].map(|grey| light(grey, true).expect("same GPU"));
            let through = (seen[0] - seen[1]) / bare;
            let expected = left(EYE, depth);
            println!("{surface:?} {depth} m: {through:.4} of the bed, {expected:.4}");
            assert!(through.is_finite() && (through - expected).abs().max_element() < 0.01);
        }
    }
}

// The top of a stone 20 cm below the surface of deep water is as clear as a bed there.
#[test]
fn req_rnd_163_what_stands_in_the_water_has_its_own_depth() {
    let light = |water_bed, is_stone: bool, bed_at: f32| {
        let black = matte(0., 0., 0.);
        let bed = if is_stone {
            black
        } else {
            matte(0.8, 0.8, 0.8)
        };
        let mut scene = pond(EYE, bed_at, bed, Some((Vec3::ZERO, 0.)));
        if is_stone {
            let stone = matte(0.8, 0.8, 0.8);
            scene.cube(Vec3::new(0., -1.2, 0.), Vec3::new(4., 2., 4.), stone);
        }
        light_at(&scene, &config(Surface::Deferred, water_bed), Vec3::ZERO)
    };
    let shallow = require_gpu!(light(WaterBed::FromPicture, false, -0.2));
    let stone = light(WaterBed::FromPicture, true, -4.).expect("same GPU");
    let blended = light(WaterBed::Blended, true, -4.).expect("same GPU");
    println!("bed at 20 cm {shallow:.3}, stone {stone:.3}, blended {blended:.3}");
    assert!(shallow.min_element() > 0.1 && stone.min_element() > 0.1);
    assert!((stone / shallow - Vec3::ONE).abs().max_element() < 0.02);
    assert!(blended.y < 0.3 * shallow.y, "the control has no deep water");
}

// The bed moves with the ripples, and a post before the water does not come into it.
#[test]
fn req_rnd_163_ripples_move_the_bed_and_not_what_stands_before_the_water() {
    let eye = Vec3::new(0., 0.7, 0.9);
    let picture = |water_bed, ripples, is_post: bool| {
        let mut scene = pond(eye, -2., matte(0., 0., 0.), Some((Vec3::ZERO, ripples)));
        // A white edge in the bed, across the middle of the picture.
        let white = matte(0.8, 0.8, 0.8);
        scene.cube(Vec3::new(5., -1.95, 0.), Vec3::new(10., 0.1, 40.), white);
        if is_post {
            let red = glowing(Vec3::X, 100.);
            scene.cube(Vec3::new(-0.12, 0.2, 0.3), Vec3::new(0.1, 0.4, 0.1), red);
        }
        let mut renderer = scene.renderer(&config(Surface::Deferred, water_bed))?;
        Some(renderer.render_hdr(4).expect("a picture"))
    };
    let moved = |water_bed| {
        let [still, rough] = [0., 2.].map(|ripples| picture(water_bed, ripples, false));
        let (still, rough) = (still?, rough?);
        let green = |picture: &image::Rgba32FImage| -> Vec<f32> {
            picture.pixels().map(|pixel| pixel.0[1]).collect()
        };
        let (still, rough) = (green(&still), green(&rough));
        let brightest = still.iter().copied().fold(0., f32::max);
        // As a share of the step from the black to the white part of the bed.
        let pairs = still.iter().zip(&rough);
        Some(pairs.map(|(a, b)| (a - b).abs()).fold(0., f32::max) / brightest)
    };
    let blended = require_gpu!(moved(WaterBed::Blended));
    let read = moved(WaterBed::FromPicture).expect("same GPU");
    println!("ripples change the light by {read:.2} of the edge, blended by {blended:.2}");
    assert!(read > 0.6, "the bed stands still");
    assert!(
        blended < 0.3,
        "the light of the water hides that the bed moves"
    );

    let [without, with] = [false, true].map(|post| picture(WaterBed::FromPicture, 2., post));
    let (without, with) = (without.expect("same GPU"), with.expect("same GPU"));
    let mut red = 0;
    for (a, b) in without.pixels().zip(with.pixels()) {
        let more = b.0[0] - a.0[0];
        // All of the post, or nothing of it.
        assert!(
            more < 0.05 || b.0[0] > 50.,
            "{more} of the post in the water"
        );
        red += u32::from(b.0[0] > 50.);
    }
    assert!(red > 100, "there is no post");
}

// The four pixels that are mixed at a place have rays of their own. With one height for all of
// them, a strip a few millimetres above the water counted as below it at its near edge.
#[test]
fn req_rnd_163_what_lies_just_above_the_water_does_not_come_into_its_ripples() {
    let picture = |way: (Surface, WaterBed), above: f32, glow: f32| {
        let eye = Vec3::new(0., 1.5, 4.);
        let mut scene = pond(eye, -2., matte(0., 0., 0.), Some((Vec3::ZERO, 2.)));
        for strip in 0..8 {
            let plane = scene.doc.spawn_plane().scale(6., 1., 0.4);
            let plane = plane.position(0., above, 1. - 1.5 * strip as f32);
            plane.material(glowing(Vec3::X, glow)).build();
        }
        let mut renderer = scene.renderer(&config(way.0, way.1))?;
        Some(renderer.render_hdr(4).expect("a picture"))
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        // The last one is the control: water that reads no picture.
        for (above, water_bed) in [
            (0.002, WaterBed::FromPicture),
            (0.01, WaterBed::FromPicture),
            (0.04, WaterBed::FromPicture),
            (0.002, WaterBed::Blended),
        ] {
            let way = (surface, water_bed);
            let dark = require_gpu!(picture(way, above, 0.));
            let bright = picture(way, above, 100.).expect("same GPU");
            let pairs = dark.pixels().zip(bright.pixels());
            let more: Vec<f32> = pairs.map(|(a, b)| b.0[0] - a.0[0]).collect();
            let of_the_strips = more.iter().filter(|more| **more > 50.).count();
            let in_the_water = more.iter().filter(|more| (0.05..=50.).contains(*more));
            let in_the_water = in_the_water.count();
            println!("{way:?} {above} m above: {in_the_water} pixels, {of_the_strips} of strips");
            assert!(of_the_strips > 1000 && more.iter().all(|more| more.is_finite()));
            assert_eq!(in_the_water, 0, "strips above the water are seen in it");
        }
    }
}
