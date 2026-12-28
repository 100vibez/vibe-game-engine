//! REQ-RND-081. Read linear HDR before the display curve, at unit exposure.
use super::{base64, folder, write_glb, write_gltf, write_image};
use crate::common::*;
use serde_json::{json, Value};
use std::io::Cursor;
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot};
use vibe_engine::math::Vec3;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::RenderConfig;
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

fn pane(t: f32, mode: &str, a: f32) -> Value {
    json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0,"baseColorFactor":[1,1,1,a]},
        "alphaMode":mode, "doubleSided":true,
        "extensions":{"KHR_materials_transmission":{"transmissionFactor":t}}
    })
}

fn file(left: &Value, right: &Value) -> Value {
    json!({"extensionsUsed":["KHR_materials_transmission"],"materials":[left,right]})
}

fn scene(eye: f32) -> TestScene {
    let mut scene = TestScene {
        doc: SceneDocument::new("thin pane"),
        eye: Vec3::Z * eye,
        target: Vec3::ZERO,
    };
    scene
        .doc
        .spawn("Camera")
        .position_vec(scene.eye)
        .looking_at(Vec3::ZERO)
        .camera_orthographic(4.)
        .build();
    scene.exposed(-1.2_f32.log2());
    scene.sun(sun_light().with_intensity(0.));
    scene
}

fn layers(name: &str, eye: f32, background: f32) -> TestScene {
    let mut scene = scene(eye);
    scene.doc.spawn("glass").mesh_asset(name).build();
    scene
        .doc
        .spawn("behind")
        .position(0., 0., -eye.signum())
        .rotation_degrees(0., if eye < 0. { 180. } else { 0. }, 0.)
        .mesh_asset(name)
        .material(glowing(Vec3::ONE, background))
        .build();
    scene
}

fn samples(scene: &TestScene, pack: Option<(AssetRoot, AssetReader)>) -> Option<[Vec3; 2]> {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
    renderer
        .world_mut()
        .insert_resource(vibe_engine::renderer::AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.,
        });
    if let Some((root, reader)) = pack {
        renderer.world_mut().insert_resource(root);
        renderer.world_mut().insert_resource(reader);
    }
    let hdr = renderer.render_hdr(1).expect("HDR picture");
    Some([-1., 1.].map(|x| {
        let column = (WIDTH as f32 * 0.5 + x * HEIGHT as f32 / 4.) as u32;
        Vec3::from_slice(&hdr.get_pixel(column, HEIGHT / 2).0)
    }))
}

fn near(actual: Vec3, expected: Vec3) {
    assert!(
        actual.abs_diff_eq(expected, 0.01),
        "{actual} expected {expected}"
    );
}

#[test]
fn req_rnd_081_transmission_and_coverage() {
    for (n, (mode, alpha, c)) in [
        ("OPAQUE", 0., 1.),
        ("BLEND", 0., 0.),
        ("BLEND", 0.5, 0.5),
        ("MASK", 0.49, 0.),
        ("MASK", 0.5, 1.),
        ("MASK", 0.51, 1.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut left = pane(1., mode, alpha);
        let mut right = pane(0.5, mode, alpha);
        left["emissiveFactor"] = json!([0.3, 0, 0]);
        right["emissiveFactor"] = left["emissiveFactor"].clone();
        right["pbrMetallicRoughness"]["baseColorFactor"] = json!([0.2, 0.6, 0.8, alpha]);
        let name = write_gltf(&format!("glass_cover_{n}"), file(&left, &right));
        for b in [0., 1.] {
            let [l, r] = require_gpu!(samples(&layers(&name, 5., b), None));
            let base = Vec3::splat(b * (1. - c)) + Vec3::X * (0.3 * c);
            near(l, base + Vec3::splat(c * b * 0.96));
            near(r, base + Vec3::new(0.2, 0.6, 0.8) * (c * b * 0.48));
        }
    }
}

#[test]
fn req_rnd_081_both_faces_and_depth() {
    let white = pane(1., "OPAQUE", 1.);
    let name = write_gltf("glass_white", file(&white, &white));
    for eye in [5., -5.] {
        let mut view = layers(&name, eye, 1.);
        near(require_gpu!(samples(&view, None))[0], Vec3::splat(0.96));
        view.doc
            .spawn("front")
            .position(0., 0., eye.signum())
            .rotation_degrees(0., if eye < 0. { 180. } else { 0. }, 0.)
            .mesh_asset(&name)
            .material(glowing(Vec3::Y, 1.))
            .build();
        near(require_gpu!(samples(&view, None))[0], Vec3::Y);
    }
}

fn mapped() -> Value {
    let mut pane = pane(1., "BLEND", 1.);
    pane["extensions"]["KHR_materials_transmission"]["transmissionTexture"] = json!({"index":0});
    let mut data = file(&pane, &pane);
    data["textures"] = json!([{"source":0}]);
    data
}

#[test]
fn req_rnd_081_linear_red_from_three_sources() {
    for (i, pixel) in [
        [0, 255, 255, 255],
        [128, 0, 0, 255],
        [128, 255, 255, 0],
        [255, 0, 0, 0],
    ]
    .into_iter()
    .enumerate()
    {
        let tag = format!("glass_map_{i}");
        let image = write_image(&tag, pixel, pixel);
        let bytes = std::fs::read(folder().join(&image)).expect("image");
        let mut data = mapped();
        let uri = if i == 1 {
            format!("data:image/png;base64,{}", base64(&bytes))
        } else {
            image
        };
        data["images"] = json!([{"uri":uri}]);
        let path = if i == 2 {
            write_glb(&tag, data, &bytes)
        } else {
            write_gltf(&tag, data)
        };
        let got = require_gpu!(samples(&layers(&path, 5., 1.), None));
        near(got[0], Vec3::splat(0.96 * f32::from(pixel[0]) / 255.));
    }
}

#[test]
fn req_rnd_081_transmission_map_survives_packing() {
    let image = write_image("packed_glass", [128, 0, 0, 255], [128, 0, 0, 255]);
    let mut data = mapped();
    data["images"] = json!([{"uri":image}]);
    let path = write_gltf("packed_glass", data);
    let loose = require_gpu!(samples(&layers(&path, 5., 1.), None));
    let root = AssetRoot::new(folder());
    let mut pack = Cursor::new(Vec::new());
    let mut index = Vec::new();
    let names = ["packed_glass.gltf", "packed_glass.bin", "packed_glass.png"];
    build_asset_pack(
        &root,
        &AssetReader::default(),
        &names,
        &mut pack,
        &mut index,
    )
    .expect("build");
    let reader = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root).expect("open");
    let view = layers("packed_glass.gltf", 5., 1.);
    let packed = require_gpu!(samples(&view, Some((root, reader))));
    near(loose[0], Vec3::splat(0.48));
    assert_eq!(packed, loose);
}

#[test]
fn req_rnd_081_transmission_and_emission_share_a_picture() {
    let image = write_image("glass_glow", [128, 255, 0, 255], [128, 255, 0, 255]);
    let mut data = mapped();
    data["images"] = json!([{"uri":image}]);
    for i in [0, 1] {
        let m = &mut data["materials"][i];
        m["emissiveFactor"] = json!([1, 0.2, 0]);
        m["emissiveTexture"] = json!({"index":0});
        m["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index":0});
    }
    data["materials"][1]["extensions"]["KHR_materials_transmission"]["transmissionFactor"] =
        json!(0);
    let path = write_gltf("glass_glow", data);
    let glow = Vec3::new(0.216, 0.2, 0.);
    for b in [0., 1.] {
        let [on, off] = require_gpu!(samples(&layers(&path, 5., b), None));
        near(
            on,
            glow + Vec3::new(0.216, 1., 0.) * (0.96 * b * 128. / 255.),
        );
        near(off, glow);
    }
}

#[test]
fn req_rnd_081_diffuse_falls_with_transmission() {
    use vibe_engine::renderer::DirectionalLight;
    let mut levels = Vec::new();
    for (n, t) in [0., 0.5, 1.].into_iter().enumerate() {
        let mut m = pane(t, "OPAQUE", 1.);
        m["pbrMetallicRoughness"]["roughnessFactor"] = json!(0.9);
        let path = write_gltf(&format!("glass_matte_{n}"), file(&m, &m));
        let mut view = scene(5.);
        view.doc.spawn("matte").mesh_asset(path).build();
        view.sun(DirectionalLight::new(-Vec3::Z, Vec3::ONE).with_intensity(2.));
        levels.push(require_gpu!(samples(&view, None))[0].x);
    }
    assert!(
        levels[0] > levels[1] + 0.05 && levels[1] > levels[2] + 0.05,
        "{levels:?}"
    );
}

fn ordered(path: &str, first: bool, z: f32) -> TestScene {
    let mut view = scene(5.);
    for is_glass in [first, !first] {
        if is_glass {
            view.doc.spawn("pane").mesh_asset(path).build();
        } else {
            let mut green = glowing(Vec3::Y, 1.);
            green.base_color.w = 0.5;
            view.doc
                .spawn("green")
                .position(0., 0., z)
                .mesh_asset(path)
                .material(green)
                .build();
        }
    }
    view
}

#[test]
fn req_rnd_081_blended_objects_and_glass_follow_depth() {
    let mut glass = pane(0.5, "OPAQUE", 1.);
    glass["emissiveFactor"] = json!([1, 0, 0]);
    let path = write_gltf("glass_order", file(&glass, &glass));
    for first in [false, true] {
        for z in [-1., 0., 1.] {
            let view = ordered(&path, first, z);
            let got = require_gpu!(samples(&view, None))[0];
            near(
                got,
                if z > 0. || (z == 0. && first) {
                    Vec3::new(0.5, 0.5, 0.)
                } else {
                    Vec3::new(1., 0.24, 0.)
                },
            );
        }
    }
}

#[test]
fn req_rnd_081_zero_factor_and_unavailable_map() {
    let image = write_image("zero_glass", [255; 4], [255; 4]);
    for (n, (uri, uv, factor, expected)) in [
        (image.as_str(), 0, 0., 0.),
        // A set of texture coordinates that a mesh does not carry (REQ-ASSET-044).
        (image.as_str(), 2, 0.5, 0.48),
        ("missing_glass.png", 0, 0.5, 0.48),
    ]
    .into_iter()
    .enumerate()
    {
        let mut data = mapped();
        data["images"] = json!([{"uri":uri}]);
        let m = &mut data["materials"][0]["extensions"]["KHR_materials_transmission"];
        m["transmissionFactor"] = json!(factor);
        m["transmissionTexture"]["texCoord"] = json!(uv);
        data["materials"][1] = pane(0., "BLEND", 1.);
        let name = write_gltf(&format!("glass_missing_{n}"), data);
        let got = require_gpu!(samples(&layers(&name, 5., 1.), None));
        near(got[0], Vec3::splat(expected));
        near(got[1], Vec3::ZERO);
    }
}

#[test]
fn req_rnd_081_a_light_behind_glass_in_one_model_and_an_override() {
    let glass = pane(0.5, "OPAQUE", 1.);
    let mut bulb = pane(0., "OPAQUE", 1.);
    bulb["emissiveFactor"] = json!([0, 1, 0]);
    let (mut model, mut bytes) = super::two_squares(file(&glass, &bulb));
    // Move the right square behind the left square in the same mesh.
    for vertex in bytes[48..96].as_chunks_mut::<12>().0 {
        let x = f32::from_le_bytes(vertex[..4].try_into().expect("x"));
        vertex[..4].copy_from_slice(&(x - 2.).to_le_bytes());
        vertex[8..].copy_from_slice(&(-1_f32).to_le_bytes());
    }
    model["accessors"][1]["min"] = json!([-2, -1, -1]);
    model["accessors"][1]["max"] = json!([0, 1, -1]);
    model["buffers"][0]["uri"] = json!(format!(
        "data:application/octet-stream;base64,{}",
        base64(&bytes)
    ));
    let path = super::write_file("bulb_and_glass.gltf", model.to_string().as_bytes());
    for own in [true, false] {
        let mut view = scene(5.);
        let part = view
            .doc
            .spawn("lamp")
            .mesh_asset(path.to_string_lossy().as_ref());
        if own {
            part.build();
        } else {
            part.material(glowing(Vec3::X, 1.)).build();
        }
        let got = require_gpu!(samples(&view, None))[0];
        near(got, if own { Vec3::Y * 0.48 } else { Vec3::X });
    }
}

#[test]
fn req_rnd_081_glass_counts_the_light_of_the_fog_once() {
    use vibe_engine::renderer::fog::{FogMode, FogSettings};

    let clear = pane(1., "OPAQUE", 1.);
    let hole = pane(1., "MASK", 0.);
    let name = write_gltf("glass_fog", file(&clear, &hole));
    let mut scene = layers(&name, 5., 0.);
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Linear,
        color: [0.2, 0.4, 0.6],
        lit: false,
        start: 0.,
        end: 4.,
        height_falloff: 0.,
        ..Default::default()
    };
    scene
        .doc
        .spawn("Fog")
        .component("FogSettings", &fog)
        .build();
    let [glass, background] = require_gpu!(samples(&scene, None));
    near(background, Vec3::from_array(fog.color));
    near(glass, background);
}

#[test]
fn req_rnd_081_transmission_outside_the_range_cannot_amplify_light() {
    let high = pane(1.5, "OPAQUE", 1.);
    let low = pane(-0.5, "OPAQUE", 1.);
    let name = write_gltf("glass_clamped", file(&high, &low));
    let [white, black] = require_gpu!(samples(&layers(&name, 5., 1.), None));
    near(white, Vec3::splat(0.96));
    near(black, Vec3::ZERO);
}
