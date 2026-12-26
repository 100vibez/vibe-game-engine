//! The build step that writes a list of assets into a pack (REQ-ASSET-012, criteria 1, 3, 4,
//! 5 and 7). The asset root is a temporary folder.

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, guid_of_name, vmeta_path_for, AssetPackError,
    AssetReader, AssetRoot, AssetStore, AssetTypeId, VMeta,
};

/// An asset root with three files: a picture, a model and a text in a folder.
fn root() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let write = |name: &str, bytes: &[u8]| {
        let file = folder.path().join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, bytes).expect("the file is written");
    };
    write("textures/wall.png", &[7; 5000]);
    write("models/king.glb", &king("gold"));
    write("notes/readme.txt", b"");
    folder
}

/// A model file with one material of the name `material` and nothing else. The build step
/// reads a model, so the file has to be one.
fn king(material: &str) -> Vec<u8> {
    format!(r#"{{"asset":{{"version":"2.0"}},"materials":[{{"name":"{material}"}}]}}"#).into_bytes()
}

const ALL: [&str; 3] = ["textures/wall.png", "models/king.glb", "notes/readme.txt"];

/// Every file under a folder, with its bytes.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).expect("a file");
                found.insert(path.to_string_lossy().into_owned(), bytes);
            }
        }
    }
    found
}

/// A pack and its index, built in memory.
fn built(root: &Path, names: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(
        &AssetRoot::new(root),
        &AssetReader::default(),
        names,
        &mut pack,
        &mut index,
    )
    .expect("the pack is built");
    (pack.into_inner(), index)
}

/// Criteria 1 and 3: one pack has the bytes of each named file, found by the name in any
/// spelling.
#[test]
fn req_asset_012_a_pack_has_the_bytes_of_each_named_asset() {
    let root = root();
    let (pack, index) = built(root.path(), &ALL);

    let mut store = AssetStore::open(Cursor::new(pack), &index).expect("the pack opens");

    assert_eq!(store.len(), 3);
    let wall = store.load_raw(&guid_of_name("textures/wall.png"));
    assert_eq!(wall.expect("the picture"), vec![7; 5000]);
    // A model is in the form of the engine (REQ-ASSET-018).
    let king = store.load_raw(&guid_of_name("./models//king.glb"));
    assert!(king.expect("the model").starts_with(b"VMDL"));
    let readme = store.load_raw(&guid_of_name("notes/readme.txt"));
    assert_eq!(readme.expect("the empty file"), b"");
    let kind = |name: &str| {
        let entry = store.get_entry(&guid_of_name(name)).expect("an entry");
        AssetTypeId::from_u16(entry.asset_type)
    };
    assert_eq!(kind("textures/wall.png"), Some(AssetTypeId::Texture2D));
    assert_eq!(kind("models/king.glb"), Some(AssetTypeId::Mesh));
    assert!(!store.contains(&guid_of_name("models/queen.glb")));
}

/// Criterion 1: the function reports what it wrote, and a name that is given two times, also
/// in two spellings, is written once.
#[test]
fn req_asset_012_a_name_that_is_given_twice_is_written_once() {
    let root = root();
    let names = ["models/king.glb", "./models//king.glb", "textures/wall.png"];
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());

    let report = build_asset_pack(
        &AssetRoot::new(root.path()),
        &AssetReader::default(),
        &names,
        &mut pack,
        &mut index,
    )
    .expect("the pack is built");

    assert_eq!(report.names, ["models/king.glb", "textures/wall.png"]);
    let mut store = AssetStore::open(Cursor::new(pack.into_inner()), &index).expect("opens");
    let king = store
        .load_raw(&guid_of_name("models/king.glb"))
        .expect("the model");
    assert_eq!(report.bytes, 5000 + king.len() as u64);
    assert_eq!(store.len(), 2);
    assert_eq!(store.pack_header().build_id, report.build_id);
}

/// Criterion 4: a name whose file is missing stops the build with an error that names the
/// asset, and the files of an earlier build stay.
#[test]
fn req_asset_012_a_missing_file_stops_the_build_and_keeps_the_old_pack() {
    let root = root();
    let out = tempfile::tempdir().expect("a folder for the pack");
    let (pack, index) = (out.path().join("game.vpack"), out.path().join("game.vidx"));
    let build = |names: &[&str]| {
        let root = AssetRoot::new(root.path());
        build_asset_pack_files(&root, &AssetReader::default(), names, &pack, &index)
    };
    build(&ALL).expect("the first build");
    let before = files(out.path());

    let failed = build(&["models/king.glb", "models/queen.glb"]);

    let Err(AssetPackError::Asset { name, file, .. }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(name, "models/queen.glb");
    assert!(file.ends_with("queen.glb"), "{file}");
    assert_eq!(files(out.path()), before);
    let mut store = AssetStore::open_files(&pack, &index).expect("the old pack opens");
    assert!(store.load_raw(&guid_of_name("notes/readme.txt")).is_ok());
}

/// Criterion 5: the same input gives the same bytes, in any order of the names, also in a
/// copy of the root at another place.
#[test]
fn req_asset_012_the_same_input_gives_the_same_bytes() {
    let (first, second) = (root(), root());

    let one = built(first.path(), &ALL);
    let again = built(first.path(), &ALL);
    let other_order = built(first.path(), &[ALL[2], ALL[0], ALL[1]]);
    let other_place = built(second.path(), &ALL);

    assert_eq!(one, again);
    assert_eq!(one, other_order);
    assert_eq!(one, other_place);
}

/// Criterion 5, the other way: one byte of one file changes the pack and its build id.
#[test]
fn req_asset_012_a_changed_file_gives_another_pack() {
    let root = root();
    let one = built(root.path(), &ALL);
    fs::write(root.path().join("models/king.glb"), king("gild")).expect("the file is written");

    let other = built(root.path(), &ALL);

    assert_ne!(one.0, other.0);
    assert_ne!(one.1, other.1);
    let build_id = |pack: &[u8], index: &[u8]| {
        let store = AssetStore::open(Cursor::new(pack.to_vec()), index).expect("opens");
        store.pack_header().build_id
    };
    assert_ne!(build_id(&one.0, &one.1), build_id(&other.0, &other.1));
}

/// Criterion 7: the build step changes nothing under the asset root, and leaves no other
/// file beside the pack and the index.
#[test]
fn req_asset_012_the_build_changes_no_file_of_the_root() {
    let root = root();
    let out = tempfile::tempdir().expect("a folder for the pack");
    let (pack, index) = (out.path().join("game.vpack"), out.path().join("game.vidx"));
    let before = files(root.path());

    build_asset_pack_files(
        &AssetRoot::new(root.path()),
        &AssetReader::default(),
        &ALL,
        &pack,
        &index,
    )
    .expect("the pack is built");

    assert_eq!(files(root.path()), before);
    assert_eq!(files(out.path()).len(), 2);
}

/// The names are read through the reader that is given, as a game reads them.
#[test]
fn req_asset_012_the_files_are_read_through_the_reader() {
    let reader = AssetReader::new(|file: &Path| match file.to_str() {
        Some("memory/a.txt") => Ok(b"from memory".to_vec()),
        _ => Err(std::io::ErrorKind::NotFound.into()),
    });
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());

    build_asset_pack(
        &AssetRoot::default(),
        &reader,
        &["memory/a.txt"],
        &mut pack,
        &mut index,
    )
    .expect("the pack is built");

    let mut store = AssetStore::open(Cursor::new(pack.into_inner()), &index).expect("opens");
    let read = store.load_raw(&guid_of_name("memory/a.txt"));
    assert_eq!(read.expect("the asset"), b"from memory");
}

/// REQ-ASSET-014, criterion 6: of two assets with one GUID the pack could have only one under
/// it, so there is no pack, also when both are named by path.
#[test]
fn req_asset_014_a_pack_of_two_assets_with_one_guid_is_an_error_that_names_both() {
    let folder = tempfile::tempdir().expect("a folder");
    let names = ["wood.png", "copy of wood.png"];
    let metadata = VMeta::generate(AssetTypeId::Texture2D);
    for name in names {
        let file = folder.path().join(name);
        fs::write(&file, name).expect("the asset is written");
        let beside = vmeta_path_for(&file);
        metadata.save(beside).expect("the metadata is written");
    }
    let built = build_asset_pack_files(
        &AssetRoot::new(folder.path()),
        &AssetReader::default(),
        &names.map(str::to_owned),
        &folder.path().join("a.vpack"),
        &folder.path().join("a.vindex"),
    );
    let error = built.expect_err("no pack").to_string();
    for part in names
        .into_iter()
        .chain([metadata.guid.to_string().as_str()])
    {
        assert!(error.contains(part), "{part} is not in: {error}");
    }
    assert!(!folder.path().join("a.vpack").exists());
}
