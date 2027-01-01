//! REQ-RND-172: what a reflection probe shows of tinted placements behind the camera. The view is
//! a mirror ball in the box of a probe.
use super::super::write_gltf;
use super::{dark, dark_with, put, sheet, view, EXTENSION};
use crate::common::*;
use serde_json::json;
use vibe_engine::core::Transform;
use vibe_engine::ecs::{Entity, With};
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Mesh, MeshLevels, QualityTier, ReflectionProbe, RenderConfig, Surface, Tint,
};
use vibe_engine::scene::SceneBuilderExt;

const RED: Vec3 = Vec3::new(1.0, 0.05, 0.05);
/// Frames in which a probe is drawn twice: six sides and the filtering, and once more.
const SETTLED: u32 = 22;

/// The ball and its probe, under a sun that shines along `direction`. The probe is in the middle of
/// the ball and does not see it: after a change a probe is drawn once, and mirrors that it sees
/// still show the drawing before (ADR-0095).
fn with_ball(direction: Vec3) -> TestScene {
    let mut scene = view(direction);
    scene.sphere(Vec3::ZERO, 2.4, mirror(Vec3::ONE));
    let probe = ReflectionProbe::new(20.0, 16.0, 20.0).with_border(0.5);
    let placed = scene.doc.spawn("Probe").position_vec(Vec3::ZERO);
    let _ = placed.component("ReflectionProbe", &probe).build();
    scene
}

/// The entity with a mesh at this place.
fn mesh_at(renderer: &mut HeadlessRenderer, place: Vec3) -> Entity {
    let world = renderer.world_mut();
    let mut meshes = world.query_filtered::<(Entity, &Transform), With<Mesh>>();
    let found = meshes.iter(world).find(|(_, at)| at.position == place);
    found.expect("a mesh at this place").0
}

/// The largest difference of a colour between two pictures, which hold only finite light.
fn most_apart(a: &image::Rgba32FImage, b: &image::Rgba32FImage) -> f32 {
    let light = |pixel: &image::Rgba<f32>| Vec3::from_slice(&pixel.0);
    let apart = a.pixels().zip(b.pixels()).map(|(a, b)| {
        let [a, b] = [light(a), light(b)];
        assert!(a.is_finite() && b.is_finite(), "no light: {a}, {b}");
        (a - b).abs().max_element()
    });
    apart.fold(0.0, f32::max)
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_mirror_shows_a_tint_that_goes_to_another_placement() {
    let model = write_gltf("tint_mirrored", json!({"materials":[sheet(), sheet()]}));
    let places = [Vec3::new(-2.0, 2.0, 7.0), Vec3::new(2.0, 2.0, 7.0)];
    let start = |tints: [Option<Vec3>; 2]| {
        let mut scene = with_ball(Vec3::new(0.0, -(0.75_f32.sqrt()), 0.5));
        for (place, tint) in places.into_iter().zip(tints) {
            put(&mut scene, &model, place, tint);
        }
        dark(&scene, Surface::Deferred)
    };
    let picture = |renderer: &mut HeadlessRenderer| renderer.render_hdr(SETTLED).expect("frames");
    let mut fresh = require_gpu!(start([Some(RED), None]));
    let fresh = picture(&mut fresh);

    let mut renderer = require_gpu!(start([None, Some(RED)]));
    let before = picture(&mut renderer);
    // The two entities trade their rows, so by row the tints are as before.
    let [left, right] = places.map(|place| mesh_at(&mut renderer, place));
    renderer.world_mut().remove::<Tint>(right);
    renderer.world_mut().insert(left, Tint::new(RED));
    let after = picture(&mut renderer);

    let (old, new) = (most_apart(&before, &fresh), most_apart(&after, &fresh));
    assert!(old > 0.1, "the mirror does not show the sheets: {old}");
    assert!(
        new < 0.1 * old,
        "the mirror shows the old tints: {new}, before {old}"
    );
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_mirror_shows_another_tint_of_a_coarser_level() {
    // Only the coarser level has green, and bounced light meets only the finest.
    let square = |green: f32| {
        let mut square = sheet();
        square["pbrMetallicRoughness"]["baseColorFactor"] = json!([0.5, green, 0.5, 1]);
        square
    };
    let mesh = |material: u32| {
        let half = |at: u32| {
            json!({"attributes":{"POSITION":at,"NORMAL":2,"TEXCOORD_0":3},
                "indices":4,"material":material})
        };
        json!({"primitives":[half(0),half(1)]})
    };
    let model = write_gltf(
        "tint_levels_mirrored",
        json!({"scenes":[{"nodes":[0,1]}],
            "nodes":[{"mesh":0,"name":"Leaf_LOD0"},{"mesh":1,"name":"Leaf_LOD1"}],
            "meshes":[mesh(0),mesh(1)],"materials":[square(0.0),square(0.5)]}),
    );
    let place = Vec3::new(0.0, 2.0, 7.0);
    // Both are tints, so that nothing but the green of the coarser level tells them apart.
    let [green, no_green] = [0.95, 0.05].map(|green| Vec3::new(1.0, green, 1.0));
    let start = |tint| {
        let mut scene = with_ball(Vec3::new(0.0, -(0.75_f32.sqrt()), 0.5));
        put(&mut scene, &model, place, Some(tint));
        let config = RenderConfig {
            surface: Surface::Deferred,
            mesh_levels: MeshLevels::of(QualityTier::High).at_once(),
            ..Default::default()
        };
        dark_with(&scene, config)
    };
    let picture = |renderer: &mut HeadlessRenderer| renderer.render_hdr(SETTLED).expect("frames");
    let mut fresh = require_gpu!(start(no_green));
    let fresh = picture(&mut fresh);
    let mut renderer = require_gpu!(start(green));
    let before = picture(&mut renderer);
    let leaf = mesh_at(&mut renderer, place);
    renderer.world_mut().insert(leaf, Tint::new(no_green));
    let after = picture(&mut renderer);

    let (old, new) = (most_apart(&before, &fresh), most_apart(&after, &fresh));
    assert!(
        old > 0.1,
        "the mirror does not show the coarser level: {old}"
    );
    assert!(
        new < 0.1 * old,
        "the mirror shows the old tint: {new}, before {old}"
    );
}

// REQ-RND-172, criteria 2 and 6
#[test]
fn req_rnd_172_a_mirror_shows_another_tint_of_passing_light() {
    let mut leaf = sheet();
    leaf["pbrMetallicRoughness"]["baseColorFactor"] = json!([0, 0, 0, 1]);
    leaf["extensions"][EXTENSION] = json!({ "diffuseTransmissionFactor": 0.8 });
    let model = write_gltf(
        "tint_leaf_mirrored",
        json!({"extensionsUsed":[EXTENSION],"materials":[leaf, leaf]}),
    );
    let place = Vec3::new(0.0, 2.0, 7.0);
    let mut scene = with_ball(Vec3::NEG_Z);
    put(&mut scene, &model, place, Some(Vec3::ONE));
    let mut renderer = require_gpu!(dark(&scene, Surface::Deferred));
    let bright = renderer.render_hdr(SETTLED).expect("frames");
    let leaf = mesh_at(&mut renderer, place);
    renderer
        .world_mut()
        .insert(leaf, Tint::new(Vec3::splat(0.05)));
    let dim = renderer.render_hdr(SETTLED).expect("frames");
    let change = most_apart(&bright, &dim);
    assert!(
        change > 0.3,
        "the mirror keeps the light of the leaf: {change}"
    );
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_white_tint_draws_no_probe_again() {
    let places = [Vec3::new(-2.0, 2.0, 7.0), Vec3::new(2.0, 2.0, 7.0)];
    for tinted in places {
        let mut scene = with_ball(Vec3::NEG_Z);
        for (place, red) in places.into_iter().zip([0.8, 0.2]) {
            scene.cube(place, Vec3::ONE, matte(red, 0.5, 0.5));
        }
        let mut renderer = require_gpu!(dark(&scene, Surface::Deferred));
        renderer.run(2 * SETTLED).expect("frames");
        let settled = renderer.frame_counts().draw_calls;
        let cube = mesh_at(&mut renderer, tinted);
        renderer.world_mut().insert(cube, Tint::default());
        for frame in 0..SETTLED {
            renderer.run(1).expect("a frame");
            let draws = renderer.frame_counts().draw_calls;
            assert_eq!(draws, settled, "the cube at {tinted}, frame {frame}");
        }
    }
}
