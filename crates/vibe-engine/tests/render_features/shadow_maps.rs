//! Which shadow maps of the sun a frame draws (REQ-RND-018), read from its counters.
//!
//! The camera looks away from all objects, so every object that a frame draws is drawn into
//! a shadow map. Each map has another number of cubes in its area, which makes the number of
//! triangles tell which maps were drawn.

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    DebugSettings, DirectionalLight, Mesh, MeshData, MeshSource, PrimitiveType, QualityTier,
    RenderConfig, SunShadows,
};

/// The camera, which the maps are around. It looks along -Z, and the objects are at +Z.
const EYE: Vec3 = Vec3::new(0.0, 2.0, 0.0);
/// The sphere of `mesh_sphere`.
const SPHERE: PrimitiveType = PrimitiveType::Sphere { subdivisions: 16 };
/// More frames than an object has to stand still for until it counts as one that does.
const SETTLED: u32 = 31;

/// The sky is a dark one that does not follow the sun (REQ-RND-048), so that turning the sun
/// draws the shadow maps and not the maps of the sky, and the shadows are dark.
fn config_with(cascades: CsmConfig) -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::Cascades(cascades),
        debug: DebugSettings {
            uniform_sky: Some(0.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn config() -> RenderConfig {
    config_with(QualityTier::High.csm_config())
}

/// A place that the maps from `map` on contain, and the smaller ones do not.
fn place(map: usize) -> Vec3 {
    let reaches = QualityTier::High.csm_config().reaches();
    assert_eq!(reaches.len(), 4, "the test needs four maps");
    let inner: f32 = if map == 0 { 0.0 } else { reaches[map - 1] };
    Vec3::new(0.0, 0.0, inner.midpoint(reaches[map]))
}

/// A sun from almost straight above, and cubes: 1, 2, 4 and 8 in the areas of the four maps.
/// The areas contain each other. A sphere is at `sphere`.
fn scene(sphere: Vec3, casts_shadows: bool) -> TestScene {
    let mut scene = TestScene::new(EYE, EYE - Vec3::Z);
    let down = Vec3::new(0.001, -1.0, 0.0).normalize();
    let mut sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(casts_shadows);
    // Its shadows reach as far as the settings say.
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    // The sphere comes first and the cube near the camera last: when an entity is removed,
    // the last one takes its place in the world.
    scene.sphere(sphere, 1.0, matte(0.5, 0.5, 0.5));
    for (map, count) in [(3, 4), (2, 2), (1, 1), (0, 1)] {
        for i in 0..count {
            let beside = Vec3::X * (2.0 + 1.5 * i as f32);
            scene.cube(place(map) + beside, Vec3::ONE, matte(0.5, 0.5, 0.5));
        }
    }
    scene
}

fn triangles(primitive: &PrimitiveType) -> u64 {
    MeshData::from_primitive(primitive).indices.len() as u64 / 3
}

/// What a frame drew into the shadow maps.
#[derive(Debug, PartialEq)]
struct Drawn {
    /// The maps whose still objects were drawn.
    still: Vec<usize>,
    /// The number of maps that the sphere was drawn into.
    sphere: u64,
}

impl Drawn {
    fn new(still: impl IntoIterator<Item = usize>, sphere: u64) -> Self {
        Self {
            still: still.into_iter().collect(),
            sphere,
        }
    }

    fn nothing() -> Self {
        Self::new([], 0)
    }
}

fn sphere_of(renderer: &mut HeadlessRenderer) -> Entity {
    let world = renderer.world_mut();
    let mut meshes = world.query::<(Entity, &Mesh)>();
    let is_sphere = |mesh: &Mesh| {
        matches!(
            mesh.source,
            MeshSource::Primitive(PrimitiveType::Sphere { .. })
        )
    };
    let sphere = meshes.iter(world).find(|(_, mesh)| is_sphere(mesh));
    sphere.expect("there is a sphere").0
}

/// A renderer, and what its frames draw without shadow maps.
struct Maps {
    renderer: HeadlessRenderer,
    /// What the first frame draws without shadow maps: the maps of the sky as well.
    without_first: FrameCounts,
    without: FrameCounts,
    /// Whether a frame was drawn.
    started: bool,
    /// The shape of the sphere.
    sphere: PrimitiveType,
}

impl Maps {
    fn new(sphere: Vec3, config: &RenderConfig) -> Option<Self> {
        Self::of(Transform::from_position(sphere), config)
    }

    /// The same with a sphere that is stretched.
    fn of(sphere: Transform, config: &RenderConfig) -> Option<Self> {
        let start = |casts_shadows| {
            let mut renderer = scene(sphere.position, casts_shadows).renderer(config)?;
            let entity = sphere_of(&mut renderer);
            renderer.world_mut().insert(entity, sphere);
            Some(renderer)
        };
        let mut without = start(false)?;
        without.run(1).expect("frames should render");
        let without_first = without.frame_counts();
        without.run(1).expect("frames should render");
        Some(Self {
            renderer: start(true).expect("there is a GPU"),
            without_first,
            without: without.frame_counts(),
            started: false,
            sphere: SPHERE,
        })
    }

    /// Draws one frame and says what it drew into the maps.
    fn frame(&mut self) -> Drawn {
        self.renderer.run(1).expect("a frame should render");
        let counts = self.renderer.frame_counts();
        let cube = triangles(&PrimitiveType::Cube);
        let sphere = triangles(&self.sphere);
        assert!(15 * cube < sphere, "the cubes and the sphere are mixed up");
        let without = if self.started {
            &self.without
        } else {
            &self.without_first
        };
        self.started = true;
        let drawn = counts.triangles - without.triangles;
        if drawn == 0 {
            assert_eq!(counts.draw_calls, without.draw_calls);
        }
        let (spheres, cubes) = (drawn / sphere, drawn % sphere / cube);
        let still = (0..4).filter(|map| cubes >> map & 1 == 1);
        Drawn::new(still, spheres)
    }

    /// Draws frames until every object counts as still.
    fn settle(&mut self) {
        self.renderer.run(SETTLED).expect("frames should render");
        self.started = true;
    }

    fn sphere(&mut self) -> Entity {
        sphere_of(&mut self.renderer)
    }

    fn move_sphere(&mut self, place: Vec3) {
        let sphere = self.sphere();
        let mut transform = self.renderer.world_mut().get_mut::<Transform>(sphere);
        transform.as_mut().expect("it has a place").position = place;
    }

    fn turn_sun(&mut self, direction: Vec3) {
        let world = self.renderer.world_mut();
        for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
            sun.direction = direction.normalize();
        }
    }
}

// REQ-RND-018, criterion 1
#[test]
fn req_rnd_018_a_still_scene_draws_no_map_after_the_first_frame() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    assert_eq!(maps.frame().still, [0, 1, 2, 3], "the first frame");
    for frame in 2..5 {
        assert_eq!(maps.frame(), Drawn::nothing(), "frame {frame}");
    }
}

// REQ-RND-018, criterion 1
#[test]
fn req_rnd_018_an_object_that_has_stopped_draws_no_map() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    maps.frame();
    for (x, still) in [(1.0, vec![2, 3]), (2.0, vec![])] {
        maps.move_sphere(place(2) + Vec3::X * x);
        assert_eq!(maps.frame(), Drawn::new(still, 2), "it moves to {x}");
    }
    for frame in 1..=SETTLED + 5 {
        assert_eq!(maps.frame(), Drawn::nothing(), "{frame} after it stopped");
    }
    // The maps of the still objects never had it at this place, and are drawn once.
    maps.move_sphere(place(2));
    assert_eq!(maps.frame(), Drawn::new([2, 3], 2), "it moves again");
    assert_eq!(maps.frame(), Drawn::nothing(), "and stops again");
}

// REQ-RND-018, criterion 2
#[test]
fn req_rnd_018_an_object_that_moves_draws_only_the_maps_of_its_places() {
    // From the area of the third map to that of the last one, and back.
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    maps.frame();
    maps.move_sphere(place(3));
    assert_eq!(maps.frame(), Drawn::new([2, 3], 1), "away");
    maps.settle();
    assert_eq!(maps.frame(), Drawn::nothing(), "it stands still again");
    maps.move_sphere(place(2));
    assert_eq!(maps.frame(), Drawn::new([3], 2), "back");
    // While it goes on, the still objects of the maps stay as they are.
    maps.move_sphere(place(2) + Vec3::X);
    assert_eq!(maps.frame(), Drawn::new([], 2), "further");
}

// REQ-RND-018, criterion 2
#[test]
fn req_rnd_018_an_object_that_appears_or_vanishes_draws_only_the_maps_of_its_place() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    maps.frame();
    let sphere = maps.sphere();
    let world = maps.renderer.world_mut();
    let material = world.get::<vibe_engine::renderer::Material>(sphere);
    let material = material.expect("it has a material").clone();
    world.despawn(sphere);
    assert_eq!(maps.frame(), Drawn::new([2, 3], 0), "it vanishes");
    assert_eq!(maps.frame(), Drawn::nothing(), "after it vanished");

    let parts = (
        Transform::from_position(place(2)),
        Mesh::primitive(SPHERE),
        material,
    );
    maps.renderer.world_mut().spawn(parts);
    assert_eq!(maps.frame(), Drawn::new([2, 3], 2), "it appears");
    assert_eq!(maps.frame(), Drawn::nothing(), "after it appeared");
}

// REQ-RND-018, criterion 2
#[test]
fn req_rnd_018_an_object_with_another_mesh_draws_only_the_maps_of_its_place() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    maps.frame();
    let sphere = maps.sphere();
    maps.sphere = PrimitiveType::Sphere { subdivisions: 12 };
    assert_ne!(triangles(&maps.sphere), triangles(&SPHERE));
    let other = Mesh::primitive(maps.sphere.clone());
    let world = maps.renderer.world_mut();
    *world.get_mut::<Mesh>(sphere).expect("it has a mesh") = other;
    assert_eq!(maps.frame(), Drawn::new([2, 3], 2));
    assert_eq!(maps.frame(), Drawn::nothing());
}

// REQ-RND-018, criterion 3
#[test]
fn req_rnd_018_a_light_that_turns_draws_all_maps() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    maps.frame();
    maps.turn_sun(Vec3::new(0.02, -1.0, 0.0));
    assert_eq!(maps.frame(), Drawn::new(0..4, 2));
    assert_eq!(maps.frame(), Drawn::nothing());
}

// REQ-RND-018, criterion 5
#[test]
fn req_rnd_018_a_map_draws_the_objects_of_its_area_and_those_towards_the_light() {
    // Beside the area of the first two maps, and far above the area of all of them. Each map
    // draws the cubes of its own area only, or `Drawn` would be another one.
    for (sphere, count) in [(place(2), 2), (place(0) + Vec3::Y * 90.0, 4)] {
        let mut maps = require_gpu!(Maps::new(sphere, &config()));
        assert_eq!(maps.frame(), Drawn::new(0..4, count), "{sphere}");
    }
}

// REQ-RND-018, criterion 5. The ball around a wide thing reaches much further than the thing.
#[test]
fn req_rnd_018_a_wide_object_is_drawn_into_the_maps_that_it_reaches() {
    let middle = place(2);
    // Both begin in the area of the third map. The first lies across, beside the areas of the
    // two smaller maps, and the second goes through them until 5 m before the camera.
    let (across, along) = (Vec3::new(400.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0));
    let along = along.with_z(2.0 * (middle.z - 5.0));
    for (size, count) in [(across, 2), (along, 4)] {
        let sphere = Transform::from_position(middle).with_scale(size);
        let mut maps = require_gpu!(Maps::of(sphere, &config()));
        assert_eq!(maps.frame(), Drawn::new(0..4, count), "{size} m");
    }
}

/// Goes through the rules of the criteria 1, 2, 3 and 5. The sphere is in the area of the
/// third map before and after it.
fn check_rules(maps: &mut Maps, when: &str) {
    maps.settle();
    assert_eq!(maps.frame(), Drawn::nothing(), "{when}: nothing changes");
    maps.move_sphere(place(3));
    assert_eq!(maps.frame(), Drawn::new([2, 3], 1), "{when}: it moves");
    maps.move_sphere(place(2));
    maps.settle();
    assert_eq!(maps.frame(), Drawn::nothing(), "{when}: it stands still");
    maps.turn_sun(Vec3::new(0.02, -1.0, 0.0));
    assert_eq!(maps.frame(), Drawn::new(0..4, 2), "{when}: the light turns");
    maps.turn_sun(Vec3::new(0.001, -1.0, 0.0));
    assert_eq!(maps.frame(), Drawn::new(0..4, 2), "{when}: it turns back");
}

// REQ-RND-018, criterion 7
#[test]
fn req_rnd_018_new_settings_and_a_new_size_of_the_window_change_no_rule() {
    let mut maps = require_gpu!(Maps::new(place(2), &config()));
    check_rules(&mut maps, "at first");
    maps.renderer.set_config(config_with(CsmConfig {
        cascade_resolution: 1024,
        pcf_kernel_size: 5,
        blend_enabled: false,
        ..QualityTier::High.csm_config()
    }));
    check_rules(&mut maps, "with other settings");
    maps.renderer.resize(WIDTH / 2, HEIGHT);
    check_rules(&mut maps, "in a window of another size");
}

// REQ-RND-018, criterion 5
#[test]
fn req_rnd_018_a_tower_that_begins_in_the_map_and_ends_far_above_it_throws_its_shadow() {
    // The sun comes from the left, and the shadow of the top falls 100 m to the right.
    let mut scene = TestScene::with_floor(Vec3::new(100.0, 8.0, 16.0), Vec3::X * 100.0);
    let down = Vec3::new(0.25, -1.0, 0.0).normalize();
    let mut sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
    sun.shadow_distance = f32::MAX;
    scene.sun(sun);
    scene.cube(
        Vec3::ZERO,
        Vec3::new(400.0, 0.1, 400.0),
        matte(0.5, 0.5, 0.5),
    );
    let tower = Vec3::new(3.0, 440.0, 3.0);
    scene.cube(Vec3::Y * tower.y / 2.0, tower, matte(0.5, 0.5, 0.5));
    let shot = require_gpu!(scene.shoot("shadow_of_a_tower", &config(), 1));
    let place = Vec3::new(100.0, 0.05, 0.0);
    let (shadow, open) = (shot.luma(place), shot.luma(place + Vec3::Z * 5.0));
    assert!(shadow < open - 0.1, "{shadow}, and {open} beside");
}

// REQ-RND-018, criterion 5
#[test]
fn req_rnd_018_a_beam_that_ends_in_the_map_throws_its_shadow_there() {
    // Its middle is 201 m away, in the area of the last map only.
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true));
    let (middle, size) = (Vec3::new(201.0, 20.0, 0.0), Vec3::new(400.0, 1.0, 3.0));
    scene.cube(middle, size, matte(0.5, 0.5, 0.5));
    let shot = require_gpu!(scene.shoot("shadow_of_a_beam", &config(), 1));
    let (shadow, open) = (shot.luma(Vec3::X * 3.0), shot.luma(Vec3::X * -2.0));
    assert!(shadow < open - 0.1, "{shadow}, and {open} beside");
}

// REQ-RND-018, criterion 5. The counters say that an object is drawn, and this says that it
// is not cut off. The depth of a map begins 100 m above its area.
#[test]
fn req_rnd_018_an_object_high_above_the_ground_throws_its_shadow() {
    for height in [20.0, 90.0, 150.0, 2000.0] {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true));
        let place = Vec3::Y * height;
        scene.cube(place, Vec3::splat(3.0), matte(0.5, 0.5, 0.5));
        let name = format!("shadow_from_{height}_m");
        let shot = require_gpu!(scene.shoot(&name, &config(), 1));
        let (shadow, open) = (shot.luma(Vec3::ZERO), shot.luma(Vec3::X * 5.0));
        assert!(
            shadow < open - 0.1,
            "{height} m: {shadow}, and {open} beside"
        );
    }
}
