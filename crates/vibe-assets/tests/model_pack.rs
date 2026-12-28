//! The build step writes a model into the pack in the form of the engine, and a game that is
//! given the pack reads that form (REQ-ASSET-018). The asset root and the pack are temporary.

use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, guid_of_name, read_model, AssetPackReport,
    AssetReader, AssetRoot, AssetStore, AssetTypeId, ChunkHeader, CompressionCodec, GltfLoader,
    IndexWriter, LeftOut, ModelError, PackWriter, MODEL_FORM_VERSION,
};
use xxhash_rust::xxh64::xxh64;

const HERO: &str = "models/hero.gltf";
const GUARD: &str = "models/guard.gltf";
const BUFFER: &str = "models/hero.bin";
const SKIN: &str = "models/skin one.png";

/// One triangle: three positions of three numbers each.
fn triangle() -> Vec<u8> {
    let corners: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    corners
        .iter()
        .flatten()
        .flat_map(|n| n.to_le_bytes())
        .collect()
}

/// A model file with its triangle in a buffer file and its picture in a file of its own, and
/// `more` in its top level.
fn model(more: &str) -> String {
    format!(
        r#"{{"asset":{{"version":"2.0"}},
        "buffers":[{{"uri":"hero.bin","byteLength":36}}],
        "bufferViews":[{{"buffer":0,"byteLength":36}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
            "min":[0,0,0],"max":[1,1,0]}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"material":0}}]}}],
        "nodes":[{{"mesh":0,"translation":[1,2,3]}}],
        "scenes":[{{"nodes":[0]}}],
        "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
        "textures":[{{"source":0}}],
        "images":[{{"uri":"skin%20one.png"}}]{more}}}"#
    )
}

/// An asset root with two models that show one picture, and the buffer of their triangle.
fn root() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let write = |name: &str, bytes: &[u8]| {
        let file = folder.path().join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, bytes).expect("the file is written");
    };
    write(HERO, model("").as_bytes());
    write(GUARD, model("").as_bytes());
    write(BUFFER, &triangle());
    write(SKIN, b"the picture");
    folder
}

/// The pack and the index of `names`, read through `reader`.
fn build(root: &Path, reader: &AssetReader, names: &[&str]) -> (Vec<u8>, Vec<u8>, AssetPackReport) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let root = AssetRoot::new(root);
    let report = build_asset_pack(&root, reader, names, &mut pack, &mut index);
    let report = report.expect("the pack is built");
    (pack.into_inner(), index, report)
}

/// The reader of a game that is given the pack.
fn game(root: &Path, pack: Vec<u8>, index: &[u8]) -> AssetReader {
    AssetReader::of_pack_bytes(pack, index, &AssetRoot::new(root)).expect("the pack opens")
}

/// Criteria 1 and 4: the model is found by the name of its source file, its buffer is inside
/// its form, and the picture that two models show is in the pack once, as an asset of its own.
#[test]
fn req_asset_018_a_model_with_a_buffer_file_and_a_picture_is_built_and_loaded() {
    let root = root();
    let (pack, index, report) = build(root.path(), &AssetReader::default(), &[HERO, GUARD, SKIN]);

    let store = AssetStore::open(Cursor::new(pack.clone()), &index).expect("the pack opens");
    assert_eq!(report.names, [GUARD, HERO, SKIN]);
    assert_eq!(store.len(), 3);
    assert!(!store.contains(&guid_of_name(BUFFER)));
    let kind = store
        .get_entry(&guid_of_name(HERO))
        .map(|entry| entry.asset_type);
    assert_eq!(kind, Some(AssetTypeId::Mesh.to_u16()));

    let game = game(root.path(), pack, &index);
    let hero = read_model(&game, root.path().join(HERO)).expect("the model is read");
    assert_eq!(hero.meshes[0].parts[0].positions.len(), 3);
    assert_eq!(hero.nodes[0].transform[3], [1.0, 2.0, 3.0, 1.0]);
    let picture = hero.textures[0]
        .path
        .clone()
        .expect("the name of the picture");
    assert_eq!(picture, root.path().join(SKIN));
    let shown = hero.textures[0]
        .encoded_with(&game)
        .expect("the picture is in the pack");
    assert_eq!(shown.as_ref(), b"the picture");
}

/// Criterion 3: the model that is loaded from the pack is the model that is read from the
/// source file.
#[test]
fn req_asset_018_the_model_from_the_pack_is_the_model_from_the_source_file() {
    let root = root();
    let (pack, index, _) = build(root.path(), &AssetReader::default(), &[HERO, SKIN]);
    let file = root.path().join(HERO);

    let from_source = GltfLoader::load_from_file(&file).expect("the source file is read");
    let from_pack = read_model(&game(root.path(), pack, &index), &file).expect("from the pack");

    assert_eq!(from_pack, from_source);
}

/// Criterion 2: a game that is given a pack loads the model without the source file and its
/// buffer. The reader of the files counts its calls: the build calls it, and loading from the
/// pack does not, and the pack has no source file to give. That the reader of the source format
/// is not called is a test of the crate (`model/tests.rs`).
#[test]
fn req_asset_018_a_game_with_a_pack_reads_no_source_file() {
    let root = root();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let files = AssetReader::new(move |file| {
        counted.fetch_add(1, Ordering::SeqCst);
        fs::read(file)
    });
    let (pack, index, _) = build(root.path(), &files, &[HERO, SKIN]);
    let after_build = calls.load(Ordering::SeqCst);
    let game = game(root.path(), pack, &index);
    assert!(game.reads_a_pack());

    let file = root.path().join(HERO);
    let hero = read_model(&game, &file).expect("the model is read from the pack");

    assert!(after_build > 0);
    assert_eq!(calls.load(Ordering::SeqCst), after_build);
    assert!(game.read(&file).expect("the model").starts_with(b"VMDL"));
    assert!(game.read(root.path().join(BUFFER)).is_err());
    assert_eq!(hero.meshes.len(), 1);
}

/// Criterion 5: the same input gives the same bytes.
#[test]
fn req_asset_018_two_builds_give_the_same_bytes() {
    let (first, second) = (root(), root());
    let reader = AssetReader::default();

    let one = build(first.path(), &reader, &[HERO, GUARD, SKIN]);
    let again = build(first.path(), &reader, &[SKIN, GUARD, HERO]);
    let other_place = build(second.path(), &reader, &[HERO, GUARD, SKIN]);

    assert_eq!((&one.0, &one.1), (&again.0, &again.1));
    assert_eq!((&one.0, &one.1), (&other_place.0, &other_place.1));
}

/// A pack whose one asset is `bytes`, under the name `name`, written without the build step.
fn pack_of(name: &str, bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let build_id = [9; 16];
    let size = u32::try_from(bytes.len()).expect("a small asset");
    let mut out = Cursor::new(Vec::new());
    let mut pack = PackWriter::new(&mut out, build_id).expect("a pack");
    let mut header = ChunkHeader::new(0, size, size);
    header.codec = CompressionCodec::None.as_u8();
    header.content_hash = xxh64(bytes, 0);
    let offset = pack.write_raw_chunk(header, bytes).expect("the chunk");
    let mut index = IndexWriter::new(build_id);
    let codec = CompressionCodec::None;
    index.add(
        guid_of_name(name),
        AssetTypeId::Mesh,
        offset,
        size,
        size,
        codec,
    );
    let mut index_bytes = Vec::new();
    let hash = index.write(&mut index_bytes).expect("the index");
    pack.finalize(hash).expect("the pack is finished");
    (out.into_inner(), index_bytes)
}

/// Criterion 6: the form names its version, and a game refuses a model of another version, and
/// a model that is not in the form, with an error that says to build the pack again.
#[test]
fn req_asset_018_a_model_of_another_version_is_refused() {
    let root = root();
    let (pack, index, _) = build(root.path(), &AssetReader::default(), &[HERO]);
    let file = root.path().join(HERO);
    let mut form = game(root.path(), pack, &index)
        .read(&file)
        .expect("the form");
    assert_eq!(form[4..8], MODEL_FORM_VERSION.to_le_bytes());
    form[4..8].copy_from_slice(&(MODEL_FORM_VERSION + 1).to_le_bytes());
    let source = fs::read(&file).expect("the source file");

    for (bytes, what) in [(form, "another version"), (source, "the source file")] {
        let (pack, index) = pack_of(HERO, &bytes);
        let refused = read_model(&game(root.path(), pack, &index), &file);
        let error = refused.expect_err(what);
        let right = matches!(
            error,
            ModelError::OtherForm { .. } | ModelError::NotTheForm(_)
        );
        assert!(right, "{what}: {error:?}");
        assert!(
            error.to_string().contains("build the pack again"),
            "{error}"
        );
    }
}

/// Criterion 7: a game without a pack reads the source file, as before.
#[test]
fn req_asset_018_a_game_without_a_pack_reads_the_source_file() {
    let root = root();
    let file = root.path().join(HERO);
    let files = AssetReader::default();
    assert!(!files.reads_a_pack());

    let read = read_model(&files, &file).expect("the source file is read");

    assert_eq!(read, GltfLoader::load_from_file(&file).expect("the reader"));
}

/// Criterion 8: what a source file has and the form does not carry is returned by the build
/// step, with the name of the model.
#[test]
fn req_asset_018_what_the_form_does_not_carry_is_returned_by_the_build() {
    let root = root();
    let more = r#","cameras":[{"type":"perspective","perspective":{"yfov":1,"znear":0.1}}],
        "extensionsUsed":["KHR_lights_punctual","KHR_texture_transform"]"#;
    fs::write(root.path().join(GUARD), model(more)).expect("the file is written");

    let (_, _, report) = build(root.path(), &AssetReader::default(), &[HERO, GUARD, SKIN]);

    let what = vec![
        "cameras: 1".to_owned(),
        // The transforms of textures are in the form (REQ-ASSET-044).
        "extensions: KHR_lights_punctual".to_owned(),
    ];
    let guard = LeftOut {
        model: GUARD.to_owned(),
        what,
    };
    assert_eq!(report.left_out, [guard]);
}

/// Criteria 1 and 5 with REQ-ASSET-012, criterion 6: the buffer is part of the content of the
/// model, so a change of the buffer file alone gives the model another entry in the next pack.
#[test]
fn req_asset_018_a_changed_buffer_file_gives_the_model_again() {
    let root = root();
    let out = tempfile::tempdir().expect("a folder for the pack");
    let (pack, index) = (out.path().join("game.vpack"), out.path().join("game.vidx"));
    let asset_root = AssetRoot::new(root.path());
    let files = AssetReader::default();
    let build = || build_asset_pack_files(&asset_root, &files, &[HERO, SKIN], &pack, &index);
    build().expect("the first build");
    let mut moved = triangle();
    moved[..4].copy_from_slice(&0.5_f32.to_le_bytes());
    fs::write(root.path().join(BUFFER), moved).expect("the buffer is written");

    let report = build().expect("the second build");

    assert!(report.written);
    assert_eq!(report.kept, [SKIN]);
    let game = AssetReader::of_pack_files(&pack, &index, &asset_root).expect("the pack opens");
    let hero = read_model(&game, root.path().join(HERO)).expect("the model");
    assert_eq!(hero.meshes[0].parts[0].positions[0], [0.5, 0.0, 0.0]);
}
