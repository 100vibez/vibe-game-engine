//! Camera orientation, transforms and mesh types.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::RenderPipelineConfig;
use vibe_engine::scene::SceneBuilderExt;

const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);

fn is_red(color: Vec3) -> bool {
    color.x > 0.4 && color.x > color.y * 2.0 && color.x > color.z * 2.0
}

#[test]
fn camera_looks_at_its_target() {
    let target = Vec3::new(20.0, 1.0, 0.0);
    let mut scene = TestScene::new(Vec3::new(20.0, 3.0, 10.0), target);
    scene.sphere(target, 2.0, glowing(RED, 1.0));
    let shot = require_gpu!(scene.shoot("camera_target", &RenderPipelineConfig::default(), 1));
    let center = shot.color_at(WIDTH / 2, HEIGHT / 2);
    assert!(
        is_red(center),
        "target is not at the screen centre: {center}"
    );
}

#[test]
fn child_entities_follow_their_parent() {
    let mut scene = TestScene::new(Vec3::new(0.0, 2.0, 10.0), Vec3::ZERO);
    let parent = scene.doc.spawn("Parent").position(3.0, 0.0, 0.0).build();
    scene
        .doc
        .spawn("Child")
        .parent(parent)
        .position(0.0, 1.0, 0.0)
        .mesh_sphere()
        .material(glowing(RED, 1.0))
        .build();
    let shot = require_gpu!(scene.shoot("parenting", &RenderPipelineConfig::default(), 1));
    let color = shot.color(Vec3::new(3.0, 1.0, 0.0));
    assert!(is_red(color), "child ignored its parent: {color}");
}

#[test]
fn every_primitive_mesh_is_drawn() {
    let mut scene = TestScene::new(Vec3::new(0.0, 3.0, 9.0), Vec3::ZERO);
    let red = || glowing(RED, 1.0);
    let doc = &mut scene.doc;
    doc.spawn("a")
        .position(-4.0, 0.0, 0.0)
        .mesh_cube()
        .material(red())
        .build();
    doc.spawn("b")
        .position(-2.0, 0.0, 0.0)
        .mesh_sphere()
        .material(red())
        .build();
    doc.spawn("c")
        .position(0.0, 0.0, 0.0)
        .mesh_plane()
        .material(red())
        .build();
    doc.spawn("d")
        .position(2.0, 0.0, 0.0)
        .mesh_cylinder(0.5, 1.0)
        .material(red())
        .build();
    doc.spawn("e")
        .position(4.0, 0.0, 0.0)
        .mesh_capsule(0.5, 1.0)
        .material(red())
        .build();
    let shot = require_gpu!(scene.shoot("primitives", &RenderPipelineConfig::default(), 1));
    let names = ["cube", "sphere", "plane", "cylinder", "capsule"];
    let missing: Vec<_> = names
        .iter()
        .zip([-4.0, -2.0, 0.0, 2.0, 4.0])
        .filter(|(_, x)| !is_red(shot.color(Vec3::new(*x, 0.0, 0.0))))
        .map(|(name, _)| *name)
        .collect();
    assert!(missing.is_empty(), "not drawn: {missing:?}");
}

#[test]
fn imported_gltf_mesh_is_drawn() {
    // A single 4x4 quad facing the camera, with its data in a separate file.
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut bytes = Vec::new();
    let corners: [[f32; 3]; 4] = [
        [-2.0, -2.0, 0.0],
        [2.0, -2.0, 0.0],
        [2.0, 2.0, 0.0],
        [-2.0, 2.0, 0.0],
    ];
    for value in corners.iter().flatten() {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for _ in 0..4 {
        for value in [0.0_f32, 0.0, 1.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    for index in [0_u16, 1, 2, 0, 2, 3] {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    std::fs::write(dir.join("quad.bin"), &bytes).expect("write quad data");
    let gltf = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}]}],
        "buffers":[{"uri":"quad.bin","byteLength":108}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":48},
            {"buffer":0,"byteOffset":96,"byteLength":12}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-2,-2,0],"max":[2,2,0]},
            {"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"},
            {"bufferView":2,"componentType":5123,"count":6,"type":"SCALAR"}]}"#;
    let path = dir.join("quad.gltf");
    std::fs::write(&path, gltf).expect("write quad");

    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 8.0), Vec3::ZERO);
    scene
        .doc
        .spawn("Model")
        .mesh_asset(path.to_string_lossy())
        .material(glowing(RED, 1.0))
        .build();
    let shot = require_gpu!(scene.shoot("gltf_mesh", &RenderPipelineConfig::default(), 1));
    let color = shot.color(Vec3::ZERO);
    assert!(is_red(color), "imported mesh is not drawn: {color}");
}
