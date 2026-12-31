//! REQ-RND-163: the bed is seen through still water, as much of it as the depth leaves.
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::World;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, Mesh, QualityTier, RenderConfig, Surface, WaterBed,
    WaterDepth, WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

/// Where the entity of the water stands. The map has to go with it.
const POND: Vec3 = Vec3::new(5., 0., -3.);
/// How long its sides are. The mesh has a side of 1, and the map lies in the space of the mesh.
const SIDE: f32 = 20.;

/// A wide bed below still water that is lit from above, with nothing around that it could mirror.
struct Pond {
    bed: f32,
    colour: Vec3,
    water: Option<WaterDepth>,
    /// Where the camera is, seen from the middle of the water.
    eye: Vec3,
    /// Where the sun shines to. Straight down gives the most light, and its highlight stands
    /// where the camera looks straight down as well.
    sun: Vec3,
}

impl Pond {
    fn scene(&self) -> TestScene {
        let mut scene = TestScene::new(POND + self.eye, POND);
        let bed = scene.doc.spawn_plane().scale(60., 1., 60.);
        let bed = bed.position(POND.x, -0.4, POND.z);
        bed.material(matte(self.bed, self.bed, self.bed)).build();
        if let Some(depth) = &self.water {
            let sheet = scene.doc.spawn_plane().scale(SIDE, 1., SIDE);
            let sheet = sheet.position(POND.x, POND.y, POND.z);
            let [r, g, b] = self.colour.to_array();
            let water = Material {
                roughness: 0.1,
                ..matte(r, g, b)
            };
            let sheet = sheet.material(water);
            let sheet = sheet.component("LevelWater", &LevelWater { ripples: 0. });
            sheet.component("WaterDepth", depth).build();
        }
        let sun = DirectionalLight::new(self.sun, Vec3::ONE).with_intensity(2.);
        scene.sun(sun.with_shadows(true));
        scene
    }

    /// The light at places that are given along X and Z from the middle of the water.
    fn light(&self, config: &RenderConfig, places: &[[f32; 2]]) -> Option<Vec<Vec3>> {
        let scene = self.scene();
        let picture = scene.renderer(config)?.render_hdr(6).expect("a picture");
        let light = |place: &[f32; 2]| {
            let place = POND + Vec3::new(place[0], 0., place[1]);
            let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
            let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
            assert!(light.is_finite(), "a light of {light} at {place}");
            light
        };
        Some(places.iter().map(light).collect())
    }
}

/// Shadows of the sun, so that a sheet that shades its bed is found, and no light from around.
fn config(surface: Surface, water_reflection: WaterReflection) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        water_reflection,
        water_bed: WaterBed::Blended,
        ..Default::default()
    };
    cast_shadows(&mut config);
    config.debug.uniform_sky = Some(0.);
    config
}

const EYE: Vec3 = Vec3::new(0., 3., 2.);

/// What is left of each colour after `depth` metres down and the way up to an eye that is at
/// `eye` from there, and the part of the light that the surface mirrors, both calculated anew
/// from the requirement.
fn expected(eye: Vec3, loss: [f32; 3], depth: f32) -> (Vec3, f32) {
    let cosine = eye.normalize().y;
    let sine_below = (1. - cosine * cosine).sqrt() / 1.333;
    let way = depth + depth / (1. - sine_below * sine_below).sqrt();
    let kept = Vec3::from(loss).to_array().map(|loss| (-loss * way).exp());
    let mirrored = 0.0204 + 0.9796 * (1. - cosine).powi(5);
    (Vec3::from(kept), mirrored)
}

const LOSS: [f32; 3] = [0.9, 0.3, 0.5];

#[test]
fn req_rnd_163_the_bed_and_the_colour_follow_the_law_of_loss_at_known_depths() {
    let versions = [
        (Surface::Deferred, WaterReflection::SkyAndProbes),
        (Surface::Deferred, WaterReflection::MirroredView),
        (Surface::Forward, WaterReflection::SkyAndProbes),
        (Surface::Forward, WaterReflection::MirroredView),
    ];
    for (surface, reflection) in versions {
        let config = config(surface, reflection);
        let light = |bed, colour, deepest: Option<f32>| {
            let water = deepest.map(|deepest| WaterDepth {
                loss: LOSS,
                deepest,
                ..Default::default()
            });
            let pond = Pond {
                bed,
                colour,
                water,
                eye: EYE,
                sun: Vec3::NEG_Y,
            };
            Some(pond.light(&config, &[[0., 0.]])?[0])
        };
        let bare = require_gpu!(light(0.8, Vec3::ZERO, None));
        let black = light(0., Vec3::ZERO, None).expect("same GPU");
        let bed = bare - black;
        let deep = |colour| light(0., colour, Some(200.)).expect("same GPU");
        let own_colour = deep(Vec3::ONE * 0.5) - deep(Vec3::ZERO);
        // The same colour as ground, less what the surface mirrors.
        let ground = light(0.5, Vec3::ZERO, None).expect("same GPU") - black;
        let of_ground = own_colour / ground / (1. - expected(EYE, LOSS, 1.).1);
        println!("{surface:?} {reflection:?}: bed {bed}, own colour {of_ground} of ground");
        assert!(bed.min_element() > 0.1 && own_colour.min_element() > 0.1);
        assert!((of_ground - Vec3::ONE).abs().max_element() < 0.03);
        for depth in [0.5, 1., 2.] {
            let at = |bed, colour| light(bed, colour, Some(depth)).expect("same GPU");
            let glare = at(0., Vec3::ZERO);
            let (kept, mirrored) = expected(EYE, LOSS, depth);
            // The bed is seen through one clearness for all colours, the mean of the three.
            let through = (at(0.8, Vec3::ZERO) - glare) / bed;
            let share = kept.element_sum() / 3. * (1. - mirrored);
            println!("{surface:?} {reflection:?} {depth} m: {through:.4} of the bed, {share:.4}");
            assert!((through - Vec3::splat(share)).abs().max_element() < 0.01);
            // The colour of the water comes in by depth, each part of it on its own.
            let own = (at(0., Vec3::ONE * 0.5) - glare) / own_colour;
            println!("  {own:.4} of its own colour, {:.4}", Vec3::ONE - kept);
            // The largest of three numbers says nothing about one that is none.
            assert!(through.is_finite() && own.is_finite());
            assert!((own - (Vec3::ONE - kept)).abs().max_element() < 0.01);
        }
    }
}

/// A map of five points along X, 1 m apart around the middle of the water, whose depth is given
/// in parts of the greatest one.
fn map(name: &str, depths: [f32; 5]) -> WaterDepth {
    let points = depths.map(|depth| {
        let root = (depth.abs().sqrt() * 255.).round() as u8;
        let (red, blue) = if depth > 0. { (root, 0) } else { (0, root) };
        [red, 0, blue]
    });
    map_of(name, &points)
}

/// A map of these points along X, over 4 m around the middle of the water.
fn map_of(name: &str, points: &[[u8; 3]]) -> WaterDepth {
    let picture = image::RgbaImage::from_fn(points.len() as u32, 2, |x, _| {
        let [red, green, blue] = points[x as usize];
        image::Rgba([red, green, blue, 255])
    });
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("water_{name}.png"));
    picture.save(&file).expect("a picture");
    WaterDepth {
        loss: [1.; 3],
        deepest: 1.,
        highest: 0.,
        map: Some(file.to_string_lossy().into_owned()),
        corner: [-2. / SIDE, -2. / SIDE],
        size: [4. / SIDE, 4. / SIDE],
    }
}

// Between two points of the map the depth is mixed and not its root, the shore lies where the
// ground meets the water, and dry ground is as it is without water.
#[test]
fn req_rnd_163_the_map_says_the_depth_between_its_points() {
    let config = config(Surface::Deferred, WaterReflection::SkyAndProbes);
    let water = map("depths", [-0.25, 0.25, 0.75, 0.75, 1.]);
    let places = [[-1.75, 0.], [-1., 0.], [-0.5, 0.], [0., 0.], [1.5, 0.]];
    let eye = Vec3::new(0., 6., 0.1);
    let light = |bed, water: Option<&WaterDepth>| {
        let pond = Pond {
            bed,
            colour: Vec3::ZERO,
            water: water.cloned(),
            eye,
            sun: Vec3::new(1., -1., 0.).normalize(),
        };
        pond.light(&config, &places)
    };
    let bare = require_gpu!(light(0.8, None));
    let black = light(0., None).expect("same GPU");
    let [seen, glare] = [0.8, 0.].map(|bed| light(bed, Some(&water)).expect("same GPU"));
    let through = |i: usize| (seen[i] - glare[i]).x / (bare[i] - black[i]).x;
    assert_eq!(seen[0], bare[0], "there is water on dry ground");
    for (i, depth) in [(1, 0.25), (2, 0.5), (3, 0.75), (4, 0.875)] {
        let place = Vec3::new(places[i][0], 0., 0.);
        let (kept, mirrored) = expected(eye - place, water.loss, depth);
        let share = kept.x * (1. - mirrored);
        println!("{:?}: {:.4} of the bed, {share:.4}", places[i], through(i));
        assert!((through(i) - share).abs() < 0.012);
    }
}

// `scripts/test_water_depth.py` makes these two points from a bank of 30 cm beside water of 5 cm.
// The water has to begin at 0.3 / 0.35 of the way between them, and is all there 3 cm deeper.
#[test]
fn req_rnd_163_the_shore_lies_between_the_points_of_the_map() {
    // With the shore in the middle of the picture.
    const DRY: f32 = 4. * 0.3 / 0.35;
    let water = WaterDepth {
        loss: [200.; 3],
        deepest: 0.05,
        highest: 0.3,
        corner: [-DRY / SIDE, -2. / SIDE],
        ..map_of("bank", &[[0, 0, 255], [255, 32, 0]])
    };
    let at_depth = |depth: f32| [depth * 4. / 0.35, 0.];
    let places = [-0.004, 0.015, 0.032, 0.045].map(at_depth);
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = config(surface, WaterReflection::SkyAndProbes);
        let eye = Vec3::new(0.2, 1.2, 0.1);
        let light = |bed, water: Option<&WaterDepth>| {
            let pond = Pond {
                bed,
                colour: Vec3::ZERO,
                water: water.cloned(),
                eye,
                sun: Vec3::new(1., -1., 0.).normalize(),
            };
            pond.light(&config, &places)
        };
        let bare = require_gpu!(light(0.8, None));
        let black = light(0., None).expect("same GPU");
        let [seen, glare] = [0.8, 0.].map(|bed| light(bed, Some(&water)).expect("same GPU"));
        assert!(bare[0].min_element() > 0.1);
        assert_eq!(seen[0], bare[0], "there is water on the bank");
        for (i, (depth, begun)) in [(1, (0.015, 0.5)), (2, (0.032, 1.)), (3, (0.045, 1.))] {
            let through = (seen[i] - glare[i]).x / (bare[i] - black[i]).x;
            let place = Vec3::new(places[i][0], 0., 0.);
            let (kept, mirrored) = expected(eye - place, water.loss, depth);
            let share = 1. - begun * (1. - kept.x * (1. - mirrored));
            println!("{surface:?} at {depth} m: {through:.4} of the bed, {share:.4}");
            assert!((through - share).abs() < 0.04);
        }
    }
}

// Issue #1711: at the edge the water fades out, with no hard line.
#[test]
fn req_rnd_163_the_water_begins_without_a_line() {
    // One metre of depth on 40 m, seen flat, under a bright sky that the water mirrors.
    let mut water = map("shore", [-1., -0.5, 0., 0.5, 1.]);
    (water.corner, water.size) = ([-0.5, -0.5], [1., 1.]);
    let mut config = config(Surface::Deferred, WaterReflection::SkyAndProbes);
    config.debug.uniform_sky = Some(1.);
    let pond = Pond {
        bed: 0.05,
        colour: Vec3::ZERO,
        water: Some(water),
        eye: Vec3::new(0., 1., 6.),
        sun: Vec3::NEG_Y,
    };
    let across: Vec<[f32; 2]> = (-150..=150).map(|step| [step as f32 * 0.02, 0.]).collect();
    let light = require_gpu!(pond.light(&config, &across));
    let whole = (light[300] - light[0]).x.abs();
    let steps = light.windows(2).map(|pair| (pair[1] - pair[0]).x.abs());
    let largest = steps.fold(0., f32::max);
    println!("the water changes the light by {whole:.4}, by {largest:.4} in one step");
    assert!(whole > 0.05, "there is no water");
    assert!(largest < 0.2 * whole, "a line at the shore");
}

// The lowest level draws the scene once: the water has the sky, and not the cube beside it.
#[test]
fn req_rnd_163_the_lowest_level_mirrors_the_sky_and_draws_no_view_for_it() {
    let seen = |tier: QualityTier, has_depth: bool| {
        let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
        let sheet = scene.doc.spawn_plane().scale(20., 1., 20.);
        let sheet = sheet.material(Material {
            roughness: 0.1,
            ..matte(0., 0., 0.)
        });
        let sheet = sheet.component("LevelWater", &LevelWater { ripples: 0. });
        if has_depth {
            sheet.component("WaterDepth", &WaterDepth::default())
        } else {
            sheet
        }
        .build();
        let cube = Vec3::new(0., 3., -6.5);
        scene.cube(cube, Vec3::new(4., 3., 1.), glowing(Vec3::X, 24.));
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
        let mut config = config(Surface::Deferred, WaterReflection::of(tier));
        config.debug.uniform_sky = Some(1.);
        let mut renderer = scene.renderer(&config)?;
        let picture = renderer.render_hdr(4).expect("a picture");
        let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
        let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
        Some((light, renderer.frame_counts().draw_calls))
    };
    for has_depth in [false, true] {
        let (low, few) = require_gpu!(seen(QualityTier::Low, has_depth));
        let (high, more) = seen(QualityTier::Ultra, has_depth).expect("same GPU");
        println!("depth {has_depth}: {low} with {few} draws, {high} with {more}");
        assert!(high.x > 0.3 && high.y < 0.01, "no cube in the water");
        assert!(low.y > 0.01 && (low.x - low.y).abs() < 0.01, "no sky in it");
        assert!(few < more, "a view is drawn that nothing shows");
    }
}

// A scene without the component keeps its picture: nothing of it stays when it goes.
#[test]
fn req_rnd_163_water_without_a_depth_is_as_it_was() {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
    scene.sun(sun_light());
    let mut config = config(Surface::Deferred, WaterReflection::MirroredView);
    config.debug.uniform_sky = Some(1.);
    // Nothing else has a mesh: with a new component the water goes to another place among
    // others, and that alone would make the table of objects again.
    let add_water = |world: &mut World| {
        let place = Transform::from_scale(Vec3::new(20., 1., 20.));
        let water = LevelWater { ripples: 1. };
        world.spawn((place, Mesh::plane(), matte(0.1, 0.2, 0.3), water))
    };
    let mut renderer = require_gpu!(scene.renderer(&config));
    let water = add_water(renderer.world_mut());
    let mut picture = |change: &dyn Fn(&mut World)| {
        change(renderer.world_mut());
        renderer.render_hdr(4).expect("a picture").into_raw()
    };
    let depth = || (WaterDepth::default(),);
    let before = picture(&|_| ());
    let with = picture(&|world| assert!(world.insert(water, depth())));
    let after = picture(&|world| assert!(world.remove::<(WaterDepth,)>(water)));
    // Not `assert_eq!`, which would print every value.
    assert!(before != with, "the depth changes nothing");
    assert!(before == after, "something of the depth stayed");
    let mut renderer = scene.renderer(&config).expect("same GPU");
    let water = add_water(renderer.world_mut());
    renderer.world_mut().insert(water, depth());
    let whole = renderer.render_hdr(4).expect("a picture").into_raw();
    assert!(whole == with, "a depth that comes later looks different");
}
