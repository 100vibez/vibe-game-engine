//! Assets with the same content in one pack (REQ-ASSET-012): the bytes are written once, and
//! every name finds them. A file that is named in two ways, by a path under the asset root and
//! by an absolute path, is such a case (issue #1370).

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, guid_of_name, read_model, AssetPackReport,
    AssetReader, AssetRoot, IndexReader,
};

const WALL: &str = "textures/wall.png";
const KING: &str = "models/king.glb";

/// Bytes in no order, which do not compress, so that the size of a pack shows how many times
/// they are in it.
fn noise(seed: u32) -> Vec<u8> {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    (0..20_000).map(|_| next()).collect()
}

/// A game in a temporary folder: the asset root `Game` with a picture and a model, a picture
/// in `Elsewhere` beside it, and the files of its pack.
struct Game {
    folder: tempfile::TempDir,
}

impl Game {
    fn new() -> Self {
        let game = Self {
            folder: tempfile::tempdir().expect("a temporary folder"),
        };
        game.write("Game/textures/wall.png", &noise(1));
        game.write("Elsewhere/logo.png", &noise(2));
        let king = br#"{"asset":{"version":"2.0"},"materials":[{"name":"gold"}]}"#;
        game.write("Game/models/king.glb", king);
        game
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// The absolute path of a file, as a scene names it.
    fn absolute(&self, name: &str) -> String {
        let file = self.file(name);
        file.to_str().expect("the path is text").to_owned()
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let file = self.file(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, bytes).expect("the file is written");
    }

    fn root(&self) -> AssetRoot {
        AssetRoot::new(self.file("Game"))
    }

    fn build(&self, names: &[&str]) -> AssetPackReport {
        let (pack, index) = (self.file("game.vpack"), self.file("game.vidx"));
        let reader = AssetReader::default();
        let built = build_asset_pack_files(&self.root(), &reader, names, &pack, &index);
        built.expect("the pack is built")
    }

    /// The pack and the index of a build from nothing, in memory.
    fn built_from_nothing(&self, names: &[&str]) -> (Vec<u8>, Vec<u8>) {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let reader = AssetReader::default();
        build_asset_pack(&self.root(), &reader, names, &mut pack, &mut index)
            .expect("the pack is built");
        (pack.into_inner(), index)
    }

    /// The bytes of the pack file and of the index file.
    fn files(&self) -> (Vec<u8>, Vec<u8>) {
        let read = |name| fs::read(self.file(name)).expect("the file is read");
        (read("game.vpack"), read("game.vidx"))
    }

    /// The reader of the pack for a build that is in `folder`.
    fn reader_in(&self, folder: &Path) -> AssetReader {
        let (pack, index) = (self.file("game.vpack"), self.file("game.vidx"));
        let opened = AssetReader::of_pack_files(pack, index, &AssetRoot::new(folder));
        opened.expect("the pack opens")
    }
}

/// How many places of the pack the entries of an index have.
fn places(index: &[u8], names: &[&str]) -> usize {
    let index = IndexReader::load(index).expect("the index is read");
    let place = |name: &&str| index.get(&guid_of_name(name)).expect("an entry").offset;
    let mut places: Vec<u64> = names.iter().map(place).collect();
    places.sort_unstable();
    places.dedup();
    places.len()
}

/// A picture outside the root that is named by `..` and by its absolute path, and one under
/// the root that is named by its path and by its absolute path: each name is in the pack, the
/// bytes of each file are in it once, and each name gives them.
#[test]
fn req_asset_012_a_file_of_two_names_is_written_once() {
    let game = Game::new();
    let (logo, wall) = (
        game.absolute("Elsewhere/logo.png"),
        game.absolute("Game/textures/wall.png"),
    );
    let names = [WALL, wall.as_str(), "../Elsewhere/logo.png", logo.as_str()];

    let report = game.build(&names);

    assert_eq!(report.names.len(), 4, "{:?}", report.names);
    assert_eq!(report.bytes, 40_000, "the bytes of two files");
    let (pack, index) = game.files();
    assert_eq!(places(&index, &names), 2);
    assert!(pack.len() < 45_000, "a pack of {} bytes", pack.len());
    let root = AssetRoot::new("/moved/Build");
    let reader = game.reader_in(root.folder());
    for (name, bytes) in names.iter().zip([noise(1), noise(1), noise(2), noise(2)]) {
        let read = reader.read(root.file_of(name));
        assert!(read.expect("the asset") == bytes, "{name}");
    }
}

/// The content of a model in a pack is its form, so a model of two names is there once too.
#[test]
fn req_asset_012_a_model_of_two_names_is_written_once() {
    let game = Game::new();
    let king = game.absolute("Game/models/king.glb");
    let names = [KING, king.as_str()];

    game.build(&names);

    assert_eq!(places(&game.files().1, &names), 1);
    let root = AssetRoot::new("/moved/Build");
    let reader = game.reader_in(root.folder());
    for name in names {
        let model = read_model(&reader, root.file_of(name)).expect("the model is read");
        assert_eq!(model.materials[0].name.as_deref(), Some("gold"), "{name}");
    }
}

/// Criteria 5 and 6 with a file of two names: a second build writes nothing, and a build after
/// a change gives the bytes of a build from nothing.
#[test]
fn req_asset_012_a_file_of_two_names_is_kept_and_changes_as_one() {
    let game = Game::new();
    let wall = game.absolute("Game/textures/wall.png");
    let names = [KING, WALL, wall.as_str()];

    let first = game.build(&names);
    let again = game.build(&names);
    game.write("Game/models/king.glb", br#"{"asset":{"version":"2.0"}}"#);
    let model_changed = game.build(&names);
    let same = game.files() == game.built_from_nothing(&names);
    assert!(same, "not the pack from nothing");
    game.write("Game/textures/wall.png", &noise(3));
    let picture_changed = game.build(&names);
    let same = game.files() == game.built_from_nothing(&names);
    assert!(same, "not the pack from nothing");

    assert!(first.written && !again.written);
    assert_eq!(again.kept.len(), 3);
    assert_eq!(model_changed.kept, [wall.as_str(), WALL]);
    assert_eq!(picture_changed.kept, [KING]);
}

/// The build is put in a folder above a file that a scene names by its absolute path. The
/// file is asked for by a path under the root of the build, and the pack has it under its
/// absolute name.
#[test]
fn req_asset_013_an_absolute_name_is_found_when_the_build_is_above_the_file() {
    let game = Game::new();
    let logo = game.absolute("Elsewhere/logo.png");
    game.build(&[WALL, logo.as_str()]);

    let above = game.folder.path();
    let reader = game.reader_in(above);

    let read = reader.read(AssetRoot::new(above).file_of(&logo));
    assert!(read.expect("the asset") == noise(2));
    let read = reader.read(AssetRoot::new(above).file_of(WALL));
    assert!(read.expect("the asset") == noise(1));
    // A name that the pack does not have is still told by its path under the root.
    let error = reader.read(above.join("Elsewhere/other.png"));
    let error = error.expect_err("not in the pack").to_string();
    assert!(error.contains("no asset 'Elsewhere/other.png'"), "{error}");
}

/// A project has an asset whose name is the rest of an absolute name after the folder of the
/// build. The reader is asked for one file for both, and gives the asset of the project
/// (ADR-0034, amendment of 2026-12-26).
#[test]
fn req_asset_013_a_name_under_the_root_comes_before_an_absolute_name() {
    let game = Game::new();
    game.write("Game/Elsewhere/logo.png", &noise(4));
    let logo = game.absolute("Elsewhere/logo.png");
    game.build(&["Elsewhere/logo.png", logo.as_str()]);

    let above = AssetRoot::new(game.folder.path());
    let reader = game.reader_in(above.folder());

    for name in ["Elsewhere/logo.png", logo.as_str()] {
        let read = reader.read(above.file_of(name)).expect("the asset");
        assert!(read == noise(4), "{name}: not the asset of the project");
    }
    // A build that does not lie above the file gives each name its own.
    let moved = AssetRoot::new("/moved/Build");
    let reader = game.reader_in(moved.folder());
    let read = |name: &str| reader.read(moved.file_of(name)).expect("the asset");
    assert!(read("Elsewhere/logo.png") == noise(4));
    assert!(read(&logo) == noise(2));
}
