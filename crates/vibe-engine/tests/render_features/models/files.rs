//! The files of the models, which the tests write before they draw them.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

/// A model of two squares next to each other that face the camera. The left one
/// uses material 0 and the right one material 1. `content` has the materials,
/// textures and images.
pub(super) fn two_squares(content: Value) -> (Value, Vec<u8>) {
    let mut floats: Vec<f32> = Vec::new();
    for x in [-2.0, 0.0] {
        floats.extend([x, -1.0, 0.0, x + 2.0, -1.0, 0.0]);
        floats.extend([x + 2.0, 1.0, 0.0, x, 1.0, 0.0]);
    }
    floats.extend([0.0, 0.0, 1.0].repeat(4));
    floats.extend([0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
    let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    bytes.extend([0_u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));

    let view = |offset: usize, length: usize| json!({"buffer": 0, "byteOffset": offset, "byteLength": length});
    let vertices = |view: usize, kind: &str| json!({"bufferView": view, "componentType": 5126, "count": 4, "type": kind});
    let positions = |view: usize, x: f32| {
        let mut accessor = vertices(view, "VEC3");
        accessor["min"] = json!([x, -1.0, 0.0]);
        accessor["max"] = json!([x + 2.0, 1.0, 0.0]);
        accessor
    };
    let primitive = |position: usize, material: usize| json!({"attributes": {"POSITION": position, "NORMAL": 2, "TEXCOORD_0": 3}, "indices": 4, "material": material});
    let mut file = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [primitive(0, 0), primitive(1, 1)]}],
        "buffers": [{"byteLength": bytes.len()}],
        "bufferViews": [view(0, 48), view(48, 48), view(96, 48), view(144, 32), view(176, 12)],
        "accessors": [
            positions(0, -2.0), positions(1, 0.0), vertices(2, "VEC3"), vertices(3, "VEC2"),
            {"bufferView": 4, "componentType": 5123, "count": 6, "type": "SCALAR"}
        ],
    });
    for (key, value) in content.as_object().expect("content is an object") {
        file[key] = value.clone();
    }
    (file, bytes)
}

pub(super) fn folder() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("models");
    std::fs::create_dir_all(&folder).expect("create model folder");
    folder
}

/// Writes a file next to the models and returns its path.
///
/// Several tests can write and read the same file at once, also in different processes. It is
/// therefore written under a name of its own and then renamed: a reader never sees a part of it.
pub(super) fn write_file(name: &str, contents: &[u8]) -> PathBuf {
    static WRITTEN: AtomicU32 = AtomicU32::new(0);
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let (path, process) = (folder().join(name), std::process::id());
    let unfinished = folder().join(format!("{name}.{process}.{number}"));
    std::fs::write(&unfinished, contents).expect("write file");
    std::fs::rename(&unfinished, &path).expect("rename file");
    path
}

/// Writes a model as `.gltf` with its vertices in a separate file.
pub(crate) fn write_gltf(name: &str, content: Value) -> String {
    let (mut file, bytes) = two_squares(content);
    file["buffers"][0]["uri"] = json!(format!("{name}.bin"));
    write_file(&format!("{name}.bin"), &bytes);
    let path = write_file(&format!("{name}.gltf"), file.to_string().as_bytes());
    path.to_string_lossy().into_owned()
}

/// Writes a model as `.glb` with one image inside.
pub(super) fn write_glb(name: &str, mut content: Value, image: &[u8]) -> String {
    content["images"] = json!([{"bufferView": 5, "mimeType": "image/png"}]);
    let (mut file, mut bytes) = two_squares(content);
    let view = json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": image.len()});
    let views = file["bufferViews"].as_array_mut().expect("buffer views");
    views.push(view);
    bytes.extend_from_slice(image);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    file["buffers"][0]["byteLength"] = json!(bytes.len());
    let mut text = file.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');

    let mut glb = b"glTF".to_vec();
    let total = 12 + 8 + text.len() + 8 + bytes.len();
    for number in [2, total, text.len()] {
        glb.extend((number as u32).to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(text);
    glb.extend((bytes.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bytes);
    let path = write_file(&format!("{name}.glb"), &glb);
    path.to_string_lossy().into_owned()
}

/// Writes an image next to the models and returns its file name.
pub(crate) fn write_image(name: &str, left: [u8; 4], right: [u8; 4]) -> String {
    let image = image::RgbaImage::from_fn(32, 32, |x, _| {
        image::Rgba(if x < 16 { left } else { right })
    });
    let mut picture = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    image.write_to(&mut picture, format).expect("encode image");
    let file = format!("{name}.png");
    write_file(&file, picture.get_ref());
    file
}
