//! Files in memory and helpers for the tests of the assets. Each test program uses a part
//! of them.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use vibe_engine::ecs::{Entity, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::Skybox;
use vibe_engine::{component, resource};

pub const MODEL: &str = "models/triangle.gltf";
pub const WOOD: &str = "textures/wood.png";
pub const DAY: &str = "sky/day.hdr";
pub const MISSING: &str = "textures/missing.png";

/// Files in memory, and how often each was read.
#[derive(Clone, Default)]
pub struct Files {
    contents: Arc<Mutex<HashMap<PathBuf, Vec<u8>>>>,
    reads: Arc<Mutex<HashMap<PathBuf, usize>>>,
    /// Whether the reader waits, and what wakes it.
    closed: Arc<(Mutex<bool>, Condvar)>,
    /// A file whose reads wait while the others go on.
    held: Arc<Mutex<Option<PathBuf>>>,
}

impl Files {
    /// A model, a picture that the model names, a second picture and a sky picture. No two
    /// have the same content, which a pack would hold once.
    pub fn good() -> Self {
        let files = Self::default();
        files.write(MODEL, triangle("../textures/wood.png").into_bytes());
        files.write(WOOD, one_colour_png([90, 60, 30, 255]));
        files.write("textures/stone.png", png());
        files.write(DAY, hdr());
        files
    }

    pub fn write(&self, file: &str, bytes: Vec<u8>) {
        let mut contents = self.contents.lock().expect("the files");
        contents.insert(PathBuf::from(file), bytes);
    }

    pub fn reader(&self) -> AssetReader {
        let files = self.clone();
        AssetReader::new(move |file: &Path| {
            files.wait_until_open(file);
            let mut reads = files.reads.lock().expect("the count of reads");
            *reads.entry(file.to_path_buf()).or_default() += 1;
            let contents = files.contents.lock().expect("the files");
            let missing = || std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
            contents.get(file).cloned().ok_or_else(missing)
        })
    }

    /// Makes every read wait until [`Self::open`].
    pub fn close(&self) {
        *self.closed.0.lock().expect("the gate") = true;
    }

    /// Makes the reads of one file wait until [`Self::open`]. The other files are read.
    pub fn hold(&self, file: &str) {
        *self.held.lock().expect("the held file") = Some(PathBuf::from(file));
    }

    /// Lets the reads go on.
    pub fn open(&self) {
        *self.held.lock().expect("the held file") = None;
        *self.closed.0.lock().expect("the gate") = false;
        self.closed.1.notify_all();
    }

    fn wait_until_open(&self, file: &Path) {
        let is_held = || self.held.lock().expect("the held file").as_deref() == Some(file);
        let (closed, opened) = &*self.closed;
        let mut is_closed = closed.lock().expect("the gate");
        while *is_closed || is_held() {
            let waited = opened.wait_timeout(is_closed, Duration::from_millis(1));
            is_closed = waited.expect("the gate").0;
        }
    }

    pub fn reads_of(&self, file: &str) -> usize {
        let reads = self.reads.lock().expect("the count of reads");
        reads.get(Path::new(file)).copied().unwrap_or(0)
    }
}

pub fn png() -> Vec<u8> {
    one_colour_png([200, 30, 30, 255])
}

/// A picture of one colour.
pub fn one_colour_png(colour: [u8; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 2, image::Rgba(colour))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    bytes
}

pub fn hdr() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::Rgb32FImage::from_pixel(8, 4, image::Rgb([1.0, 2.0, 3.0]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Hdr)
        .expect("an HDR picture in memory");
    bytes
}

pub fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let group = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let bits = u32::from_be_bytes([0, group[0], group[1], group[2]]);
        for digit in 0..4 {
            let shown = digit <= chunk.len();
            let index = (bits >> (18 - 6 * digit)) & 63;
            text.push(if shown {
                DIGITS[index as usize] as char
            } else {
                '='
            });
        }
    }
    text
}

/// A model of one triangle whose material shows the picture at `image`, a path against the
/// folder of the model.
pub fn triangle(image: &str) -> String {
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut buffer: Vec<u8> = positions
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    buffer.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
    buffer.extend([0, 0]);
    let uri = format!("data:application/octet-stream;base64,{}", base64(&buffer));
    serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": buffer.len(), "uri": uri}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 6},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
             "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}],
        "images": [{"uri": image}],
        "nodes": [{"mesh": 0}],
        "scenes": [{"nodes": [0]}],
        "scene": 0,
    })
    .to_string()
}

pub fn app(files: &Files) -> App {
    Game::new().resource(files.reader()).into_app()
}

pub fn textured(base_color: &str, normal: Option<&str>) -> Material {
    Material {
        base_color_texture: Some(base_color.to_owned()),
        normal_texture: normal.map(str::to_owned),
        ..Default::default()
    }
}

pub fn sky(picture: &str) -> Skybox {
    Skybox {
        picture: Some(picture.to_owned()),
        ..Default::default()
    }
}

/// The handle of a name that the table knows.
pub fn handle<T>(app: &App, name: &str) -> Handle<T> {
    let names = app.world().resource::<AssetNames>();
    names.find(name).expect("the table knows the name")
}

pub fn image_state(app: &App, name: &str) -> LoadState {
    let images = app.world().resource::<Assets<EncodedImage>>();
    images.load_state(&handle(app, name))
}

pub fn has<T: Component>(app: &App, entity: Entity) -> bool {
    app.world().get::<T>(entity).is_some()
}

/// What a system in `Collect` saw.
#[derive(Default)]
pub struct Seen(pub Vec<String>);
resource!(Seen);

#[derive(Clone, Copy)]
pub struct Watched;
component!(Watched);

pub fn spawn_watched(world: &mut World) {
    if world.query::<&Watched>().iter(world).next().is_none() {
        world.spawn((Watched, textured(WOOD, Some(MISSING))));
    }
}

/// A picture that stays in the state loading until the test gives its data: the state is
/// set by hand, so the loading system leaves the asset alone.
pub fn slow_picture(app: &mut App, name: &str) -> Handle<EncodedImage> {
    let picture = app.world_mut().resource_mut::<AssetNames>().handle(name);
    let mut images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    images.set_load_state(&picture, LoadState::Loading);
    picture
}

pub fn arrive(app: &mut App, picture: Handle<EncodedImage>) {
    let data = EncodedImage::new(png()).expect("a picture");
    let mut images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    images.insert_with_id(picture.id(), data);
}

/// Runs frames until no file is being read and no asset waits to be taken. It runs at least
/// one frame.
pub fn settle(app: &mut App) {
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the assets did not finish loading");
}

/// Waits, without a frame, until the threads have read `count` files.
pub fn wait_for_finished(app: &mut App, count: usize) {
    for _ in 0..5000 {
        if app.world_mut().resource_mut::<AssetQueue>().finished() == count {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the threads did not finish {count} files");
}
