//! REQ-RND-093, criterion 5: the water's own colour is lit by the scene (issue #1374).
use crate::common::*;
use crate::open_sky::wait_for_cells;
use crate::ray_hardware;
use crate::surface_looks::add_looks;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::rays::RayPreference;
use vibe_engine::renderer::{
    AmbientLight, BandEdge, DirectionalLight, LampShadows, LevelWater, Material, PointLight,
    QualityTier, RenderConfig, SkyOpenness, SunShadows, Surface, SurfaceLook, Tint,
};
use vibe_engine::scene::SceneBuilderExt;

/// The colour of the puddle that the issue was found with.
const MUD: Vec3 = Vec3::new(0.035, 0.030, 0.022);
/// On the ground, in the sun and in the shadow of the wall. The camera sees both.
const PLACES: [Vec3; 2] = [Vec3::new(-1., 0., 0.), Vec3::new(3., 0., 0.)];
/// Where the two places mirror a thing, seen from the camera.
const MIRRORED: [Vec3; 2] = [Vec3::new(-1.4, 2., -2.), Vec3::new(4.2, 2., -2.)];
/// A look that leaves a quarter of the light of the sun.
const QUARTER: &str = "quarter";

/// What covers the ground of the scene.
#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Water,
    Matt,
}

/// A yard with a wall beside it, whose shadow is three metres long.
#[derive(Clone, Copy)]
struct Yard {
    ground: Ground,
    color: Vec3,
    look: Option<&'static str>,
    ev100: f32,
    sun: f32,
    /// How bright two cubes glow at [`MIRRORED`].
    glow: f32,
}

impl Yard {
    fn new(ground: Ground) -> Self {
        Self {
            ground,
            color: MUD,
            look: None,
            ev100: 0.,
            sun: 3.,
            glow: 0.,
        }
    }

    fn scene(self) -> TestScene {
        let mut scene = TestScene::new(Vec3::new(0., 5., 5.), Vec3::ZERO);
        cover(&mut scene, self.ground, self.color, self.look);
        let grey = matte(0.5, 0.5, 0.5);
        scene.cube(Vec3::new(5.5, 1.5, 0.), Vec3::new(1., 3., 20.), grey);
        for (place, color) in MIRRORED.into_iter().zip([Vec3::X, Vec3::Y]) {
            scene.cube(place, Vec3::splat(0.7), glowing(color, self.glow));
        }
        let light = DirectionalLight::new(Vec3::new(-1., -1., 0.).normalize(), Vec3::ONE);
        scene.sun(light.with_intensity(self.sun).with_shadows(true));
        let quarter = SurfaceLook {
            edges: vec![BandEdge { at: 0., soft: 0. }],
            levels: vec![0., 0.25],
            ..SurfaceLook::named(QUARTER)
        };
        // Row 1 of the table is another look, so that the right row has to be found.
        add_looks(&mut scene, vec![SurfaceLook::named("other"), quarter]);
        scene.exposed(self.ev100);
        scene
    }
}

/// Covers the ground.
fn cover(scene: &mut TestScene, ground: Ground, color: Vec3, look: Option<&str>) {
    let material = Material {
        roughness: 1.,
        look: look.map(str::to_owned),
        ..matte(color.x, color.y, color.z)
    };
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.);
    let plane = plane.material(material);
    match ground {
        Ground::Water => plane.component("LevelWater", &LevelWater { ripples: 0. }),
        Ground::Matt => plane,
    }
    .build();
}

fn no_light_from_all_sides(scene: &mut TestScene) {
    let none = AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.,
    };
    let entity = scene.doc.spawn("No ambient light");
    entity.component("AmbientLight", &none).build();
}

fn with_sun_shadows() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..Default::default()
    }
}

/// The light at places, before tone mapping.
fn light(
    scene: &TestScene,
    config: &RenderConfig,
    frames: u32,
    places: &[Vec3],
) -> Option<Vec<Vec3>> {
    let mut renderer: HeadlessRenderer = scene.renderer(config)?;
    if let SkyOpenness::Cells(_) = config.sky_openness {
        renderer.render_hdr(1).expect("a picture");
        wait_for_cells(&mut renderer);
    }
    let picture = renderer.render_hdr(frames).expect("a picture");
    let at = |place: &Vec3| {
        let (x, y) = scene.pixel(*place, WIDTH, HEIGHT);
        let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
        assert!(light.is_finite(), "a light of {light} at {place}");
        light
    };
    Some(places.iter().map(at).collect())
}

fn less(all: Vec<Vec3>, without: Vec<Vec3>) -> Vec<Vec3> {
    all.into_iter().zip(without).map(|(a, b)| a - b).collect()
}

/// What the colour of the ground adds to the picture at the two places: the picture without
/// that of black ground, which has the same reflections.
fn own(yard: Yard, config: &RenderConfig) -> Option<Vec<Vec3>> {
    let black = Yard {
        color: Vec3::ZERO,
        ..yard
    };
    let all = light(&yard.scene(), config, 4, &PLACES)?;
    let without = light(&black.scene(), config, 4, &PLACES).expect("same GPU");
    Some(less(all, without))
}

/// What the two places show of a red and a green cube that begin to glow.
fn mirrors(yard: Yard, config: &RenderConfig) -> Option<Vec<Vec3>> {
    let glowing = Yard { glow: 24., ..yard };
    let all = light(&glowing.scene(), config, 4, &PLACES)?;
    let without = light(&yard.scene(), config, 4, &PLACES).expect("same GPU");
    Some(less(all, without))
}

/// Without this, ordinary ground would pass every test of the colour.
fn check_that_it_is_water(yard: Yard, config: &RenderConfig) {
    assert!(yard.ground == Ground::Water);
    let seen = mirrors(yard, config).expect("same GPU");
    assert!(
        seen[0].x > 0.2 && seen[1].y > 0.2,
        "no mirrored cubes: {seen:?}"
    );
}

/// Whether a light is within a part of another one, which is there.
fn near(a: Vec3, b: Vec3, part: f32) -> bool {
    a.is_finite() && b.is_finite() && b.min_element() > 1e-4 && {
        (a - b).abs().cmple(b * part).all()
    }
}

#[test]
fn req_rnd_093_only_the_water_mirrors_the_cubes() {
    let config = with_sun_shadows();
    let matt = require_gpu!(mirrors(Yard::new(Ground::Matt), &config));
    println!("matt ground shows {matt:?}");
    assert!(matt.iter().all(|light| light.abs().max_element() < 0.01));
    check_that_it_is_water(Yard::new(Ground::Water), &config);
}

// The table of the issue: the colour did not change with the exposure, and was far brighter
// than the same material that is no water.
#[test]
fn req_rnd_093_the_colour_of_water_is_lit_as_the_same_matt_ground() {
    let config = with_sun_shadows();
    let water = require_gpu!(own(Yard::new(Ground::Water), &config));
    let matt = own(Yard::new(Ground::Matt), &config).expect("same GPU");
    println!("water {water:?}, matt {matt:?}");
    for (water, matt) in water.iter().zip(&matt) {
        assert!(near(*water, *matt, 0.1), "water {water}, ground {matt}");
    }
    assert!(
        water[0].y > 2. * water[1].y,
        "in the sun, then in the shadow: {water:?}"
    );
    check_that_it_is_water(Yard::new(Ground::Water), &config);
}

#[test]
fn req_rnd_093_the_colour_of_water_has_the_look_of_its_material() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            ..with_sun_shadows()
        };
        let yard = |ground| Yard {
            look: Some(QUARTER),
            ..Yard::new(ground)
        };
        let water = require_gpu!(own(yard(Ground::Water), &config));
        let matt = own(yard(Ground::Matt), &config).expect("same GPU");
        let plain = own(Yard::new(Ground::Matt), &config).expect("same GPU");
        println!("{surface:?}: water {water:?}, ground {matt:?}, without a look {plain:?}");
        // The light from all sides is in both.
        assert!(plain[0].x > 1.5 * matt[0].x, "the look changes nothing");
        for (water, matt) in water.iter().zip(&matt) {
            assert!(near(*water, *matt, 0.1), "water {water}, ground {matt}");
        }
        check_that_it_is_water(yard(Ground::Water), &config);
    }
}

fn with_ray_shadows() -> RenderConfig {
    RenderConfig {
        surface: Surface::Deferred,
        lamp_shadows: LampShadows::of(QualityTier::High),
        ray_shadows: Some(RayPreference::Hardware),
        ..Default::default()
    }
}

/// Places across the edge of the shadow of [`half_shaded`].
fn across_the_edge() -> Vec<Vec3> {
    let place = |step: i32| Vec3::new(step as f32 * 0.1, 0., 0.);
    (-12..=12).map(place).collect()
}

/// Ground under a wide lamp, half of which a board hides from the places in the middle.
fn half_shaded(ground: Ground, color: Vec3) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 5., 5.), Vec3::ZERO);
    cover(&mut scene, ground, color, None);
    let grey = matte(0.5, 0.5, 0.5);
    scene.cube(Vec3::new(-1.5, 1.5, 0.), Vec3::new(3., 0.05, 2.), grey);
    let lamp = PointLight {
        radius: 0.4,
        cast_shadows: true,
        ..PointLight::new(Vec3::ONE, 12.).with_intensity(60.)
    };
    let entity = scene.doc.spawn("Lamp").position(0., 3., 0.);
    entity.component("PointLight", &lamp).build();
    let dark = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.);
    scene.sun(dark);
    no_light_from_all_sides(&mut scene);
    scene
}

#[test]
fn req_rnd_093_a_wide_lamp_has_the_same_soft_shadow_on_water_and_ground() {
    let rays = with_ray_shadows();
    if !ray_hardware::is_there("REQ-RND-093, soft lamp shadows on water,") {
        return;
    }
    let maps = RenderConfig {
        ray_shadows: None,
        ..rays.clone()
    };
    let places = across_the_edge();
    // The shadow of the rays comes in within eight frames after its scene is made.
    let own = |ground, config: &RenderConfig| {
        let all = light(&half_shaded(ground, MUD), config, 40, &places)?;
        let black = half_shaded(ground, Vec3::ZERO);
        Some(less(all, light(&black, config, 40, &places)?))
    };
    let water = require_gpu!(own(Ground::Water, &rays));
    let ground = own(Ground::Matt, &rays).expect("same GPU");
    let by_maps = own(Ground::Matt, &maps).expect("same GPU");
    let most = ground.iter().map(|light| light.x).fold(0., f32::max);
    assert!(most > 1e-3, "the lamp lights nothing");
    let off = |other: &[Vec3]| {
        let parts = other.iter().zip(&ground);
        let parts = parts.map(|(a, b)| (*a - *b).abs().max_element() / most);
        parts.fold(0., f32::max)
    };
    let (water_off, maps_off) = (off(&water), off(&by_maps));
    println!("off the ground: water {water_off:.3}, a shadow of the maps {maps_off:.3}");
    assert!(maps_off > 0.2, "rays and maps give the same shadow");
    assert!(water_off < 0.1, "water {water:?}, ground {ground:?}");
    // The board above the water is seen in it, which it is not on ground.
    let board = |ground| light(&half_shaded(ground, Vec3::ZERO), &rays, 40, &places);
    let (on_water, on_ground) = (board(Ground::Water), board(Ground::Matt));
    let differs = on_water.zip(on_ground).is_some_and(|(water, ground)| {
        let mut pairs = water.iter().zip(&ground);
        pairs.any(|(a, b)| (*a - *b).abs().max_element() > 1e-3)
    });
    assert!(differs, "the water mirrors nothing");
}

/// A board of a colour behind the ground, under a wide lamp, and a small dark board far to its left if
/// it is `blocked`. That one stands neither between the lamp and the first board nor in the way
/// of the camera or its mirror picture.
fn lit_board(ground: Ground, color: Vec3, board: Vec3, blocked: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 5., 5.), Vec3::ZERO);
    cover(&mut scene, ground, color, None);
    let board = matte(board.x, board.y, board.z);
    scene.cube(Vec3::new(1.4, 2., -2.05), Vec3::new(1.8, 1.8, 0.1), board);
    if blocked {
        let place = Vec3::new(-2.22, 1.5, -2.03);
        scene.cube(place, Vec3::new(1.2, 0.06, 1.2), matte(0., 0., 0.));
    }
    let lamp = PointLight {
        radius: 0.4,
        cast_shadows: true,
        ..PointLight::new(Vec3::ONE, 14.).with_intensity(60.)
    };
    let entity = scene.doc.spawn("Lamp").position(0., 3., 0.);
    entity.component("PointLight", &lamp).build();
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
    no_light_from_all_sides(&mut scene);
    scene
}

// The mirrored camera sees other places at its pixels than the camera does, so what the rays
// found for the pixels of the camera is no shadow there.
#[test]
fn req_rnd_093_a_mirrored_board_has_no_shadow_from_the_pixels_of_the_camera() {
    if !ray_hardware::is_there("REQ-RND-093, a mirrored board and rays,") {
        return;
    }
    let config = with_ray_shadows();
    // The middle of the front of the board, and where the water shows it.
    let board = Vec3::new(1.4, 2., -2.);
    let on_water = Vec3::new(1.0, 0., 0.);
    // The mirror picture has half the size. The pixel of the camera that has the number of its
    // pixel of the board sees this place on the ground, which the small board shades.
    let same_number = Vec3::new(-4.44, 0., -4.06);
    let see = |ground, color, of_board, blocked| {
        let places = [board, on_water, same_number];
        let scene = lit_board(ground, color, of_board, blocked);
        light(&scene, &config, 40, &places)
    };
    let on_black = |of_board, blocked| see(Ground::Water, Vec3::ZERO, of_board, blocked);
    let clear = require_gpu!(on_black(Vec3::ONE, false));
    let blocked = on_black(Vec3::ONE, true).expect("same GPU");
    let left = [0, 1].map(|i| blocked[i].x / clear[i].x);
    println!(
        "left of the light: board {:.4}, mirrored {:.4}",
        left[0], left[1]
    );
    // Bare ground is as bright there, but it does not follow the colour of the board.
    let no_red = on_black(Vec3::new(0., 1., 1.), false).expect("same GPU");
    let red = clear[1].x - no_red[1].x;
    println!("the red of the board adds {red:.4} to the water");
    assert!(red > 0.02, "the water does not show the board");
    assert!((left[0] - 1.).abs() < 0.01, "the board itself is shaded");
    assert!((left[1] - 1.).abs() < 0.01, "the mirrored board is shaded");
    // Without this shadow the test would find nothing. The even light of the sky stays in it.
    let grey = |blocked| {
        let seen = see(Ground::Matt, Vec3::splat(0.5), Vec3::ONE, blocked);
        seen.expect("same GPU")[2].x
    };
    assert!(grey(true) < 0.75 * grey(false), "no shadow at that pixel");
}

/// The light of the ground at the origin under a roof that glows red.
fn under_a_roof(ground: Ground, color: Vec3, glow: f32, openness: SkyOpenness) -> Option<Vec3> {
    let mut scene = TestScene::new(Vec3::new(0., 2.7, 1.5), Vec3::ZERO);
    cover(&mut scene, ground, color, None);
    let roof = Material {
        emissive: Vec3::X,
        emissive_intensity: glow,
        ..matte(0.5, 0.5, 0.5)
    };
    scene.cube(Vec3::new(0., 3., -0.5), Vec3::new(8., 0.3, 5.), roof);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
    let mut config = RenderConfig {
        sky_openness: openness,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(1.);
    Some(light(&scene, &config, 4, &[Vec3::ZERO])?[0])
}

// The part of the sky that a surface sees (REQ-RND-156) is one of the lights of the water.
#[test]
fn req_rnd_093_water_under_a_roof_gets_the_light_of_the_sky_that_ground_gets_there() {
    let own = |ground, openness| {
        let all = under_a_roof(ground, MUD, 0., openness)?;
        Some(all - under_a_roof(ground, Vec3::ZERO, 0., openness)?)
    };
    let cells = SkyOpenness::Cells(QualityTier::Medium);
    let water = require_gpu!(own(Ground::Water, cells));
    let ground = own(Ground::Matt, cells).expect("same GPU");
    let open = own(Ground::Matt, SkyOpenness::None).expect("same GPU");
    println!("under a roof: water {water}, ground {ground}, without the cells {open}");
    assert!(ground.x < 0.7 * open.x, "the roof takes no light");
    assert!(near(water, ground, 0.1), "water {water}, ground {ground}");
    // In this same scene the water mirrors the roof, and ground does not.
    let mirrored = [Ground::Water, Ground::Matt].map(|ground| {
        let seen = |glow| under_a_roof(ground, MUD, glow, cells).expect("same GPU").x;
        seen(24.) - seen(0.)
    });
    println!("a glowing roof adds {mirrored:?} to water and ground");
    assert!(mirrored[0] > 0.2, "the water does not mirror the roof");
    assert!(mirrored[1].abs() < 0.01, "the ground mirrors the roof");
}

#[test]
fn req_rnd_093_the_colour_of_water_passes_through_the_exposure() {
    let config = with_sun_shadows();
    let bright = require_gpu!(own(Yard::new(Ground::Water), &config));
    // Three stops are a factor of eight.
    let darker = Yard {
        ev100: 3.,
        ..Yard::new(Ground::Water)
    };
    let dark = own(darker, &config).expect("same GPU");
    println!("bright {bright:?}, dark {dark:?}");
    for (bright, dark) in bright.iter().zip(&dark) {
        assert!(near(*dark * 8., *bright, 0.05), "{bright}, then {dark}");
    }
    check_that_it_is_water(Yard::new(Ground::Water), &config);
}

#[test]
fn req_rnd_093_water_does_not_glow_in_the_dark() {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    let seen = |sun, glow| {
        let yard = Yard::new(Ground::Water);
        let mut scene = Yard { sun, glow, ..yard }.scene();
        // Without this a scene has a little light from all sides.
        no_light_from_all_sides(&mut scene);
        light(&scene, &config, 4, &PLACES)
    };
    let dark = require_gpu!(seen(0., 0.));
    let lit = seen(3., 0.).expect("same GPU");
    let mirrored = seen(0., 24.).expect("same GPU");
    println!("dark {dark:?}, lit {lit:?}, with cubes {mirrored:?}");
    assert!(lit[0].min_element() > 1e-3, "the sun lights it: {lit:?}");
    assert!(dark.iter().all(|&l| l == Vec3::ZERO), "it glows: {dark:?}");
    let is_water = mirrored[0].x > 0.2 && mirrored[1].y > 0.2;
    assert!(is_water, "no mirrored cubes: {mirrored:?}");
}

/// The light of water with this red, which a tint multiplies, in the sun.
fn light_of_water(red: f32, tint: Vec3) -> Option<Vec3> {
    let yard = Yard {
        color: Vec3::ZERO,
        ..Yard::new(Ground::Matt)
    };
    let mut scene = yard.scene();
    let water = scene
        .doc
        .spawn_plane()
        .position(0., 0.01, 0.)
        .scale(40., 1., 40.);
    let water = water.material(Material {
        roughness: 1.,
        ..matte(red, 0.3, 0.2)
    });
    let water = water.component("LevelWater", &LevelWater { ripples: 0. });
    water.component("Tint", &Tint::new(tint)).build();
    Some(light(&scene, &with_sun_shadows(), 4, &PLACES[..1])?[0])
}

// REQ-RND-172, criteria 1 and 6
#[test]
fn req_rnd_172_the_colour_of_water_ends_at_white() {
    let white = require_gpu!(light_of_water(1., Vec3::ONE));
    assert!(white.x > 2. * white.y, "the light is not red: {white}");
    for (red, tint) in [(2., Vec3::ONE), (0.5, Vec3::new(4., 1., 1.))] {
        let above = require_gpu!(light_of_water(red, tint));
        assert!(
            near(above, white, 0.005),
            "red {red}, {tint}: {above}, {white}"
        );
    }
    // The tint comes first, and then the end.
    let [half, product] = [(0.5, 1.), (2., 0.25)]
        .map(|(red, tint)| light_of_water(red, Vec3::new(tint, 1., 1.)).expect("same GPU"));
    assert!(near(product, half, 0.005), "{product}, {half}");
}
