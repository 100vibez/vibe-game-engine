//! REQ-ASSET-004, criterion 1: the bytes of an asset are read through a value that the
//! caller can replace.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use vibe_assets::{AssetReader, GltfLoader, ModelError};

/// Files in memory, and how often each was read.
#[derive(Clone, Default)]
struct Memory {
    files: Arc<HashMap<PathBuf, Vec<u8>>>,
    reads: Arc<Mutex<HashMap<PathBuf, usize>>>,
}

impl Memory {
    fn new(files: &[(&str, Vec<u8>)]) -> Self {
        let files = files.iter().cloned();
        Self {
            files: Arc::new(files.map(|(name, bytes)| (name.into(), bytes)).collect()),
            reads: Arc::default(),
        }
    }

    fn reader(&self) -> AssetReader {
        let memory = self.clone();
        AssetReader::new(move |file: &Path| {
            let mut reads = memory.reads.lock().expect("the count of reads");
            *reads.entry(file.to_path_buf()).or_default() += 1;
            let bytes = memory.files.get(file).cloned();
            bytes.ok_or_else(|| io::ErrorKind::NotFound.into())
        })
    }

    fn reads_of(&self, file: &str) -> usize {
        let reads = self.reads.lock().expect("the count of reads");
        reads.get(Path::new(file)).copied().unwrap_or(0)
    }

    fn reads(&self) -> usize {
        self.reads
            .lock()
            .expect("the count of reads")
            .values()
            .sum()
    }
}

/// One triangle: three positions of three numbers each.
fn triangle() -> Vec<u8> {
    let corners: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let numbers = corners.iter().flatten();
    numbers.flat_map(|number| number.to_le_bytes()).collect()
}

/// A model file with its triangle and its picture in files of their own.
fn model() -> Vec<u8> {
    br#"{"asset":{"version":"2.0"},
        "buffers":[{"uri":"hero.bin","byteLength":36}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
            "min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],
        "nodes":[{"mesh":0}],
        "scenes":[{"nodes":[0]}],
        "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],
        "textures":[{"source":0}],
        "images":[{"uri":"skin%20one.png"}]}"#
        .to_vec()
}

fn game_files() -> Memory {
    Memory::new(&[
        ("models/hero.gltf", model()),
        ("models/hero.bin", triangle()),
        ("models/skin one.png", b"the picture".to_vec()),
    ])
}

/// The default reads a file from the disk.
#[test]
fn req_asset_004_the_default_reader_reads_a_file() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("words.txt");
    std::fs::write(&file, b"hello").expect("a file");

    let reader = AssetReader::default();
    assert_eq!(reader.read(&file).expect("the file"), b"hello");
    assert!(reader.read(folder.path().join("other.txt")).is_err());
}

/// A reader that the caller gives is the only thing that is asked for bytes. No file of this
/// model is on the disk.
#[test]
fn req_asset_004_a_model_is_read_through_the_reader_of_the_caller() {
    let files = game_files();
    let scene = GltfLoader::load_with(&files.reader(), "models/hero.gltf").expect("the model");

    let primitive = &scene.meshes[0].primitives[0];
    assert_eq!(primitive.positions[1], [1.0, 0.0, 0.0]);
    assert_eq!(files.reads_of("models/hero.gltf"), 1);
    assert_eq!(files.reads_of("models/hero.bin"), 1);
    assert_eq!(files.reads(), 2, "the picture is not read with the model");
}

/// The picture of a model in a file of its own is read through the reader, when it is asked
/// for.
#[test]
fn req_asset_004_a_picture_of_a_model_is_read_through_the_reader() {
    let files = game_files();
    let reader = files.reader();
    let scene = GltfLoader::load_with(&reader, "models/hero.gltf").expect("the model");

    let picture = scene.textures[0]
        .encoded_with(&reader)
        .expect("the picture");
    assert_eq!(&*picture, b"the picture");
    assert_eq!(files.reads_of("models/skin one.png"), 1);
}

/// Copies of a reader are one reader.
#[test]
fn req_asset_004_copies_of_a_reader_share_it() {
    let files = game_files();
    let reader = files.reader();
    let copy = reader.clone();
    reader.read("models/hero.bin").expect("the buffer");
    copy.read("models/hero.bin").expect("the buffer");
    assert_eq!(files.reads_of("models/hero.bin"), 2);
}

/// A file that the reader does not have is an error that names what failed.
#[test]
fn req_asset_004_a_missing_file_is_an_error() {
    let no_model = Memory::default();
    let result = GltfLoader::load_with(&no_model.reader(), "models/hero.gltf");
    assert!(matches!(result, Err(ModelError::IoError(_))));

    let no_buffer = Memory::new(&[("models/hero.gltf", model())]);
    let result = GltfLoader::load_with(&no_buffer.reader(), "models/hero.gltf");
    assert!(matches!(result, Err(ModelError::IoError(_))));
    assert_eq!(no_buffer.reads_of("models/hero.bin"), 1);
}

/// A buffer that is shorter than the file says is an error, and not a panic later.
#[test]
fn req_asset_004_a_short_buffer_is_an_error() {
    let files = Memory::new(&[
        ("models/hero.gltf", model()),
        ("models/hero.bin", vec![0; 10]),
    ]);
    let result = GltfLoader::load_with(&files.reader(), "models/hero.gltf");
    assert!(matches!(result, Err(ModelError::ParseError(_))));
}
