//! A project with a model, and a scene that shows every kind of thing the viewport draws.

use std::path::Path;

use glam::{Quat, Vec3, Vec4};
use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_renderer::{DirectionalLight, Material, PointLight, Skybox};
use vibe_scene::{SceneBuilderExt, SceneDocument};

/// The model of [`project`], as a scene names it.
pub const MODEL: &str = "models/panel.gltf";

/// A material with a plain colour.
pub fn matte(r: f32, g: f32, b: f32) -> Material {
    Material {
        base_color: Vec4::new(r, g, b, 1.0),
        roughness: 0.8,
        ..Default::default()
    }
}

/// A session with an open project in `dir` that has the model [`MODEL`].
pub fn session(dir: &TempDir) -> EditorSession {
    let root = super::project(dir, "demo", "Demo");
    write_panel(&root.join("models"));
    let mut session = super::session(dir);
    session.open_project(&root).expect("the project opens");
    session
}

/// Writes a model of a square, two units wide, that shows a picture on both sides.
pub fn write_panel(folder: &Path) {
    std::fs::create_dir_all(folder).expect("the folder of the models");
    let picture = image::RgbaImage::from_fn(64, 64, |x, y| {
        let light = (x / 16 + y / 16) % 2 == 0;
        image::Rgba(if light {
            [240, 200, 60, 255]
        } else {
            [40, 90, 160, 255]
        })
    });
    let file = folder.join("panel.png");
    picture.save(file).expect("the picture of the model");

    let corners: [[f32; 3]; 4] = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]];
    let uvs: [[f32; 2]; 4] = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]];
    let floats = corners
        .iter()
        .flatten()
        .chain([0.0, 0.0, 1.0].iter().cycle().take(12))
        .chain(uvs.iter().flatten());
    let mut bytes: Vec<u8> = floats.flat_map(|value| value.to_le_bytes()).collect();
    bytes.extend([0_u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(folder.join("panel.bin"), &bytes).expect("the vertices of the model");

    let view = |offset: usize, length: usize| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length });
    let vertices = |view: usize, kind: &str| json!({ "bufferView": view, "componentType": 5126, "count": 4, "type": kind });
    let mut positions = vertices(0, "VEC3");
    positions["min"] = json!([-1.0, -1.0, 0.0]);
    positions["max"] = json!([1.0, 1.0, 0.0]);
    let model = json!({
        "asset": { "version": "2.0" },
        "scene": 0, "scenes": [{ "nodes": [0] }], "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3, "material": 0
        }] }],
        "materials": [{
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 }, "metallicFactor": 0.0, "roughnessFactor": 0.9
            }
        }],
        "textures": [{ "source": 0 }],
        "images": [{ "uri": "panel.png" }],
        "buffers": [{ "uri": "panel.bin", "byteLength": bytes.len() }],
        "bufferViews": [view(0, 48), view(48, 48), view(96, 32), view(128, 12)],
        "accessors": [
            positions, vertices(1, "VEC3"), vertices(2, "VEC2"),
            { "bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR" }
        ],
    });
    std::fs::write(folder.join("panel.gltf"), model.to_string()).expect("the model");
}

/// Adds a sun, a lamp and a sky to a scene.
pub fn light(scene: &mut SceneDocument) {
    let direction = Vec3::new(-0.5, -1.0, -0.3).normalize();
    let sun = DirectionalLight {
        direction,
        color: Vec3::new(1.0, 0.95, 0.85),
        intensity: 2.5,
        ..Default::default()
    };
    let place = scene.spawn("Sun").position(-3.0, 3.5, 0.0);
    place.component("DirectionalLight", &sun).build();
    let lamp = PointLight {
        color: Vec3::new(0.3, 0.6, 1.0),
        intensity: 6.0,
        range: 8.0,
        radius: 0.0,
        cast_shadows: false,
    };
    let place = scene.spawn("Lamp").position(0.5, 1.6, 2.2);
    place.component("PointLight", &lamp).build();
    let sky = scene.spawn("Sky").position(-3.0, 2.5, -3.0);
    sky.component("Skybox", &Skybox::procedural()).build();
}

/// Primitives, a child of a turned parent and the model of [`session`], with [`light`].
///
/// The ground is no larger than the rest needs: the probes of indirect light that cover the
/// scene, up to 2048 of them here, are measured in 200 pictures, 1024 at a time, before the
/// picture settles; a ground of 8 by 8 needed 300.
pub fn scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Demo");
    light(&mut scene);
    let ground = scene.spawn_plane().scale(6.0, 1.0, 6.0);
    ground
        .position(0.0, -0.01, 0.0)
        .material(matte(0.35, 0.4, 0.3))
        .build();
    let cube = scene.spawn_cube().position(1.6, 0.5, 1.6);
    let cube = cube.material(matte(0.8, 0.2, 0.15)).build();
    let turned = Quat::from_rotation_y(0.6);
    let child = scene.spawn("Child").parent(cube).position(0.0, 0.8, 0.0);
    let child = child.rotation(turned).uniform_scale(0.6).mesh_cube();
    child.material(matte(0.9, 0.8, 0.2)).build();
    let sphere = scene.spawn_sphere().position(-0.6, 0.7, 0.4);
    let metal = Material {
        metallic: 1.0,
        roughness: 0.25,
        ..matte(0.9, 0.9, 0.95)
    };
    sphere.uniform_scale(1.4).material(metal).build();
    let panel = scene.spawn("Panel").position(0.3, 1.2, -2.0);
    let panel = panel.rotation(Quat::from_rotation_y(0.5));
    panel.mesh_asset(MODEL).build();
    let camera = scene.spawn_camera().position(-2.5, 1.5, 2.5);
    camera.looking_at(Vec3::ZERO).build();
    scene
}
