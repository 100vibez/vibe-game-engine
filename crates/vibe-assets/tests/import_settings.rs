//! The import settings that the engine reads beside an asset (REQ-RND-038).

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use vibe_assets::{
    build_asset_pack, guid_of_name, AssetPackError, AssetReader, AssetRoot, AssetStore,
    AssetTypeId, ImportSettings, NormalGreen, VMeta, VMetaError,
};

const WALL: &str = "textures/wall_normal.png";
const WALL_SETTINGS: &str = "textures/wall_normal.png.vmeta";

/// A `.vmeta` file with the import settings `import`, which are JSON.
fn settings(import: &str) -> Vec<u8> {
    let vmeta = VMeta::generate(WALL, AssetTypeId::Texture2D);
    let json = vmeta.to_json().expect("the metadata is written");
    let mut json: serde_json::Value = serde_json::from_str(&json).expect("it is JSON");
    json["import"] = serde_json::from_str(import).expect("the settings are JSON");
    json.to_string().into_bytes()
}

fn reader(files: &[(&str, Vec<u8>)]) -> AssetReader {
    let files: HashMap<String, Vec<u8>> = files
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), bytes.clone()))
        .collect();
    AssetReader::new(move |file: &Path| {
        let found = file.to_str().and_then(|name| files.get(name));
        found.cloned().ok_or_else(|| io::ErrorKind::NotFound.into())
    })
}

fn beside(bytes: Vec<u8>) -> Result<Option<ImportSettings>, VMetaError> {
    ImportSettings::beside(&reader(&[(WALL_SETTINGS, bytes)]), WALL)
}

/// Criteria 2 and 3: the two values are read, and a file without the setting has none.
#[test]
fn req_rnd_038_the_way_green_points_is_read() {
    let green = |import: &str| {
        let settings = beside(settings(import)).expect("the settings are valid");
        settings.expect("there are settings").normal_green
    };

    assert_eq!(
        green(r#"{"normal_green": "down"}"#),
        Some(NormalGreen::Down)
    );
    assert_eq!(green(r#"{"normal_green": "up"}"#), Some(NormalGreen::Up));
    assert_eq!(green(r#"{"srgb": true}"#), None);
    assert_eq!(green("{}"), None);
    let none = ImportSettings::beside(&reader(&[]), WALL);
    assert!(none.expect("a missing file is no error").is_none());
}

/// The setting is written as the word that is read, and is left out when it is not set.
#[test]
fn req_rnd_038_the_way_green_points_is_written() {
    let mut vmeta = VMeta::generate(WALL, AssetTypeId::Texture2D);
    let json = vmeta.to_json().expect("the metadata is written");
    assert!(!json.contains("normal_green"), "{json}");

    vmeta.import.normal_green = Some(NormalGreen::Down);
    let json = vmeta.to_json().expect("the metadata is written");

    assert!(json.contains(r#""normal_green": "down""#), "{json}");
    let read = VMeta::from_json(&json).expect("it is read back");
    assert_eq!(read.import.normal_green, Some(NormalGreen::Down));
}

/// Criterion 4: another value, a file that is not JSON and one that cannot be read are
/// errors that name the file.
#[test]
fn req_rnd_038_settings_that_are_not_valid_are_an_error_with_the_file() {
    let wrong = [
        settings(r#"{"normal_green": "left"}"#),
        settings(r#"{"normal_green": true}"#),
        b"not JSON".to_vec(),
        vec![0xff, 0xfe],
    ];
    for bytes in wrong {
        let error = beside(bytes).expect_err("the settings are not valid");
        assert!(error.to_string().contains(WALL_SETTINGS), "{error}");
    }

    let refusing = AssetReader::new(|_: &Path| Err(io::ErrorKind::PermissionDenied.into()));
    let error = ImportSettings::beside(&refusing, WALL).expect_err("it cannot be read");
    assert!(error.to_string().contains(WALL_SETTINGS), "{error}");
}

type Pack = (Vec<u8>, Vec<u8>);

fn build(files: &[(&str, Vec<u8>)], names: &[&str]) -> Result<(Vec<String>, Pack), AssetPackError> {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let root = AssetRoot::default();
    let report = build_asset_pack(&root, &reader(files), names, &mut pack, &mut index)?;
    Ok((report.names, (pack.into_inner(), index)))
}

/// Criterion 6: a pack has the settings that the engine reads, also when nobody names them,
/// and no other `.vmeta` file.
#[test]
fn req_rnd_038_a_pack_has_the_settings_that_the_engine_reads() {
    let down = settings(r#"{"normal_green": "down"}"#);
    let files = [
        (WALL, b"a picture".to_vec()),
        (WALL_SETTINGS, down.clone()),
        ("floor.png", b"another picture".to_vec()),
        ("floor.png.vmeta", settings(r#"{"srgb": true}"#)),
    ];

    let (names, (pack, index)) = build(&files, &[WALL, "floor.png"]).expect("the pack is built");

    assert_eq!(names, ["floor.png", WALL, WALL_SETTINGS]);
    let mut store = AssetStore::open(Cursor::new(pack), &index).expect("the pack opens");
    let read = store.load_raw(&guid_of_name(WALL_SETTINGS));
    assert_eq!(read.expect("the settings"), down);
    let (again, _) = build(&files, &[WALL_SETTINGS, WALL]).expect("the pack is built");
    assert_eq!(again, [WALL, WALL_SETTINGS]);
}

/// Criterion 6: settings that are not valid stop the build, with their name.
#[test]
fn req_rnd_038_settings_that_are_not_valid_stop_the_build_of_a_pack() {
    let files = [
        (WALL, b"a picture".to_vec()),
        (WALL_SETTINGS, b"not JSON".to_vec()),
    ];

    let failed = build(&files, &[WALL]);

    let Err(AssetPackError::Asset { name, file, .. }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(
        (name.as_str(), file.as_str()),
        (WALL_SETTINGS, WALL_SETTINGS)
    );
}
