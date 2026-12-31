//! Models with levels of detail, as a game draws them (REQ-RND-155).
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

#[path = "mesh_levels/beside.rs"]
mod beside;
#[path = "mesh_levels/changing.rs"]
mod changing;
#[path = "mesh_levels/empty.rs"]
mod empty;
#[path = "mesh_levels/finest.rs"]
mod finest;
mod gpu_driver;
#[path = "mesh_levels/mirrored.rs"]
mod mirrored;

use image::RgbaImage;
use vibe_engine::assets::{
    AlphaMode, AssetNames, Assets, MeshInModel, MeshPart, Model, ModelMaterial, ModelNode,
};
use vibe_engine::core::Transform;
use vibe_engine::math::{Mat4, Quat, Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::mesh::PrimitiveType;
use vibe_engine::renderer::work::{FrameCounts, ViewCounts};
use vibe_engine::renderer::{
    DirectionalLight, Material, Mesh, MeshData, MeshLevelSettings, MeshLevels, QualityTier,
    ReflectionProbe, RenderConfig, Smoothing, SunShadows, Surface, Transparent,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const SIZE: u32 = 96;
const MODEL: &str = "made/ball.gltf";
/// The camera sees 60° from top to bottom, so a ball of 1 m has this size at 1 m.
const FOCAL: f32 = 1.732_050_8;
const RED: [f32; 3] = [1.0, 0.0, 0.0];
const GREEN: [f32; 3] = [0.0, 1.0, 0.0];

/// A ball of 1 m that sends out light of a colour.
struct Level {
    subdivisions: u32,
    light: [f32; 3],
}

fn level(subdivisions: u32, light: [f32; 3]) -> Level {
    Level {
        subdivisions,
        light,
    }
}

fn ball(subdivisions: u32) -> MeshData {
    MeshData::from_primitive(&PrimitiveType::Sphere { subdivisions })
}

fn triangles(subdivisions: u32) -> u64 {
    ball(subdivisions).indices.len() as u64 / 3
}

/// A model with a node for each level.
fn model(levels: &[Level], sizes: &[f32]) -> Model {
    let mut model = Model {
        level_sizes: sizes.to_vec(),
        ..Model::default()
    };
    for (number, level) in levels.iter().enumerate() {
        let data = ball(level.subdivisions);
        let radius = Vec3::from(data.vertices[0].position).length();
        let positions = data.vertices.iter();
        let positions = positions.map(|v| (Vec3::from(v.position) / radius).to_array());
        model.meshes.push(MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: positions.collect(),
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: Some(data.indices.clone()),
                material_index: Some(number),
            }],
        });
        model.materials.push(ModelMaterial {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: level.light,
            ..Default::default()
        });
        model.nodes.push(ModelNode {
            name: Some(format!("ball_LOD{number}")),
            ..ModelNode::of_mesh(number, Mat4::IDENTITY.to_cols_array_2d())
        });
    }
    model
}

fn at_once(nearer: f32) -> MeshLevels {
    MeshLevels::BySize(MeshLevelSettings {
        nearer,
        change_seconds: 0.0,
    })
}

fn config(levels: MeshLevels) -> RenderConfig {
    RenderConfig {
        mesh_levels: levels,
        ..RenderConfig::default()
    }
}

/// A camera at the origin that looks along -Z at balls of the model at these places.
fn scene(model: Model, places: &[Vec3], config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut doc = SceneDocument::new("levels of detail");
    doc.spawn("Camera").camera_perspective(60.0).build();
    let down = Vec3::new(0.2, -1.0, 0.1).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    with_balls(doc, model, places, config)
}

/// A scene with balls of the model at these places.
fn with_balls(
    doc: SceneDocument,
    model: Model,
    places: &[Vec3],
    config: &RenderConfig,
) -> Option<HeadlessRenderer> {
    let mut renderer = gpu_driver::open(|| HeadlessRenderer::new(doc, config.clone(), SIZE, SIZE))?;
    let world = renderer.world_mut();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(MODEL).id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    world.insert_resource(names);
    world.insert_resource(models);
    for place in places {
        world.spawn((Transform::from_position(*place), Mesh::asset(MODEL)));
    }
    Some(renderer)
}

fn frame(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame");
    renderer.frame_counts()
}

fn picture(renderer: &mut HeadlessRenderer) -> RgbaImage {
    renderer.render(1).expect("a picture")
}

/// Puts the camera so that a ball at the origin has a size on the picture.
fn show_at(renderer: &mut HeadlessRenderer, size: f32) {
    renderer.move_camera(Vec3::Z * (FOCAL / size), Quat::IDENTITY);
}

/// How many pixels are red, and how many green.
fn colours(picture: &RgbaImage) -> [usize; 2] {
    let count = |a: usize, b: usize| {
        let pixels = picture.pixels();
        pixels.filter(|p| p[a] > 100 && p[a] / 2 > p[b]).count()
    };
    [count(0, 1), count(1, 0)]
}

// REQ-RND-155, criteria 3, 4 and 7
#[test]
fn req_rnd_155_the_size_on_the_screen_chooses_the_level() {
    let levels = [level(32, RED), level(16, RED), level(8, RED)];
    let model = model(&levels, &[0.5, 0.25, 0.1]);
    let Some(mut renderer) = scene(model, &[Vec3::ZERO], &config(at_once(1.0))) else {
        return;
    };
    let mut drawn = |size: f32| {
        show_at(&mut renderer, size);
        frame(&mut renderer).camera
    };
    let expected = [32, 16, 8].map(|subdivisions| ViewCounts {
        draw_calls: 1,
        triangles: triangles(subdivisions),
    });
    assert_eq!(drawn(0.6), expected[0]);
    assert_eq!(drawn(0.45), expected[1]);
    // It comes back above 15 % more, and not before.
    assert_eq!(drawn(0.55), expected[1]);
    assert_eq!(drawn(0.6), expected[0]);
    assert_eq!(drawn(0.2), expected[2]);
    // Below the last size nothing is drawn.
    assert_eq!(drawn(0.09), ViewCounts::default());
    renderer.set_config(config(at_once(2.0)));
    show_at(&mut renderer, 0.9);
    assert_eq!(frame(&mut renderer).camera, expected[1]);
}

// REQ-RND-155, criterion 8
#[test]
fn req_rnd_155_things_in_the_same_level_are_drawn_together() {
    let levels = [level(32, RED), level(16, RED)];
    let row = |far: f32| [-1.0, 0.0, 1.0].map(|x| Vec3::new(x * far / 4.0, 0.0, -far));
    let places = [row(2.5), row(12.0)].concat();
    let config = config(at_once(1.0));
    let Some(mut renderer) = scene(model(&levels, &[0.5]), &places, &config) else {
        return;
    };
    let camera = frame(&mut renderer).camera;
    assert_eq!(camera.draw_calls, 2);
    assert_eq!(camera.triangles, 3 * (triangles(32) + triangles(16)));
}

// REQ-RND-155, criterion 7
#[test]
fn req_rnd_155_off_draws_the_finest_as_a_model_without_levels() {
    let levels = [level(32, RED), level(8, GREEN)];
    let mut plain = model(&levels[..1], &[]);
    plain.nodes[0].name = None;
    let place = [Vec3::NEG_Z * 20.0];
    let mut pictures = Vec::new();
    for (model, mesh_levels) in [
        (model(&levels, &[0.5]), MeshLevels::Finest),
        (plain.clone(), MeshLevels::Finest),
        (plain, MeshLevels::of(QualityTier::High)),
    ] {
        let Some(mut renderer) = scene(model, &place, &config(mesh_levels)) else {
            return;
        };
        assert_eq!(frame(&mut renderer).camera.triangles, triangles(32));
        pictures.push(picture(&mut renderer));
    }
    assert!(colours(&pictures[0])[0] > 0);
    assert!(pictures[0] == pictures[1] && pictures[1] == pictures[2]);
}

// REQ-RND-155, criterion 5
#[test]
fn req_rnd_155_one_level_gives_way_to_the_next_without_a_hole() {
    let change = MeshLevels::BySize(MeshLevelSettings {
        nearer: 1.0,
        change_seconds: 0.5,
    });
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            ..config(change)
        };
        // Two levels of the same shape: no pixel may show that one leaves.
        let same = [level(16, RED), level(16, RED)];
        let Some(mut renderer) = scene(model(&same, &[0.5]), &[Vec3::ZERO], &config) else {
            return;
        };
        renderer.set_frame_seconds(0.1);
        show_at(&mut renderer, 0.55);
        frame(&mut renderer);
        show_at(&mut renderer, 0.45);
        frame(&mut renderer);
        frame(&mut renderer);
        let during = picture(&mut renderer);
        assert_eq!(renderer.frame_counts().camera.draw_calls, 2);
        renderer.run(6).expect("frames");
        let after = picture(&mut renderer);
        assert_eq!(renderer.frame_counts().camera.draw_calls, 1);
        assert!(colours(&after)[0] > 500);
        assert!(during == after, "{surface:?}: the change is seen");

        // Two colours: the new one gets more pixels from frame to frame.
        let two = [level(16, RED), level(16, GREEN)];
        let mut renderer = scene(model(&two, &[0.5]), &[Vec3::ZERO], &config).expect("a GPU");
        renderer.set_frame_seconds(0.1);
        show_at(&mut renderer, 0.55);
        frame(&mut renderer);
        show_at(&mut renderer, 0.45);
        let shares: Vec<f32> = (0..7)
            .map(|_| {
                let [red, green] = colours(&picture(&mut renderer));
                green as f32 / (red + green) as f32
            })
            .collect();
        for (share, expected) in shares.iter().zip([0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0]) {
            assert!((share - expected).abs() < 0.05, "{surface:?}: {shares:?}");
        }
    }
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_shadow_map_chooses_for_itself_and_is_kept() {
    let levels = [level(32, RED), level(16, RED), level(8, RED)];
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(at_once(1.0))
    };
    let places = [Vec3::ZERO];
    let Some(mut renderer) = scene(model(&levels, &[0.5, 0.05]), &places, &config) else {
        return;
    };
    show_at(&mut renderer, 0.51);
    let first = frame(&mut renderer);
    assert_eq!(first.camera.triangles, triangles(32));
    let maps = first.sun_maps.iter().map(|map| map.triangles);
    let maps: Vec<u64> = maps.filter(|triangles| *triangles > 0).collect();
    assert!(!maps.is_empty(), "{first:?}");
    let coarser = [triangles(16), triangles(8)];
    assert!(maps.iter().all(|map| coarser.contains(map)), "{maps:?}");
    // The camera sees another level a small step away, and no map is drawn again.
    show_at(&mut renderer, 0.49);
    let second = frame(&mut renderer);
    assert_eq!(second.camera.triangles, triangles(16));
    assert!(second.sun_maps.iter().all(|map| map.draw_calls == 0));
}

/// Adds a box of a material with this middle and size.
fn add_box(renderer: &mut HeadlessRenderer, middle: Vec3, size: Vec3, material: Material) {
    let place = Transform::from_position(middle).with_scale(size);
    renderer.world_mut().spawn((place, Mesh::cube(), material));
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_reflection_probe_keeps_no_trace_of_a_change() {
    let config = config(MeshLevels::BySize(MeshLevelSettings {
        nearer: 1.0,
        change_seconds: 1.0,
    }));
    let mut only_near = model(&[level(16, RED), level(16, RED)], &[0.45]);
    only_near.nodes[1].mesh = None;
    // The probe is beside the ball and sees its finest level. The mirror behind both shows it.
    let picture_after = |starts_near: bool| {
        let ball = [Vec3::new(-1.0, 0.0, -2.0)];
        let mut renderer = scene(only_near.clone(), &ball, &config)?;
        let mirror = Material {
            base_color: Vec4::ONE,
            metallic: 1.0,
            roughness: 0.0,
            ..Default::default()
        };
        let (middle, size) = (Vec3::new(0.0, 0.0, -5.0), Vec3::new(8.0, 8.0, 0.2));
        add_box(&mut renderer, middle, size, mirror);
        let probe = (
            Transform::from_xyz(0.5, 0.0, -2.0),
            ReflectionProbe::default(),
        );
        renderer.world_mut().spawn(probe);
        renderer.set_frame_seconds(0.02);
        let far = Vec3::new(0.0, 0.0, 2.5);
        let near = if starts_near { Vec3::Z * 1.0 } else { far };
        renderer.move_camera(near, Quat::IDENTITY);
        frame(&mut renderer);
        renderer.move_camera(far, Quat::IDENTITY);
        renderer.run(90).expect("frames");
        Some(picture(&mut renderer))
    };
    let Some(changed) = picture_after(true) else {
        return;
    };
    let still = picture_after(false).expect("a GPU");
    assert!(colours(&still)[0] > 40, "{:?}", colours(&still));
    let differ = changed.pixels().zip(still.pixels());
    let differ = differ.filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8));
    assert_eq!(differ.count(), 0);
}

// REQ-RND-155, criterion 7
#[test]
fn req_rnd_155_a_coarse_level_elsewhere_moves_no_shadow() {
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(MeshLevels::Finest)
    };
    // A ball of 40 m, farther away than the shadow maps reach without more. The coarse level
    // would be right before the camera.
    let large = Mat4::from_scale(Vec3::splat(40.0));
    let before_the_camera = Vec3::new(0.0, 240.0, 895.0);
    let mut two = model(&[level(16, RED), level(16, RED)], &[0.5]);
    two.nodes[0].transform = large.to_cols_array_2d();
    two.nodes[1].transform = Mat4::from_translation(before_the_camera).to_cols_array_2d();
    let mut one = model(&[level(16, RED)], &[]);
    one.nodes[0].transform = large.to_cols_array_2d();
    let mut pictures = Vec::new();
    for model in [two, one] {
        let place = [Vec3::new(0.0, 60.0, -900.0)];
        let Some(mut renderer) = scene(model, &place, &config) else {
            return;
        };
        let (middle, size) = (Vec3::new(0.0, -20.0, -900.0), Vec3::new(400.0, 1.0, 400.0));
        add_box(&mut renderer, middle, size, Material::default());
        renderer.move_camera(Vec3::new(0.0, 300.0, 0.0), Quat::from_rotation_x(-0.3));
        pictures.push(picture(&mut renderer));
        let maps = renderer.frame_counts().sun_maps;
        assert!(maps.iter().any(|map| map.draw_calls > 0), "{maps:?}");
    }
    assert!(pictures[0] == pictures[1]);
}

// REQ-RND-155, criterion 8
#[test]
fn req_rnd_155_the_counts_have_what_the_frame_draws() {
    let mut model = model(&[level(16, RED)], &[]);
    model.materials[0].alpha_mode = AlphaMode::Blend;
    model.materials[0].base_color[3] = 0.5;
    for (transparent, expected) in [(Transparent::SortedBlended, 1), (Transparent::None, 0)] {
        let config = RenderConfig {
            transparent,
            ..RenderConfig::default()
        };
        let Some(mut renderer) = scene(model.clone(), &[Vec3::NEG_Z * 4.0], &config) else {
            return;
        };
        assert_eq!(frame(&mut renderer).camera.draw_calls, expected);
    }
}

// REQ-RND-155, criterion 5
#[test]
fn req_rnd_155_what_moves_while_it_changes_has_its_own_motion() {
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..config(MeshLevels::BySize(MeshLevelSettings {
            nearer: 1.0,
            change_seconds: 0.4,
        }))
    };
    // A ball that rests in the finest level, and one that goes away and changes. They are drawn
    // together, and which of them is the first must not matter.
    let (rests, goes) = (Vec3::new(-1.6, 0.0, -3.0), Vec3::new(1.0, 0.0, -3.9));
    let mut pictures = Vec::new();
    for places in [[rests, goes], [goes, rests]] {
        let mut small = model(&[level(16, RED), level(16, RED)], &[0.42]);
        small.nodes[1].transform = Mat4::from_scale(Vec3::splat(0.5)).to_cols_array_2d();
        let Some(mut renderer) = scene(small, &[], &config) else {
            return;
        };
        let balls = places.map(|place| {
            let ball = (Transform::from_position(place), Mesh::asset(MODEL));
            (place, renderer.world_mut().spawn(ball))
        });
        let (_, moved) = balls
            .into_iter()
            .find(|(place, _)| *place == goes)
            .expect("a ball");
        for x in -4..=4 {
            let middle = Vec3::new(x as f32, 0.0, -7.0);
            add_box(
                &mut renderer,
                middle,
                Vec3::new(0.3, 9.0, 0.1),
                Material::default(),
            );
        }
        renderer.set_frame_seconds(0.05);
        frame(&mut renderer);
        for step in 1..=6 {
            let world = renderer.world_mut();
            let place = world.get_mut::<Transform>(moved);
            place.expect("a place").position = goes + Vec3::new(0.15, 0.0, -0.1) * step as f32;
            frame(&mut renderer);
        }
        pictures.push(picture(&mut renderer));
    }
    assert!(pictures[0] == pictures[1]);
}
