//! REQ-RND-157. An object that is told to cast no shadow.

use serde_json::json;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::LampMapRedraw as Why;
use vibe_engine::renderer::{DirectionalLight, Material, Mesh, PointLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::models::write_gltf;

mod maps;

/// Where the cube of the tests is, and the point of the floor in the middle of its shadow.
const CUBE: Vec3 = Vec3::new(1.0, 2.0, 0.0);

/// What lights the scene: the sun alone, or a lamp alone.
#[derive(Clone, Copy, Debug)]
enum Light {
    Sun,
    Lamp,
}

impl Light {
    /// The point of the floor that is in the middle of the shadow of a thing at `place`.
    fn shadow_of(self, place: Vec3) -> Vec3 {
        let from = match self {
            Self::Sun => place - sun_light().direction,
            Self::Lamp => LAMP,
        };
        from + (place - from) * (from.y / (from.y - place.y))
    }
}

/// Where the lamp is.
const LAMP: Vec3 = Vec3::new(-0.5, 5.0, 0.0);

fn config() -> RenderConfig {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config
}

/// A floor under one light that casts shadows.
fn lit_floor(light: Light) -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 6.0, 10.0), Vec3::ZERO);
    let sun = match light {
        Light::Sun => sun_light().with_shadows(true),
        Light::Lamp => sun_light().with_intensity(0.0),
    };
    scene.sun(sun);
    if matches!(light, Light::Lamp) {
        let lamp = PointLight::new(Vec3::ONE, 14.0)
            .with_intensity(120.0)
            .with_shadows(true);
        let entity = scene.doc.spawn("Lamp").position_vec(LAMP);
        entity.component("PointLight", &lamp).build();
    }
    scene
}

/// How bright the floor is in the middle of the shadow of the cube. `mesh` is the cube, or
/// `None` for a scene without it.
fn floor_under_a_cube(light: Light, mesh: Option<Mesh>) -> Option<f32> {
    let mut scene = lit_floor(light);
    let name = match &mesh {
        Some(mesh) => &format!("{:?}", mesh.shadow),
        None => "empty",
    };
    if let Some(mesh) = mesh {
        let cube = scene.doc.spawn("Cube").position_vec(CUBE);
        let cube = cube.material(matte(0.5, 0.5, 0.5));
        cube.component("Mesh", &mesh).build();
    }
    let shot = scene.shoot(&format!("no_shadow_{light:?}_{name}"), &config(), 2)?;
    Some(shot.luma(light.shadow_of(CUBE)))
}

// REQ-RND-157, criteria 1 and 5
#[test]
fn req_rnd_157_what_casts_no_shadow_darkens_nothing_under_the_sun_or_a_lamp() {
    for light in [Light::Sun, Light::Lamp] {
        let lit = require_gpu!(floor_under_a_cube(light, None));
        let shaded = require_gpu!(floor_under_a_cube(light, Some(Mesh::cube())));
        let free = Mesh::cube().without_shadow();
        let free = require_gpu!(floor_under_a_cube(light, Some(free)));
        let only = Mesh::cube().shadow_only();
        let only = require_gpu!(floor_under_a_cube(light, Some(only)));
        let what = format!(
            "{light:?}: lit {lit}, in a shadow {shaded}, under what casts none {free}, \
             under what only casts {only}"
        );
        assert!(shaded < 0.8 * lit, "{what}");
        assert!((free - lit).abs() < 0.02 * lit, "{what}");
        // The shadow of what is not seen is that of what is seen.
        assert!((only - shaded).abs() < 0.02 * lit, "{what}");
    }
}

/// Two squares that lie flat, two metres above the floor. Each is a node of the model, and
/// the right one has `extras`.
fn two_lying_squares(name: &str, extras: serde_json::Value) -> String {
    let part = |position: usize| {
        let attributes = json!({"POSITION": position, "NORMAL": 2, "TEXCOORD_0": 3});
        json!({"primitives": [{"attributes": attributes, "indices": 4, "material": 0}]})
    };
    let material = json!({"pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 1}});
    let content = json!({
        "scenes": [{"nodes": [0]}],
        "nodes": [{"children": [1, 2]}, {"mesh": 0}, {"mesh": 1, "extras": extras}],
        "meshes": [part(0), part(1)],
        "materials": [material],
    });
    write_gltf(name, content)
}

/// How bright the floor is under the left and under the right square of a model, and then
/// how bright the picture is where the left and where the right square is, all as parts of
/// the light of the floor beside them.
fn floor_under_two_squares(name: &str, extras: serde_json::Value) -> Option<[f32; 4]> {
    let mut scene = lit_floor(Light::Sun);
    let model = scene.doc.spawn("Model").position(0.0, 2.0, 0.0);
    let model = model.rotation_degrees(-90.0, 0.0, 0.0);
    model.mesh_asset(two_lying_squares(name, extras)).build();
    let shot = scene.shoot(name, &config(), 2)?;
    let under = |x: f32| shot.luma(Light::Sun.shadow_of(Vec3::new(x, 2.0, 0.0)));
    let at = |x: f32| shot.luma(Vec3::new(x, 2.0, 0.0));
    let beside = under(4.0);
    Some([under(-1.0), under(1.0), at(-1.0), at(1.0)].map(|light| light / beside))
}

// REQ-RND-157, criterion 2
#[test]
fn req_rnd_157_a_node_of_a_model_says_what_it_does_about_shadows() {
    let said = json!({"shadow": "none"});
    let [left, right, ..] = require_gpu!(floor_under_two_squares("no_shadow_node", said));
    assert!(left < 0.8, "the left square casts: {left}");
    assert!(
        (right - 1.0).abs() < 0.02,
        "the right one does not: {right}"
    );
    // A node that only casts has its shadow, and the camera does not see it: where the square
    // is in the picture, the floor is as beside it.
    let said = json!({"shadow": "only"});
    let name = "no_shadow_node_only";
    let [left, right, seen, unseen] = require_gpu!(floor_under_two_squares(name, said));
    assert!(left < 0.8 && right < 0.8, "both cast: {left} {right}");
    assert!(
        (seen - 1.0).abs() > 0.1,
        "the left square is in the picture: {seen}"
    );
    assert!(
        (unseen - 1.0).abs() < 0.02,
        "the right one is not: {unseen}"
    );
    // Anything else is a yes.
    for (name, extras) in [
        ("yes", json!({"shadow": "casts"})),
        ("other", json!({"a": 1})),
    ] {
        let name = format!("no_shadow_{name}");
        let [left, right, ..] = require_gpu!(floor_under_two_squares(&name, extras));
        assert!(left < 0.8 && right < 0.8, "{name}: {left} {right}");
    }
}

/// A sheet over a floor, under a sun and a lamp that cast shadows.
struct Drift {
    renderer: HeadlessRenderer,
    sheet: vibe_engine::ecs::Entity,
}

impl Drift {
    fn new(mesh: Mesh) -> Option<Self> {
        let mut scene = lit_floor(Light::Lamp);
        scene.sun(DirectionalLight::new(-Vec3::Y, Vec3::ONE).with_shadows(true));
        let mut renderer = scene.renderer(&config())?;
        let place = Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::new(3.0, 1.0, 3.0));
        let sheet = (place, mesh, matte(0.2, 0.3, 0.5));
        let sheet = renderer.world_mut().spawn(sheet);
        renderer.run(3).expect("the first frames");
        Some(Self { renderer, sheet })
    }

    /// Moves the sheet a little and draws a frame. Returns how many maps of lamps were drawn
    /// again, and how many draw calls the maps of the sun took.
    fn step(&mut self) -> (u64, u64) {
        let world = self.renderer.world_mut();
        let mut place = world.get_mut::<Transform>(self.sheet).expect("the sheet");
        place.position.x += 0.01;
        self.frame()
    }

    fn frame(&mut self) -> (u64, u64) {
        self.renderer.run(1).expect("a frame");
        let counts = self.renderer.frame_counts();
        let sun = counts.sun_maps.iter().map(|map| map.draw_calls).sum();
        (counts.lamp_maps.iter().sum(), sun)
    }
}

// REQ-RND-157, criterion 4
#[test]
fn req_rnd_157_what_casts_no_shadow_and_moves_has_no_shadow_map_drawn_again() {
    let mut free = require_gpu!(Drift::new(Mesh::plane().without_shadow()));
    for frame in 0..4 {
        assert_eq!(free.step(), (0, 0), "frame {frame}");
    }
    // The same sheet with its shadow: the lamp and the sun draw it again.
    let mut casting = require_gpu!(Drift::new(Mesh::plane()));
    let (lamp, sun) = casting.step();
    assert!(lamp > 0 && sun > 0, "lamp {lamp}, sun {sun}");
    let caster = casting.renderer.frame_counts().lamp_maps[Why::Caster as usize];
    assert!(caster > 0, "a caster moved");

    // A sheet that stops casting is drawn out of the maps once, and then they are kept.
    let world = casting.renderer.world_mut();
    world.insert(casting.sheet, Mesh::plane().without_shadow());
    let (lamp, _) = casting.frame();
    assert!(lamp > 0, "the shadow has to go");
    assert_eq!(casting.frame().0, 0);
    assert_eq!(casting.step(), (0, 0));
}
