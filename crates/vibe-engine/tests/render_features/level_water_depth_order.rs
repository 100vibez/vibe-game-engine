//! REQ-RND-163: where water with a bed stands in the frame (ADR-0231).
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::World;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, Mesh, QualityTier, ReflectionProbe, Reflections,
    RenderConfig, Sprite, Surface, WaterBed, WaterDepth, WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

/// Adds still water at a height of 0.
fn water(scene: &mut TestScene, colour: Vec3, depth: &WaterDepth) {
    let [r, g, b] = colour.to_array();
    let sheet = scene.doc.spawn_plane().scale(40., 1., 40.);
    let sheet = sheet.material(Material {
        roughness: 0.1,
        ..matte(r, g, b)
    });
    let sheet = sheet.component("LevelWater", &LevelWater { ripples: 0. });
    sheet.component("WaterDepth", depth).build();
}

fn clear(deepest: f32) -> WaterDepth {
    WaterDepth {
        loss: [0.2; 3],
        deepest,
        ..Default::default()
    }
}

/// Both ways to light a surface, each with both ways to see the bed.
const WAYS: [(Surface, WaterBed); 4] = [
    (Surface::Deferred, WaterBed::Blended),
    (Surface::Deferred, WaterBed::FromPicture),
    (Surface::Forward, WaterBed::Blended),
    (Surface::Forward, WaterBed::FromPicture),
];

/// Reflections on the screen, and water that mirrors no view of its own.
fn config((surface, water_bed): (Surface, WaterBed)) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        water_bed,
        water_reflection: WaterReflection::SkyAndProbes,
        reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    config
}

fn light_at(scene: &TestScene, config: &RenderConfig, places: &[Vec3]) -> Option<Vec<Vec3>> {
    let picture = scene.renderer(config)?.render_hdr(8).expect("a picture");
    let light = |place: &Vec3| {
        let (x, y) = scene.pixel(*place, WIDTH, HEIGHT);
        let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
        assert!(light.is_finite(), "a light of {light} at {place}");
        light
    };
    Some(places.iter().map(light).collect())
}

/// What a red cube adds to a polished stone whose top is at `top`, at the place where the
/// stone shows it. The water is at a height of 0, and as deep as `deepest` says.
fn cube_in_the_stone(way: (Surface, WaterBed), top: f32, deepest: Option<f32>) -> Option<f32> {
    let light = |glow| {
        let eye = Vec3::new(0., top + 2., 4.);
        let mut scene = TestScene::new(eye, Vec3::new(0., top, 0.));
        let stone = mirror(Vec3::ONE);
        scene.cube(Vec3::new(0., top - 0.5, 0.), Vec3::new(8., 1., 8.), stone);
        if let Some(deepest) = deepest {
            water(&mut scene, Vec3::ZERO, &clear(deepest));
        }
        let cube = Vec3::new(0., top + 2., -4.);
        scene.cube(cube, Vec3::new(2., 1.6, 1.), glowing(Vec3::X, glow));
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
        let light = light_at(&scene, &config(way), &[Vec3::new(0., top, 0.)])?;
        Some(light[0].x)
    };
    Some(light(24.)? - light(0.)?)
}

// What the stone would find on the screen would lie on top of the water, as if there were none.
#[test]
fn req_rnd_163_a_polished_stone_under_water_lays_no_reflection_on_top_of_it() {
    for way in WAYS {
        let under = require_gpu!(cube_in_the_stone(way, -0.3, Some(0.3)));
        println!("{way:?}: the cube adds {under:.3} to the stone under water");
        assert!(under.abs() < 0.01);
    }
}

// A pool that has run dry has no water that could keep a reflection off its ground.
#[test]
fn req_rnd_163_water_without_a_depth_of_its_own_is_no_water() {
    for way in WAYS {
        let without = require_gpu!(cube_in_the_stone(way, -0.3, None));
        let dry = cube_in_the_stone(way, -0.3, Some(0.)).expect("same GPU");
        println!("{way:?}: the cube adds {dry:.3} in a dry pool, {without:.3} without one");
        assert!(without > 5. && (dry - without).abs() < 0.001 * without);
    }
}

#[test]
fn req_rnd_163_the_same_stone_above_the_water_has_its_reflection() {
    for way in WAYS {
        let above = require_gpu!(cube_in_the_stone(way, 0.3, Some(0.3)));
        println!("{way:?}: the cube adds {above:.3} to the stone above the water");
        assert!(above > 5.);
    }
}

// The wall takes the picture that is there: with the water over its bed in it.
#[test]
fn req_rnd_163_a_mirror_beside_the_water_shows_the_bed_in_the_colour_of_the_water() {
    const ON_THE_WALL: Vec3 = Vec3::new(0., 0.6, -3.);
    const ON_THE_WATER: Vec3 = Vec3::new(0., 0., -1.2);
    for way in WAYS {
        let light = |deepest: Option<f32>| {
            let mut scene = TestScene::new(Vec3::new(0., 1.6, 2.), Vec3::new(0., 0.3, -2.));
            let bed = scene.doc.spawn_plane().scale(40., 1., 40.);
            let bed = bed.position(0., -0.04, 0.);
            bed.material(matte(0.8, 0.1, 0.1)).build();
            if let Some(deepest) = deepest {
                let depth = WaterDepth {
                    loss: [19., 2.5, 7.5],
                    ..clear(deepest)
                };
                water(&mut scene, Vec3::new(0., 0.4, 0.), &depth);
            }
            let wall = mirror(Vec3::ONE);
            scene.cube(Vec3::new(0., 1., -3.5), Vec3::new(8., 3., 1.), wall);
            let sun = DirectionalLight::new(Vec3::new(0.6, -1., 0.).normalize(), Vec3::ONE);
            scene.sun(sun.with_intensity(2.));
            light_at(&scene, &config(way), &[ON_THE_WATER, ON_THE_WALL])
        };
        let bare = require_gpu!(light(None));
        let seen = light(Some(0.04)).expect("same GPU");
        println!("{way:?}: water {}, wall {}", seen[0], seen[1]);
        println!("  bare bed {}, wall {}", bare[0], bare[1]);
        let share = |light: Vec3| light.x / light.element_sum();
        let [on_water, on_wall, of_bed] = [seen[0], seen[1], bare[1]].map(share);
        assert!(of_bed - on_water > 0.1, "the water has no colour");
        assert!((on_wall - on_water).abs() < 0.05, "the wall shows no water");
        assert!(on_wall > 0.1, "the wall shows no bed");
    }
}

/// Puts something black that lets half of the light through between the camera and the middle.
fn put(is_glass: bool, world: &mut World) {
    let half = Vec4::new(0., 0., 0., 0.5);
    let mut there = Transform::from_position(Vec3::new(0., 1., 2.));
    if is_glass {
        there.scale = Vec3::new(1.5, 1.5, 0.01);
        let pane = Material {
            base_color: half,
            roughness: 1.,
            ..Default::default()
        };
        world.spawn((there, Mesh::cube(), pane));
    } else {
        there.scale = Vec3::splat(400.);
        let sprite = Sprite {
            color: half.to_array(),
            ..Default::default()
        };
        world.spawn((there, sprite));
    }
}

// Smoke and particles are drawn as sprites are.
#[test]
fn req_rnd_163_glass_and_sprites_stand_before_the_water() {
    for way in &WAYS[..2] {
        let way = *way;
        let light = |is_water, before: Option<bool>| {
            let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
            let bed = scene.doc.spawn_plane().scale(40., 1., 40.);
            let bed = bed.position(0., -0.3, 0.);
            bed.material(matte(0.8, 0.8, 0.8)).build();
            if is_water {
                // Its light is its own, so what comes before it takes that away or nothing.
                water(&mut scene, Vec3::ONE * 0.8, &clear(100.));
            }
            let sun = DirectionalLight::new(Vec3::new(0.6, -1., 0.).normalize(), Vec3::ONE);
            scene.sun(sun.with_intensity(2.));
            let mut renderer = scene.renderer(&config(way))?;
            if let Some(is_glass) = before {
                put(is_glass, renderer.world_mut());
            }
            let picture = renderer.render_hdr(4).expect("a picture");
            let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
            Some(picture.get_pixel(x, y).0[1])
        };
        let all = [true, false].map(|is_water| light(is_water, None));
        let [Some(water), Some(bed)] = all else {
            return;
        };
        assert!(water > 0.1 && water != bed, "there is no water");
        for is_glass in [true, false] {
            let left =
                |is_water, all: f32| light(is_water, Some(is_glass)).expect("same GPU") / all;
            let (on_water, on_bed) = (left(true, water), left(false, bed));
            println!(
                "glass {is_glass}: {on_water:.3} is left before water, {on_bed:.3} before ground"
            );
            assert!((0.2..0.8).contains(&on_bed), "nothing stands there");
            assert!((on_water - on_bed).abs() < 0.03);
        }
    }
}

// The water has the fog of a surface at its own distance, however far below it the bed lies.
#[test]
fn req_rnd_163_the_water_has_the_fog_of_its_own_distance() {
    for way in &WAYS[..2] {
        let way = *way;
        const PLACE: Vec3 = Vec3::new(0., 0., -14.);
        let light = |bed_at: f32, is_water, fog: f32| {
            let mut scene = TestScene::new(Vec3::new(0., 3., 4.), PLACE);
            let bed = scene.doc.spawn_plane().scale(400., 1., 400.);
            let bed = bed.position(0., bed_at, 0.);
            bed.material(matte(0., 0., 0.)).build();
            if is_water {
                // So dark that nothing of the bed is left.
                let dark = WaterDepth {
                    loss: [2.; 3],
                    ..clear(100.)
                };
                water(&mut scene, Vec3::ZERO, &dark);
            }
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
            let mut renderer = scene.renderer(&config(way))?;
            let fog = FogSettings::exponential([1.; 3], fog);
            renderer.world_mut().spawn((fog,));
            let picture = renderer.render_hdr(4).expect("a picture");
            let (x, y) = scene.pixel(PLACE, WIDTH, HEIGHT);
            Some(picture.get_pixel(x, y).0[1])
        };
        let ground = require_gpu!(light(0., false, 0.05));
        let water = light(-6., true, 0.05).expect("same GPU");
        let bed = light(-6., false, 0.05).expect("same GPU");
        println!(
            "fog of {water:.4} on the water, {ground:.4} on ground there, {bed:.4} on the bed"
        );
        assert!(ground > 0.05 && bed > 1.1 * ground, "there is no fog");
        assert!((water / ground - 1.).abs() < 0.02);
    }
}

/// What a mirror above the water shows of a glowing bed under it, by a reflection probe.
fn bed_in_a_probe(depth: Option<WaterDepth>) -> Option<f32> {
    let mut scene = TestScene::new(Vec3::new(0., 0.6, 4.), Vec3::new(0., 1.2, 0.));
    scene.cube(Vec3::NEG_Y, Vec3::new(40., 0.2, 40.), glowing(Vec3::Y, 1.));
    let sheet = scene.doc.spawn_plane().scale(40., 1., 40.);
    let sheet = sheet.material(matte(0., 0., 0.));
    let sheet = sheet.component("LevelWater", &LevelWater { ripples: 0. });
    match &depth {
        Some(depth) => sheet.component("WaterDepth", depth),
        None => sheet,
    }
    .build();
    scene.sphere(Vec3::new(0., 1.2, 0.), 1., mirror(Vec3::ONE));
    scene.sun(sun_light().with_intensity(0.));
    let probe = scene.doc.spawn("Probe").position(0., 1.2, 0.);
    let around = ReflectionProbe::new(30., 6., 30.);
    probe.component("ReflectionProbe", &around).build();
    let mut config = config(WAYS[0]);
    config.reflections = Reflections::SkyOnly;
    let picture = scene.renderer(&config)?.render_hdr(20).expect("a picture");
    // The lower half of the ball, which mirrors what is below it.
    let (x, y) = scene.pixel(Vec3::new(0., 0.95, 0.43), WIDTH, HEIGHT);
    Some(picture.get_pixel(x, y).0[1])
}

// A probe has no water of its own: an opaque sheet in it would hide the bed.
#[test]
fn req_rnd_163_a_reflection_probe_sees_the_bed_and_no_sheet() {
    let bed = require_gpu!(bed_in_a_probe(Some(clear(1.))));
    let sheet = bed_in_a_probe(None).expect("same GPU");
    println!("a probe has {bed} of the bed, and {sheet} through an opaque sheet");
    assert!(bed > 0.5, "the sheet hides the bed");
    assert!(sheet < 0.05 * bed, "the ball does not show the water");
}

// A look under water is not part of the requirement. What is seen there has to be finite.
#[test]
fn req_rnd_163_a_camera_below_the_water_gets_a_picture() {
    for way in WAYS {
        for height in [-0.5, 0.] {
            let mut scene = TestScene::new(Vec3::new(0., height, 4.), Vec3::new(0., 0.4, 0.));
            water(&mut scene, Vec3::new(0.1, 0.2, 0.3), &clear(1.));
            scene.cube(Vec3::ZERO, Vec3::ONE, matte(0.8, 0.8, 0.8));
            scene.sun(sun_light());
            let mut renderer = require_gpu!(scene.renderer(&config(way)));
            let picture = renderer.render_hdr(3).expect("a picture").into_raw();
            assert!(picture.iter().all(|value| value.is_finite()));
            // The fourth value of a pixel is no light.
            let mut pixels = picture.chunks(4);
            let is_lit = pixels.any(|pixel| pixel[..3].iter().all(|value| *value > 0.01));
            assert!(is_lit, "a black picture");
        }
    }
}
