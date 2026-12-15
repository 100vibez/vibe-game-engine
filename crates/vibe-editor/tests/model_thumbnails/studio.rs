//! REQ-EDITOR-222: the picture of a model is lit by a studio light, in the colours of its
//! material, on a mid-grey background, framed to the model and with smoothed edges.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};
use serde_json::{json, Value};
use tempfile::TempDir;
use vibe_editor::thumbnails::ThumbnailCache;

use super::{cache_dir, gpu, project, shell, wait_for_picture};

/// The triangles of a model, with a normal and a place on the texture for each corner.
#[derive(Default)]
struct Mesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u16>,
}

impl Mesh {
    /// Adds a square of four corners, with the normal `normal`, as two triangles.
    fn square(&mut self, corners: [[f32; 3]; 4], normal: [f32; 3]) {
        let first = self.positions.len() as u16;
        self.positions.extend(corners);
        self.normals.extend([normal; 4]);
        self.uvs
            .extend([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        let quad = [0, 1, 2, 0, 2, 3].map(|corner| first + corner);
        self.indices.extend(quad);
    }

    /// A cube of one unit around the origin, its faces turned outwards.
    fn cube() -> Self {
        let mut mesh = Self::default();
        let axes = [
            ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
            ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
            ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ];
        for (normal, right, up) in axes {
            let corner =
                |r: f32, u: f32| [0, 1, 2].map(|i| 0.5 * (normal[i] + r * right[i] + u * up[i]));
            let corners = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            mesh.square(corners, normal);
        }
        mesh
    }

    /// A square of one unit in the plane of X and Y, facing +Z, or -Z when `back`.
    fn square_facing(back: bool) -> Self {
        let mut mesh = Self::default();
        let mut corners = [
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ];
        let mut normal = [0.0, 0.0, 1.0];
        if back {
            corners.reverse();
            normal = [0.0, 0.0, -1.0];
        }
        mesh.square(corners, normal);
        mesh
    }
}

/// The buffer of `mesh`: positions, normals, places on the texture, then the indices, which
/// start at the second value returned.
fn buffer_of(mesh: &Mesh) -> (Vec<u8>, usize) {
    let mut buffer: Vec<u8> = Vec::new();
    let floats = |values: &[f32], buffer: &mut Vec<u8>| {
        buffer.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    };
    floats(mesh.positions.as_flattened(), &mut buffer);
    floats(mesh.normals.as_flattened(), &mut buffer);
    floats(mesh.uvs.as_flattened(), &mut buffer);
    let indices_at = buffer.len();
    buffer.extend(mesh.indices.iter().flat_map(|index| index.to_le_bytes()));
    (buffer, indices_at)
}

/// The lowest and the highest of `positions` on each axis.
fn bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    positions
        .iter()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            (
                [0, 1, 2].map(|i| lo[i].min(p[i])),
                [0, 1, 2].map(|i| hi[i].max(p[i])),
            )
        })
}

/// Writes `mesh` with `material` as `name.gltf`, its buffer as `name.bin`, and `texture`,
/// when given, as `name.png`, which the material's base colour texture is then.
fn write_model(
    folder: &Path,
    name: &str,
    mesh: &Mesh,
    material: Value,
    texture: Option<&RgbaImage>,
) -> PathBuf {
    let (buffer, indices_at) = buffer_of(mesh);
    std::fs::write(folder.join(format!("{name}.bin")), &buffer).expect("buffer");
    let count = mesh.positions.len();
    let (min, max) = bounds(&mesh.positions);
    let mut gltf = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3, "material": 0
        }] }],
        "materials": [material],
        "buffers": [{ "uri": format!("{name}.bin"), "byteLength": buffer.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 12 * count },
            { "buffer": 0, "byteOffset": 12 * count, "byteLength": 12 * count },
            { "buffer": 0, "byteOffset": 24 * count, "byteLength": 8 * count },
            { "buffer": 0, "byteOffset": indices_at, "byteLength": 2 * mesh.indices.len() }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3",
              "min": min, "max": max },
            { "bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2" },
            { "bufferView": 3, "componentType": 5123, "count": mesh.indices.len(),
              "type": "SCALAR" }
        ]
    });
    if let Some(texture) = texture {
        texture
            .save(folder.join(format!("{name}.png")))
            .expect("texture");
        gltf["images"] = json!([{ "uri": format!("{name}.png") }]);
        gltf["textures"] = json!([{ "source": 0 }]);
        gltf["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": 0 });
    }
    let path = folder.join(format!("{name}.gltf"));
    std::fs::write(&path, gltf.to_string()).expect("model");
    path
}

/// The pictures of `models`, written into the content folder of a project, as the Assets
/// pane draws them on the GPU and keeps them for the next start.
fn pictures_of(models: &[(&str, Mesh, Value, Option<RgbaImage>)]) -> Vec<RgbaImage> {
    let dir = TempDir::new().expect("temp dir");
    let content = project(&dir);
    let paths: Vec<PathBuf> = models
        .iter()
        .map(|(name, mesh, material, texture)| {
            write_model(&content, name, mesh, material.clone(), texture.as_ref())
        })
        .collect();
    let gpu = gpu();
    let mut harness = shell(&dir, &content);
    for (name, ..) in models {
        wait_for_picture(&mut harness, Some(&gpu), &format!("{name}.gltf"));
    }
    let mut cache = ThumbnailCache::with_cache_dir(cache_dir(&content));
    paths
        .iter()
        .map(|path| {
            cache.request_mesh_thumbnail(path);
            let entry = cache.get_cached(path).expect("the picture is cached");
            let data = entry.texture_data.clone();
            RgbaImage::from_raw(entry.width, entry.height, data).expect("a picture")
        })
        .collect()
}

/// A material of one colour, linear RGB.
fn colour(r: f32, g: f32, b: f32) -> Value {
    json!({ "pbrMetallicRoughness": { "baseColorFactor": [r, g, b, 1.0] } })
}

/// A texture of 8 by 8 pixels: `left` in its left half, `right` in its right half.
fn texture(left: [u8; 4], right: [u8; 4]) -> RgbaImage {
    RgbaImage::from_fn(8, 8, |x, _| Rgba(if x < 4 { left } else { right }))
}

/// The value of a pixel, the mean of its red, green and blue.
fn value(pixel: Rgba<u8>) -> f32 {
    pixel.0[..3].iter().map(|&c| f32::from(c)).sum::<f32>() / 3.0
}

/// The pixels that differ from the background, the pixel at the top left corner.
fn model_pixels(picture: &RgbaImage) -> Vec<(u32, u32, Rgba<u8>)> {
    let background = value(*picture.get_pixel(0, 0));
    picture
        .enumerate_pixels()
        .filter(|(_, _, pixel)| (value(**pixel) - background).abs() > 6.0)
        .map(|(x, y, pixel)| (x, y, *pixel))
        .collect()
}

/// Criterion 1: the corners of the picture are one neutral grey, from 30% to 50%.
fn assert_mid_grey_background(picture: &RgbaImage) {
    let (width, height) = picture.dimensions();
    let corners = [
        (0, 0),
        (width - 1, 0),
        (0, height - 1),
        (width - 1, height - 1),
    ];
    for (x, y) in corners {
        let [r, g, b, a] = picture.get_pixel(x, y).0;
        assert!(
            r.abs_diff(g) <= 2 && g.abs_diff(b) <= 2 && a == 255,
            "grey: {r} {g} {b}"
        );
        assert!((77..=128).contains(&r), "between 30% and 50%: {r}");
        assert_eq!(
            picture.get_pixel(x, y),
            picture.get_pixel(0, 0),
            "the same at every edge"
        );
    }
}

/// Criteria 1, 2, 4 and 5: a white cube on a neutral mid-grey, its three faces in three
/// brightnesses, filling and centred in the picture, with smoothed edges.
#[test]
fn req_editor_222_a_white_cube_on_mid_grey() {
    let pictures = pictures_of(&[("cube", Mesh::cube(), colour(1.0, 1.0, 1.0), None)]);
    let picture = &pictures[0];
    let (width, height) = picture.dimensions();
    assert_mid_grey_background(picture);

    // The top, the face at the left (+Z) and the face at the right (+X), as the camera sees
    // them from the front right and above.
    let face = |x: u32, y: u32| value(*picture.get_pixel(x * width / 256, y * height / 256));
    let (top, left, right) = (face(128, 58), face(72, 153), face(184, 153));
    assert!(
        top > left && left > right,
        "top {top}, left {left}, right {right}"
    );
    assert!(
        top < 254.0 && right > 0.25 * top,
        "top {top}, right {right}"
    );
    let darkest = top.min(left).min(right);
    assert!(
        top - darkest > 30.0,
        "three brightnesses: {top} {left} {right}"
    );

    let pixels = model_pixels(picture);
    let (min, max) = pixels
        .iter()
        .fold(((width, height), (0, 0)), |(lo, hi), (x, y, _)| {
            ((lo.0.min(*x), lo.1.min(*y)), (hi.0.max(*x), hi.1.max(*y)))
        });
    let extent = (max.0 - min.0).max(max.1 - min.1) as f32 / width as f32;
    assert!(extent > 0.85, "the cube fills {extent} of the picture");
    let middle = [(min.0 + max.0) as f32 / 2.0, (min.1 + max.1) as f32 / 2.0];
    let off = (middle[0] - width as f32 / 2.0).hypot(middle[1] - height as f32 / 2.0);
    assert!(off < 0.02 * width as f32, "centred within {off} pixels");

    // Along the outline, pixels between the background and the faces.
    let between = pixels
        .iter()
        .filter(|(_, _, pixel)| {
            let v = value(*pixel);
            [top, left, right].iter().all(|face| (v - face).abs() > 8.0)
        })
        .count();
    assert!(between > 40, "{between} smoothed pixels");
}

/// Criteria 3 and 6: a texture keeps its value, a surface with holes shows the background
/// through them, and a double-sided surface is drawn from behind.
#[test]
fn req_editor_222_textures_holes_and_backs() {
    let white = colour(1.0, 1.0, 1.0);
    let light = [188, 188, 188, 255];
    let masked = json!({
        "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0] },
        "alphaMode": "MASK", "alphaCutoff": 0.5
    });
    let back = json!({
        "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0] },
        "doubleSided": true
    });
    let pictures = pictures_of(&[
        (
            "textured",
            Mesh::square_facing(false),
            white.clone(),
            Some(texture(light, light)),
        ),
        (
            "whole",
            Mesh::square_facing(false),
            masked.clone(),
            Some(texture(light, light)),
        ),
        (
            "holed",
            Mesh::square_facing(false),
            masked,
            Some(texture([0; 4], light)),
        ),
        ("back", Mesh::square_facing(true), back, None),
    ]);
    let middle = |picture: &RgbaImage| {
        let (width, height) = picture.dimensions();
        value(*picture.get_pixel(width / 2, height / 2))
    };
    // sRGB 188 is linear 0.5: read without the curve and written without it, the face was
    // darker than 130.
    let textured = middle(&pictures[0]);
    assert!(
        (140.0..=230.0).contains(&textured),
        "the texture gives {textured}"
    );

    let whole = model_pixels(&pictures[1]).len() as f32;
    let holed = model_pixels(&pictures[2]).len() as f32;
    assert!(
        (0.35..=0.65).contains(&(holed / whole)),
        "{holed} of {whole} pixels"
    );

    let seen = model_pixels(&pictures[3]).len();
    assert!(seen > 5_000, "the back is drawn: {seen} pixels");
}
