//! The edge of the shadow of the sun is as wide as its half degree makes it, by the distance of
//! what casts it (REQ-RND-173).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::{
    DebugSettings, DirectionalLight, LevelWater, Material, QualityTier, RenderConfig, SunShadows,
    WaterWind,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// The radius of the sun over its distance.
const SUN_RADIUS: f32 = 0.00465;

fn config(cascades: CsmConfig) -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::Cascades(cascades),
        debug: DebugSettings {
            uniform_sky: Some(0.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A floor at 0 under a sun straight above of a part of its light. A slab for each of the
/// `slabs`, by its height over the floor and the X of its edge in metres, covers what is on the
/// side of X below its edge.
fn scene(slabs: &[(f32, f32)], part: f32) -> TestScene {
    let mut scene = lit(slabs, part);
    let floor = Vec3::new(40.0, 0.1, 40.0);
    scene.cube(Vec3::Y * -0.05, floor, matte(0.5, 0.5, 0.5));
    scene
}

/// The same over level water with a wind, whose own colour is this grey.
fn water(slabs: &[(f32, f32)], part: f32, grey: f32) -> TestScene {
    let mut scene = lit(slabs, part);
    let wind = WaterWind {
        speed: 3.0,
        ..WaterWind::default()
    };
    let sheet = scene.doc.spawn_plane().scale(40.0, 1.0, 40.0);
    let sheet = sheet.material(Material {
        roughness: 0.13,
        ..matte(grey, grey, grey)
    });
    let sheet = sheet.component("LevelWater", &LevelWater::default());
    sheet.component("WaterWind", &wind).build();
    scene
}

/// The sun and the slabs, without a floor.
fn lit(slabs: &[(f32, f32)], part: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.6, 0.8, 0.0), Vec3::ZERO);
    let sun = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(2.0 * part);
    scene.sun(sun.with_shadows(!slabs.is_empty()));
    for (height, edge) in slabs {
        let slab = Vec3::new(10.0, 0.1, 20.0);
        let middle = Vec3::new(edge - 5.0, height + 0.05, 0.0);
        scene.cube(middle, slab, matte(0.5, 0.5, 0.5));
    }
    scene
}

/// The part of a disc that a straight edge leaves open, `x` radii beside its middle.
fn open_part(x: f32) -> f32 {
    let x = x.clamp(-1.0, 1.0);
    0.5 + (x * (1.0 - x * x).sqrt() + x.asin()) / std::f32::consts::PI
}

// REQ-RND-173, criterion 1
#[test]
fn req_rnd_173_an_edge_is_as_wide_as_the_sun_makes_it() {
    let config = config(QualityTier::High.csm_config());
    let floor = |part: f32| scene(&[], part).shoot("sun_edge_open", &config, 3);
    require_gpu!(floor(1.0));
    let mut wrong = Vec::new();
    for height in [10.0, 40.0] {
        let name = format!("sun_edge_{height}");
        let shot = scene(&[(height, 0.0)], 1.0)
            .shoot(&name, &config, 3)
            .expect("there is a GPU");
        for x in [-0.5_f32, 0.0, 0.5] {
            let place = Vec3::X * (x * height * SUN_RADIUS);
            // The floor without the slab, under a sun of that part of the light.
            let [least, most] = [-0.08, 0.08].map(|by| {
                let part = floor(open_part(x) + by).expect("there is a GPU");
                part.luma(place)
            });
            let luma = shot.luma(place);
            println!("{height} m, {x} radii: {luma:.3}, right is {least:.3} to {most:.3}");
            if !(least..=most).contains(&luma) {
                wrong.push(format!("{height} m, {x} radii"));
            }
        }
    }
    assert!(wrong.is_empty(), "not as the sun makes it: {wrong:?}");
}

// REQ-RND-173, criterion 2
#[test]
fn req_rnd_173_an_edge_is_sharp_where_the_thing_touches() {
    let config = config(QualityTier::High.csm_config());
    let shot = require_gpu!(scene(&[(0.0, 0.0)], 1.0).shoot("sun_edge_touch", &config, 3));
    let open = scene(&[], 1.0).shoot("sun_edge_open", &config, 3);
    let place = Vec3::X * 0.03;
    let open = open.expect("there is a GPU").luma(place);
    let luma = shot.luma(place);
    assert!(
        luma > 0.98 * open,
        "{luma} beside the slab, {open} without it"
    );
}

// REQ-RND-173, criterion 3
#[test]
fn req_rnd_173_a_thing_near_the_ground_keeps_its_shadow_under_a_far_one() {
    let config = config(QualityTier::High.csm_config());
    // The far slab ends 5 cm before the near one. Where it covers the near one, the map does not
    // hold that.
    let (low, high) = ((0.1, 0.0), (30.0, -0.05));
    let near = require_gpu!(scene(&[low], 1.0).shoot("sun_edge_near", &config, 3));
    let both = scene(&[low, high], 1.0).shoot("sun_edge_near_and_far", &config, 3);
    let place = Vec3::X * -0.03;
    let (near, both) = (near.luma(place), both.expect("there is a GPU").luma(place));
    println!("under the near slab: {near:.3}, and with a far one above it: {both:.3}");
    assert!(
        both < near + 0.02,
        "{both} under two slabs, {near} under one"
    );
}

// REQ-RND-173, criterion 4
#[test]
fn req_rnd_173_low_has_the_edge_that_it_had() {
    let low = QualityTier::Low.csm_config();
    assert_eq!((low.edge_taps, low.pcf_kernel_size), (0, 3));
}

/// The light of this water at places, before tone mapping.
fn light_of(scene: &TestScene, places: &[Vec3]) -> Option<Vec<f32>> {
    let mut renderer = scene.renderer(&config(QualityTier::High.csm_config()))?;
    let picture = renderer.render_hdr(3).expect("a picture");
    let at = |place: &Vec3| {
        let (x, y) = scene.pixel(*place, WIDTH, HEIGHT);
        picture.get_pixel(x, y).0[1]
    };
    Some(places.iter().map(at).collect())
}

// REQ-RND-173, criterion 7: what the sun adds to the colour of the water, without what the
// water mirrors, is the part that the open part of its disc gives.
#[test]
fn req_rnd_173_level_water_with_a_wind_has_the_same_edge() {
    let height = 40.0;
    let radii = [-0.5_f32, 0.0, 0.5];
    let places = radii.map(|x| Vec3::X * (x * height * SUN_RADIUS));
    let own = |slabs: &[(f32, f32)], part: f32| -> Option<Vec<f32>> {
        let all = light_of(&water(slabs, part, 0.5), &places)?;
        let mirrored = light_of(&water(slabs, part, 0.0), &places)?;
        Some(all.iter().zip(mirrored).map(|(a, b)| a - b).collect())
    };
    let slab = [(height, 0.0)];
    let open = require_gpu!(own(&[], 1.0));
    let shaded = own(&slab, 1.0).expect("same GPU");
    // The light that is there without the sun is no part of its own.
    let around = own(&slab, 0.0).expect("same GPU");
    for (i, x) in radii.into_iter().enumerate() {
        let sun = open[i] - around[i];
        let (part, right) = ((shaded[i] - around[i]) / sun, open_part(x));
        println!(
            "{x} radii: {part:.3} of the sun, right is {right:.3}, {:.3} around",
            around[i] / open[i]
        );
        assert!(sun > 0.01, "the sun does not light the water: {sun}");
        assert!((part - right).abs() < 0.08, "{part} at {x} radii");
    }
}
