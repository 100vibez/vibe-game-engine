//! What a game changes in a store is in every picture of a running game, which waits for no
//! copy: drawn with the copy of before until the copy of the new data is there
//! (REQ-ASSET-030, criterion 3).

use std::time::Duration;

use vibe_assets::{AssetId, AssetReader, EncodedImage, GltfLoader};

use super::*;

impl Stage {
    /// Draws frames as a running game does, until `done` says yes to a picture. Panics if
    /// it never does.
    fn run_until(&mut self, mut done: impl FnMut(&RgbaImage) -> bool) {
        self.state.take_copies_within(Duration::ZERO);
        for _ in 0..2000 {
            if done(&self.frame()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the copy of the new data is not shown");
    }

    fn id_of(&mut self, file: &str) -> AssetId {
        let mut names = self.world.resource_mut::<AssetNames>();
        names.handle::<()>(file).id()
    }

    /// The game puts another picture under the handle of `file`.
    fn put_picture(&mut self, file: &str, colour: [u8; 3]) {
        let id = self.id_of(file);
        let picture = EncodedImage::new(png(colour)).expect("a picture");
        let mut pictures = self.world.resource_mut::<Assets<EncodedImage>>();
        pictures.insert_with_id(id, picture);
    }
}

fn colour_at(picture: &RgbaImage, x: u32) -> [u8; 3] {
    let [r, g, b, _] = picture.get_pixel(x, SIZE / 2).0;
    [r, g, b]
}

fn is_red([r, _, b]: [u8; 3]) -> bool {
    r > 50 && b < r / 4
}

fn is_blue([r, _, b]: [u8; 3]) -> bool {
    b > 50 && r < b / 4
}

/// Whether the middle of every picture shows the red or the blue picture, and never
/// anything else, until it shows the blue one.
fn turns_blue(picture: &RgbaImage) -> bool {
    let colour = colour_at(picture, SIZE / 2);
    assert!(
        is_red(colour) || is_blue(colour),
        "neither the picture of before nor the new one: {colour:?}"
    );
    is_blue(colour)
}

#[test]
fn req_asset_030_a_material_shows_the_picture_of_before_until_the_new_one_is_there() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(PICTURE, &png(RED));
    let material = Material {
        base_color: glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
        emissive: Vec3::ONE,
        emissive_intensity: EMISSIVE,
        emissive_texture: Some(PICTURE.to_owned()),
        ..Default::default()
    };
    let place = Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(8.0));
    stage.world.spawn((place, Mesh::cube(), material));
    stage.load(Named::Image, PICTURE);
    assert!(is_red(stage.draw()));

    stage.put_picture(PICTURE, BLUE);
    stage.run_until(turns_blue);
}

#[test]
fn req_asset_030_a_sprite_shows_the_picture_of_before_until_the_new_one_is_there() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(PICTURE, &png(RED));
    let sprite = Sprite::new(PICTURE).with_pixels_per_unit(0.25);
    stage.world.spawn((Transform::default(), sprite));
    stage.load(Named::Image, PICTURE);
    assert!(is_red(stage.draw()));

    stage.put_picture(PICTURE, BLUE);
    stage.run_until(turns_blue);

    // Taken out of the store, the picture is no longer drawn.
    let id = stage.id_of(PICTURE);
    let mut pictures = stage.world.resource_mut::<Assets<EncodedImage>>();
    assert!(pictures.remove(&vibe_assets::Handle::new(id)).is_some());
    assert_eq!(colour_at(&stage.frame(), SIZE / 2), [0, 0, 0]);
}

/// A glTF file of one square of `size` metres around the middle, which glows with a
/// picture of one colour that is inside the file.
fn painted_square(size: f32, colour: [u8; 3]) -> Vec<u8> {
    let h = size / 2.0;
    let positions: [[f32; 3]; 4] = [[-h, -h, 0.0], [h, -h, 0.0], [h, h, 0.0], [-h, h, 0.0]];
    let uvs: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    let floats = positions.iter().flatten().chain(uvs.iter().flatten());
    let mut buffer: Vec<u8> = floats.flat_map(|v| v.to_le_bytes()).collect();
    buffer.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let data = |kind: &str, bytes: &[u8]| format!("data:{kind};base64,{}", base64_of(bytes));
    let json = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "indices": 2, "material": 0
        }] }],
        "materials": [{
            "pbrMetallicRoughness": { "baseColorFactor": [0.0, 0.0, 0.0, 1.0] },
            "emissiveFactor": [1.0, 1.0, 1.0],
            "emissiveTexture": { "index": 0 }
        }],
        "textures": [{ "source": 0 }],
        "images": [{ "uri": data("image/png", &png(colour)) }],
        "buffers": [{
            "byteLength": buffer.len(),
            "uri": data("application/octet-stream", &buffer)
        }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 48, "byteLength": 32 },
            { "buffer": 0, "byteOffset": 80, "byteLength": 12 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [-h, -h, 0.0], "max": [h, h, 0.0] },
            { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2" },
            { "bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR" }
        ]
    });
    serde_json::to_vec(&json).expect("the file")
}

/// The mesh and the picture of a model are one thing: the small red square of before, or
/// the large blue one, and in no frame a mix of the two or nothing.
#[test]
fn req_asset_030_a_model_is_drawn_as_it_was_until_all_of_its_new_copy_is_there() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(MODEL, &painted_square(8.0, RED));
    stage
        .world
        .spawn((Transform::default(), Mesh::asset(MODEL)));
    stage.load(Named::Model, MODEL);
    let (middle, beside) = (SIZE / 2, SIZE / 2 - 8);
    let first = stage.frame_that_waits();
    assert!(is_red(colour_at(&first, middle)), "the red square");
    assert_eq!(colour_at(&first, beside), [0, 0, 0], "it is small");

    // The game puts a larger square with a blue picture under the handle.
    let bytes = painted_square(20.0, BLUE);
    let reader = AssetReader::new(move |_: &std::path::Path| Ok(bytes.clone()));
    let large = GltfLoader::load_with(&reader, "large.gltf").expect("a model");
    let id = stage.id_of(MODEL);
    let small = stage.world.resource::<Assets<Model>>().get_by_id(id);
    let shapes = [small.expect("the model").clone(), large];
    let put = |stage: &mut Stage, shape: &Model| {
        let mut models = stage.world.resource_mut::<Assets<Model>>();
        models.insert_with_id(id, shape.clone());
    };
    let is_new = |picture: &RgbaImage| {
        let seen = (colour_at(picture, middle), colour_at(picture, beside));
        let is_old = is_red(seen.0) && seen.1 == [0, 0, 0];
        let is_new = is_blue(seen.0) && is_blue(seen.1);
        assert!(is_old || is_new, "middle and beside it: {seen:?}");
        is_new
    };
    put(&mut stage, &shapes[1]);
    stage.run_until(is_new);

    // The same when the game changes the model in every frame: each picture shows one of
    // the two, whole.
    for frame in 0..40 {
        put(&mut stage, &shapes[frame % 2]);
        is_new(&stage.frame());
        std::thread::sleep(Duration::from_millis(1));
    }
    put(&mut stage, &shapes[1]);
    stage.run_until(is_new);
}

/// The square with a layer of ground over it, whose colour is the file `PICTURE`.
fn square_with_a_layer() -> Vec<u8> {
    let bytes = painted_square(20.0, RED);
    let mut file: serde_json::Value = serde_json::from_slice(&bytes).expect("a file");
    let picture = |colour| format!("data:image/png;base64,{}", base64_of(&png(colour)));
    file["images"] = serde_json::json!([
        { "uri": picture([255, 0, 0]) }, { "uri": PICTURE }, { "uri": picture([128, 128, 230]) }
    ]);
    file["textures"] = serde_json::json!([{ "source": 0 }, { "source": 1 }, { "source": 2 }]);
    file["materials"] = serde_json::json!([{
        "pbrMetallicRoughness": { "metallicFactor": 0.0, "roughnessFactor": 1.0 },
        "extras": { "layers": { "mask": 0, "channels": [0, 0, 0, 0], "set": [
            { "colour": 1, "detail": 2, "metres": 1.0 }
        ] } }
    }]);
    file["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_1"] = 1.into();
    serde_json::to_vec(&file).expect("a file")
}

/// A layer of ground is in no bind group of a material, so its picture has a way of its own.
// REQ-ASSET-030, criterion 3, and REQ-RND-167, criterion 8
#[test]
fn req_rnd_167_a_layer_shows_the_picture_of_before_until_the_new_one_is_there() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(PICTURE, &png(RED));
    stage.write(MODEL, &square_with_a_layer());
    stage
        .world
        .spawn((Transform::default(), Mesh::asset(MODEL)));
    let sun = vibe_renderer::DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(3.0);
    stage.world.spawn((Transform::default(), sun));
    stage.load(Named::Model, MODEL);
    let first = stage.draw();
    assert!(is_red(first), "{first:?}");

    stage.put_picture(PICTURE, BLUE);
    stage.run_until(turns_blue);
}
