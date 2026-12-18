//! The `.vmeta` file beside an asset is JSON only (REQ-ASSET-016).

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use uuid::Uuid;
use vibe_assets::{
    load_or_create_vmeta, vmeta_path_for, AssetGuid, AssetRegistry, AssetTypeId, ImportSettings,
    PictureCompression, VMeta, VMetaError,
};

/// The metadata of a picture, with a fixed GUID.
fn wood() -> VMeta {
    let guid = AssetGuid::from_uuid(Uuid::from_u128(0x9b8d_ce7c_3c9c_4d01_bdb0_4a32_d5e9_f4b1));
    let mut vmeta = VMeta::new(guid, "Textures/wood.png", AssetTypeId::Texture2D);
    vmeta.import = ImportSettings::texture();
    vmeta
}

/// What a `.vmeta` was in TOML, before this requirement.
const TOML_OF_BEFORE: &str = r#"schema_version = 1
guid = "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1"
source_path = "Textures/wood.png"
type = "texture2d"

[import]
importer = "texture"
"#;

/// A folder with a picture, a model and a scene, which the scan takes as assets.
fn content() -> (TempDir, Vec<PathBuf>) {
    let folder = TempDir::new().expect("a temporary folder");
    let names = ["wood.png", "hero.glb", "levels/one.vscene"];
    let files: Vec<PathBuf> = names.iter().map(|name| folder.path().join(name)).collect();
    for file in &files {
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, b"content").expect("the asset is written");
    }
    (folder, files)
}

fn scan(folder: &Path) -> Result<AssetRegistry, String> {
    let mut registry = AssetRegistry::new();
    let scanned = registry.scan_directory(folder, true);
    scanned
        .map(|()| registry)
        .map_err(|error| error.to_string())
}

/// Criterion 1: the file is JSON, indented, with its fields in a fixed order, and it is
/// read back as the same metadata.
#[test]
fn req_asset_016_metadata_is_written_as_json_and_read_back() {
    let folder = TempDir::new().expect("a temporary folder");
    let file = folder.path().join("wood.png.vmeta");

    wood().save(&file).expect("the metadata is written");

    let written = fs::read_to_string(&file).expect("the file is read");
    let expected = r#"{
  "schema_version": 1,
  "guid": "9b8dce7c-3c9c-4d01-bdb0-4a32d5e9f4b1",
  "source_path": "Textures/wood.png",
  "type": "texture2d",
  "import": {
    "importer": "texture",
    "srgb": true,
    "generate_mips": true,
    "compression": "blocks"
  }
}
"#;
    assert_eq!(written, expected);
    let read = VMeta::load(&file).expect("the metadata is read");
    assert_eq!(read.to_json().expect("written again"), expected);
    assert_eq!(read.guid, wood().guid);
    assert_eq!(read.source_path, "Textures/wood.png");
    assert_eq!(read.parsed_asset_type_id(), AssetTypeId::Texture2D);
    assert_eq!(read.import.compression, Some(PictureCompression::Blocks));
}

/// Criterion 1: the same metadata gives the same bytes, also after it was read from a
/// file.
#[test]
fn req_asset_016_the_same_metadata_gives_the_same_bytes() {
    let folder = TempDir::new().expect("a temporary folder");
    let (first, second) = (folder.path().join("a.vmeta"), folder.path().join("b.vmeta"));

    wood().save(&first).expect("the metadata is written");
    let read = VMeta::load(&first).expect("the metadata is read");
    read.save(&second).expect("the metadata is written again");

    let bytes = |file: &Path| fs::read(file).expect("the file is read");
    assert_eq!(bytes(&first), bytes(&second));
    assert_eq!(
        bytes(&first),
        wood().to_json().expect("as text").into_bytes()
    );
}

/// A registry scan writes the same asset names wherever the content folder lives (#821).
#[test]
fn req_asset_016_new_metadata_uses_the_path_from_the_scanned_folder() {
    for (folder, assets) in [content(), content()] {
        let registry = scan(folder.path()).expect("the first scan");
        for (asset, name) in assets
            .iter()
            .zip(["wood.png", "hero.glb", "levels/one.vscene"])
        {
            let metadata = VMeta::load(vmeta_path_for(asset)).expect("the new metadata");
            assert_eq!(metadata.source_path, name);
            assert_eq!(
                registry.get_by_path(name).expect("registered").guid,
                metadata.guid
            );
        }
    }
}

/// Criterion 2 also applies to a copy of the project, even with an older absolute path (#821).
#[test]
fn req_asset_016_a_scan_keeps_the_metadata_of_a_copied_asset() {
    let (_original, assets) = content();
    let old = vmeta_path_for(&assets[0]);
    for source in [Path::new("wood.png"), &assets[0]] {
        let mut metadata = wood();
        metadata.source_path = source.to_string_lossy().into_owned();
        metadata.import.generate_mips = Some(false);
        metadata
            .save(&old)
            .expect("the original metadata is written");

        let (copy, copies) = content();
        let new = vmeta_path_for(&copies[0]);
        fs::copy(&old, &new).expect("copy the metadata with its import settings");
        let before = fs::read(&old).expect("original bytes");

        let registry = scan(copy.path()).expect("scan the copy");
        let entry = registry.get_by_path("wood.png").expect("registered");
        assert_eq!(entry.guid, metadata.guid);
        assert_eq!(fs::read(&new).expect("copied bytes"), before);
    }
}

/// Criterion 2: a second scan of a folder where nothing changed writes no file. The files
/// are made read-only after the first scan, so a write would be an error.
#[test]
fn req_asset_016_a_scan_with_no_change_writes_no_file() {
    let (folder, assets) = content();
    let first = scan(folder.path()).expect("the first scan");
    let metadata: Vec<PathBuf> = assets.iter().map(vmeta_path_for).collect();
    let before: Vec<Vec<u8>> = metadata
        .iter()
        .map(|file| fs::read(file).expect("read"))
        .collect();
    let read_only = |file: &PathBuf, on: bool| {
        let mut permissions = fs::metadata(file).expect("the file is there").permissions();
        permissions.set_readonly(on);
        fs::set_permissions(file, permissions).expect("the permissions are set");
    };
    for file in &metadata {
        read_only(file, true);
    }

    let second = scan(folder.path());

    for file in &metadata {
        read_only(file, false);
    }
    let second = second.expect("the second scan writes nothing");
    let after: Vec<Vec<u8>> = metadata
        .iter()
        .map(|file| fs::read(file).expect("read"))
        .collect();
    assert_eq!(before, after);
    assert_eq!((first.len(), second.len()), (3, 3));
    for name in ["wood.png", "hero.glb", "levels/one.vscene"] {
        let guid = |registry: &AssetRegistry| registry.get_by_path(name).map(|entry| entry.guid);
        assert!(guid(&first).is_some(), "{name}");
        assert_eq!(guid(&first), guid(&second), "{name}");
    }
    // The first scan wrote JSON.
    let text = String::from_utf8(before[0].clone()).expect("text");
    assert!(
        text.starts_with("{\n  \"schema_version\": 1,\n  \"guid\": \""),
        "{text}"
    );
}

/// Criteria 3 and 4: a file that is not the JSON of a `.vmeta` is an error that names the
/// file. The TOML of before is such a file. The file stays as it is, so the asset gets no
/// new GUID.
#[test]
fn req_asset_016_a_file_that_is_not_this_json_is_an_error_that_names_it() {
    let cut = &wood().to_json().expect("as text")[..60];
    let cases = [
        ("the TOML of before", TOML_OF_BEFORE),
        ("JSON that is cut short", cut),
        ("JSON of another kind", r#"{ "name": "wood" }"#),
        ("an empty file", ""),
    ];
    for (what, content) in cases {
        let (folder, assets) = content_with(content);
        let file = vmeta_path_for(&assets[0]);

        let loaded = VMeta::load(&file);
        let made = load_or_create_vmeta(&assets[0], AssetTypeId::Texture2D);
        let scanned = scan(folder.path());

        let Err(VMetaError::ParseFailed { path, .. }) = &loaded else {
            panic!("{what}: {loaded:?}");
        };
        assert_eq!(path, &file, "{what}");
        assert!(
            matches!(made, Err(VMetaError::ParseFailed { .. })),
            "{what}: {made:?}"
        );
        let text = scanned
            .err()
            .unwrap_or_else(|| panic!("{what}: the scan passed"));
        assert!(text.contains("wood.png.vmeta"), "{what}: {text}");
        let left = fs::read_to_string(&file).expect("the file is still there");
        assert_eq!(left, content, "{what}: the file was written again");
    }
}

/// The folder of [`content`], where the picture has a `.vmeta` with the given content.
fn content_with(vmeta: &str) -> (TempDir, Vec<PathBuf>) {
    let (folder, assets) = content();
    fs::write(vmeta_path_for(&assets[0]), vmeta).expect("the metadata is written");
    (folder, assets)
}
