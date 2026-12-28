//! The import settings that the engine reads beside an asset (REQ-RND-038, REQ-RND-041).

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::Path;

use vibe_assets::{
    build_asset_pack, guid_of_name, AssetPackError, AssetReader, AssetRoot, AssetStore,
    AssetTypeId, ImportSettings, NormalBits, NormalGreen, PictureCompression, PictureSettings,
    TextureEdges, TextureFilter, VMeta, VMetaError,
};

const WALL: &str = "textures/wall_normal.png";
const WALL_SETTINGS: &str = "textures/wall_normal.png.vmeta";

/// A `.vmeta` file with the import settings `import`, which are JSON.
fn settings(import: &str) -> Vec<u8> {
    let vmeta = VMeta::generate(AssetTypeId::Texture2D);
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

/// REQ-ASSET-031, criterion 4: the two values are read and written, a file without the setting
/// has none, which means the bits of the file, and there is no third value.
#[test]
fn req_asset_031_the_bits_of_a_normal_map_are_a_setting_of_its_picture() {
    let read =
        |import: &str| beside(settings(import)).map(|settings| settings.map(|s| s.picture()));
    let bits = |import: &str| read(import).expect("valid").expect("settings").normal_bits;
    assert_eq!(bits(r#"{"normal_bits": "eight"}"#), NormalBits::Eight);
    assert_eq!(bits(r#"{"normal_bits": "file"}"#), NormalBits::File);
    assert_eq!(bits("{}"), NormalBits::File);
    assert_eq!(PictureSettings::default().normal_bits, NormalBits::File);
    let error = read(r#"{"normal_bits": "twelve"}"#).expect_err("there is no third value");
    assert!(error.to_string().contains(WALL_SETTINGS), "{error}");

    let mut vmeta = VMeta::generate(AssetTypeId::Texture2D);
    let json = vmeta.to_json().expect("the metadata is written");
    assert!(!json.contains("normal_bits"), "{json}");
    vmeta.import.normal_bits = Some(NormalBits::Eight);
    let json = vmeta.to_json().expect("the metadata is written");
    assert!(json.contains(r#""normal_bits": "eight""#), "{json}");
    let back = VMeta::from_json(&json).expect("it is read back");
    assert_eq!(back.import.normal_bits, Some(NormalBits::Eight));
}

/// The setting is written as the word that is read, and is left out when it is not set.
#[test]
fn req_rnd_038_the_way_green_points_is_written() {
    let mut vmeta = VMeta::generate(AssetTypeId::Texture2D);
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

/// REQ-RND-155, criterion 2: a pack has the sizes at which the levels of a model change.
#[test]
fn req_rnd_155_a_pack_has_the_sizes_of_the_levels_of_a_model() {
    let sizes = settings(r#"{"lod_sizes": [0.4, 0.1]}"#);
    let read: VMeta = serde_json::from_slice(&sizes).expect("the settings are valid");
    assert_eq!(read.import.lod_sizes, Some(vec![0.4, 0.1]));
    let files = [
        ("tree.png", b"a picture".to_vec()),
        ("tree.png.vmeta", sizes.clone()),
    ];
    let (names, (pack, index)) = build(&files, &["tree.png"]).expect("the pack is built");
    assert_eq!(names, ["tree.png", "tree.png.vmeta"]);
    let mut store = AssetStore::open(Cursor::new(pack), &index).expect("the pack opens");
    let read = store.load_raw(&guid_of_name("tree.png.vmeta"));
    assert_eq!(read.expect("the settings"), sizes);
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

/// What the settings `import` say about a picture.
fn picture(import: &str) -> PictureSettings {
    let read = beside(settings(import)).expect("the settings are valid");
    read.expect("there are settings").picture()
}

/// REQ-RND-041, criteria 1 to 5: each setting is read, and what is not said has its default.
#[test]
fn req_rnd_041_the_settings_of_a_texture_are_read() {
    let default = PictureSettings::default();
    let pixel_art = PictureSettings {
        filter: TextureFilter::Nearest,
        edges: TextureEdges::Clamp,
        generate_mips: false,
        compression: PictureCompression::None,
        ..default
    };

    let all =
        r#"{"filter": "nearest", "edges": "clamp", "generate_mips": false, "compression": "none"}"#;
    assert_eq!(picture(all), pixel_art);
    let filter = pixel_art.filter;
    assert_eq!(
        picture(r#"{"filter": "nearest"}"#),
        PictureSettings { filter, ..default }
    );
    let said = r#"{"filter": "linear", "edges": "repeat", "generate_mips": true, "compression": "blocks"}"#;
    assert_eq!(picture(said), default);
    assert_eq!(picture("{}"), default);
    assert_eq!(picture(r#"{"srgb": true, "max_size": 64}"#), default);
}

/// REQ-RND-041: the settings are written as the words that are read.
#[test]
fn req_rnd_041_the_settings_of_a_texture_are_written() {
    let mut vmeta = VMeta::generate(AssetTypeId::Texture2D);
    let json = vmeta.to_json().expect("the metadata is written");
    assert!(json.contains(r#""import": {}"#), "{json}");

    vmeta.import.filter = Some(TextureFilter::Nearest);
    vmeta.import.edges = Some(TextureEdges::Clamp);
    vmeta.import.generate_mips = Some(false);
    vmeta.import.compression = Some(PictureCompression::None);
    let json = vmeta.to_json().expect("the metadata is written");

    for line in [
        r#""filter": "nearest""#,
        r#""edges": "clamp""#,
        r#""generate_mips": false"#,
        r#""compression": "none""#,
    ] {
        assert!(json.contains(line), "{json}");
    }
    let read = VMeta::from_json(&json).expect("it is read back");
    assert_eq!(read.import.picture(), vmeta.import.picture());
}

/// REQ-RND-041, criterion 7: another value is an error that names the file.
#[test]
fn req_rnd_041_a_value_that_is_not_known_is_an_error_with_the_file() {
    for wrong in [
        r#"{"filter": "smooth"}"#,
        r#"{"edges": true}"#,
        r#"{"generate_mips": "no"}"#,
        r#"{"compression": "bc7"}"#,
    ] {
        let error = beside(settings(wrong)).expect_err("the settings are not valid");
        assert!(error.to_string().contains(WALL_SETTINGS), "{error}");
    }
}

/// REQ-RND-041, criterion 8: a pack has the settings that change how a picture is drawn, and
/// not those that say what holds without them.
#[test]
fn req_rnd_041_a_pack_has_the_settings_that_change_a_texture() {
    let names_with = |import: &str| {
        let files = [
            (WALL, b"a picture".to_vec()),
            (WALL_SETTINGS, settings(import)),
        ];
        build(&files, &[WALL]).expect("the pack is built").0
    };

    for import in [
        r#"{"filter": "nearest"}"#,
        r#"{"edges": "clamp"}"#,
        r#"{"generate_mips": false}"#,
        r#"{"compression": "none"}"#,
    ] {
        assert_eq!(names_with(import), [WALL, WALL_SETTINGS], "{import}");
    }
    for import in [
        "{}",
        r#"{"max_size": 64}"#,
        r#"{"filter": "linear", "edges": "repeat", "generate_mips": true, "compression": "blocks"}"#,
    ] {
        assert_eq!(names_with(import), [WALL], "{import}");
    }
}
