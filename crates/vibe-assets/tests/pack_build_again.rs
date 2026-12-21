//! A build of a pack of assets over the pack of an earlier build (REQ-ASSET-012, criterion
//! 6): nothing is written when nothing changed, and what did not change is taken from the
//! pack that is there. The asset root and the pack are in temporary folders.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use vibe_assets::{
    build_asset_pack, build_asset_pack_files, read_model, AssetPackReport, AssetReader, AssetRoot,
    GltfLoader,
};

const WALL: &str = "textures/wall.png";
const KING: &str = "models/king.glb";
const README: &str = "notes/readme.txt";
/// A model file with one material of the name `material`. The build step reads a model, so the
/// file has to be one.
fn model(material: &str) -> Vec<u8> {
    format!(r#"{{"asset":{{"version":"2.0"}},"materials":[{{"name":"{material}"}}]}}"#).into_bytes()
}

/// The names in the order of a pack.
const ALL: [&str; 3] = [KING, README, WALL];

/// A game: its asset root with three files, and the folder of its pack.
struct Game {
    root: tempfile::TempDir,
    out: tempfile::TempDir,
}

impl Game {
    fn new() -> Self {
        let game = Self {
            root: tempfile::tempdir().expect("a temporary folder"),
            out: tempfile::tempdir().expect("a temporary folder"),
        };
        game.write(WALL, &[7; 5000]);
        game.write(KING, &model("a model"));
        game.write(README, b"");
        game
    }

    /// Writes the file of an asset under the root.
    fn write(&self, name: &str, bytes: &[u8]) {
        let file = self.root.path().join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, bytes).expect("the file is written");
    }

    fn pack(&self) -> PathBuf {
        self.out.path().join("game.vpack")
    }

    fn index(&self) -> PathBuf {
        self.out.path().join("game.vidx")
    }

    /// Builds the pack of the names over the two files that are there.
    fn build(&self, names: &[&str]) -> AssetPackReport {
        let root = AssetRoot::new(self.root.path());
        let reader = AssetReader::default();
        let built = build_asset_pack_files(&root, &reader, names, &self.pack(), &self.index());
        built.expect("the pack is built")
    }

    /// The bytes of the pack file and of the index file.
    fn files(&self) -> (Vec<u8>, Vec<u8>) {
        let read = |file: PathBuf| fs::read(file).expect("the file is read");
        (read(self.pack()), read(self.index()))
    }

    /// The pack and the index of a build from nothing of the names, in memory.
    fn built_from_nothing(&self, names: &[&str]) -> (Vec<u8>, Vec<u8>) {
        let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
        let root = AssetRoot::new(self.root.path());
        let reader = AssetReader::default();
        let built = build_asset_pack(&root, &reader, names, &mut pack, &mut index);
        let report = built.expect("the pack is built");
        assert!(report.written && report.kept.is_empty());
        (pack.into_inner(), index)
    }

    /// Builds over the files that are there, checks that the two files are those of a
    /// build from nothing, and returns whether they were written and what was kept.
    fn build_checked(&self, names: &[&str], when: &str) -> (bool, Vec<String>) {
        let report = self.build(names);
        assert!(
            self.files() == self.built_from_nothing(names),
            "{when}: not the pack from nothing"
        );
        (report.written, report.kept)
    }

    /// Whether the pack gives the bytes of the file of each name, and for a model the model of
    /// its file (REQ-ASSET-018).
    fn reads_right(&self, names: &[&str]) -> bool {
        let root = AssetRoot::new("");
        let opened = AssetReader::of_pack_files(self.pack(), self.index(), &root);
        let Ok(pack) = opened else {
            return false;
        };
        names.iter().all(|name| {
            let file = self.root.path().join(name);
            if *name == KING {
                let source = GltfLoader::load_from_file(&file).expect("the model is read");
                return read_model(&pack, name).is_ok_and(|read| read == source);
            }
            let file = fs::read(file).expect("the file is read");
            pack.read(name).is_ok_and(|read| read == file)
        })
    }
}

fn times(game: &Game) -> [SystemTime; 2] {
    [game.pack(), game.index()].map(|file| {
        let found = fs::metadata(file).expect("the file is there");
        found.modified().expect("the time of the file")
    })
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// Criterion 6: a second build with nothing changed writes nothing. The two files keep
/// their bytes and their times, and no other file is made. A file of an asset with a new
/// time and the same content is not a change.
#[test]
fn req_asset_012_a_second_build_with_nothing_changed_writes_nothing() {
    let game = Game::new();

    let first = game.build(&ALL);
    let (files, written_at) = (game.files(), times(&game));
    let second = game.build(&[WALL, README, KING, "./models//king.glb"]);
    game.write(WALL, &[7; 5000]);
    let third = game.build(&ALL);

    assert!(first.written && first.kept.is_empty());
    for again in [&second, &third] {
        assert!(!again.written);
        assert_eq!(again.kept, names(&ALL));
        assert_eq!(
            (&again.names, again.build_id),
            (&first.names, first.build_id)
        );
    }
    assert!(game.files() == files, "the two files are not as they were");
    assert_eq!(times(&game), written_at);
    assert_eq!(
        fs::read_dir(game.out.path()).expect("the folder").count(),
        2
    );
}

/// Criterion 6: when the content of one file changed, the pack is written again with the
/// bytes of a build from nothing. The assets that did not change are taken from the pack
/// that was there.
#[test]
fn req_asset_012_an_asset_is_written_again_when_its_content_changed() {
    let game = Game::new();
    game.build(&ALL);

    game.write(KING, &model("a modem"));
    let changed = game.build_checked(&ALL, "one file changed");
    let nothing = game.build_checked(&ALL, "nothing changed");
    game.write(KING, &model("a model, and more of it"));
    let longer = game.build_checked(&ALL, "one file is longer");

    assert_eq!(changed, (true, names(&[README, WALL])));
    assert_eq!(nothing, (false, names(&ALL)));
    assert_eq!(longer, (true, names(&[README, WALL])));
}

/// Criterion 6, with criterion 5: after each change of a list of changes, the two files
/// are those of a build from nothing: a name that is left out and comes back, a file that
/// changes while it is not named, and content that goes back to what it was.
#[test]
fn req_asset_012_after_any_changes_the_pack_is_the_one_of_a_build_built_from_nothing() {
    let game = Game::new();
    let mut done = Vec::new();
    let mut build = |names: &[&str], when: &str| {
        let (written, kept) = game.build_checked(names, when);
        done.push((written, kept.len()));
    };

    build(&ALL, "the first build");
    build(&[KING, WALL], "a name is left out");
    game.write(README, b"read me");
    build(&[KING, WALL], "a file that is not named changed");
    build(&ALL, "the name is back");
    game.write(WALL, &[8; 5000]);
    game.write(KING, &model("another model"));
    build(&ALL, "two files changed");
    game.write(WALL, &[7; 5000]);
    build(&ALL, "one file is as at first");
    build(&[], "no name");
    build(&ALL, "every name again");

    let expected = [
        (true, 0),
        (true, 2),
        (false, 2),
        (true, 2),
        (true, 1),
        (true, 2),
        (true, 0),
        (true, 0),
    ];
    assert_eq!(done, expected);
}

/// Changes one byte of a file.
fn damage(file: &Path, place: usize) {
    let mut bytes = fs::read(file).expect("the file is read");
    bytes[place] ^= 0xff;
    fs::write(file, bytes).expect("the file is written");
}

/// A build that keeps too much shows old or broken data. Every byte of the pack and of the
/// index is damaged in turn before a build with nothing changed: the pack that is there
/// after the build gives the bytes of every file.
#[test]
fn req_asset_012_a_damaged_pack_gives_a_pack_that_reads_right() {
    let game = Game::new();
    game.build(&ALL);
    let (pack, index) = game.files();
    let mut written = 0;

    let places = (0..pack.len()).map(|place| (game.pack(), place));
    let places = places.chain((0..index.len()).map(|place| (game.index(), place)));
    for (file, place) in places {
        fs::write(game.pack(), &pack).expect("the pack is put back");
        fs::write(game.index(), &index).expect("the index is put back");
        damage(&file, place);

        let report = game.build(&ALL);

        let where_ = format!("byte {place} of {}", file.display());
        assert!(
            game.reads_right(&ALL),
            "{where_}: an asset is not read right"
        );
        written += usize::from(report.written);
    }

    // Most bytes are of a header, of the index or of the bytes of an asset.
    let tries = pack.len() + index.len();
    assert!(
        written * 2 > tries,
        "{written} of {tries} damaged packs were written again"
    );
}

/// The same when a file changed too: with any one byte of the old pack damaged, the new
/// pack is the one of a build from nothing, so nothing damaged is taken into it.
#[test]
fn req_asset_012_damaged_bytes_are_not_taken_into_the_next_pack() {
    let game = Game::new();
    game.build(&ALL);
    let (pack, index) = game.files();
    game.write(KING, &model("a modem"));
    let from_nothing = game.built_from_nothing(&ALL);
    let mut kept = 0;

    for place in 0..pack.len() {
        fs::write(game.pack(), &pack).expect("the pack is put back");
        fs::write(game.index(), &index).expect("the index is put back");
        damage(&game.pack(), place);

        let report = game.build(&ALL);

        assert!(report.written);
        assert!(
            game.files() == from_nothing,
            "byte {place}: not the pack from nothing"
        );
        kept += report.kept.len();
    }

    // The two assets that did not change are taken from most of the damaged packs.
    assert!(
        kept > pack.len(),
        "{kept} assets were kept in {} builds",
        pack.len()
    );
}

/// The time of one run, in milliseconds.
fn ms(run: impl FnOnce() -> AssetPackReport) -> (f64, AssetPackReport) {
    let start = std::time::Instant::now();
    let report = run();
    (start.elapsed().as_secs_f64() * 1000.0, report)
}

/// Builds a pack of 32 files of 1 MiB three times: from nothing, with nothing changed, and
/// with one file changed. `content` gives the bytes of a file for a number.
fn time_of_builds(kind: &str, content: impl Fn(u32) -> Vec<u8>) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("asset_012_time");
    let _gone = fs::remove_dir_all(&folder);
    let (root, out) = (folder.join("root"), folder.join("out"));
    fs::create_dir_all(root.join("data")).expect("the root is made");
    fs::create_dir_all(&out).expect("the folder of the pack is made");
    let names: Vec<String> = (0..32)
        .map(|number| format!("data/{number:02}.bin"))
        .collect();
    for (number, name) in (0..).zip(&names) {
        fs::write(root.join(name), content(number)).expect("the file is written");
    }
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let build = || {
        let (root, reader) = (AssetRoot::new(&root), AssetReader::default());
        let built = build_asset_pack_files(&root, &reader, &names, &pack, &index);
        built.expect("the pack is built")
    };

    let (from_nothing, first) = ms(build);
    let (nothing_changed, second) = ms(build);
    fs::write(root.join(&names[7]), content(99)).expect("one file changes");
    let (one_changed, third) = ms(build);
    let size = fs::metadata(&pack).expect("the pack").len();
    fs::remove_dir_all(&folder).expect("the folder is removed");

    assert!(first.written && !second.written && third.written);
    assert_eq!(
        (first.kept.len(), second.kept.len(), third.kept.len()),
        (0, 32, 31)
    );
    println!(
        "32 files of 1 MiB of {kind}, a pack of {size} bytes: from nothing {from_nothing:.0} ms, \
         nothing changed {nothing_changed:.0} ms, one file changed {one_changed:.0} ms"
    );
}

/// How long a build over the pack of an earlier build takes, against a build from nothing,
/// for bytes without order and for text. It sets no limit. The files are on the disk,
/// under the target folder. Run it with
/// `cargo test --release -p vibe-assets --test pack_build_again -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn req_asset_012_time_of_a_build_over_the_pack_of_an_earlier_build() {
    // Bytes of 64 values in no order: they compress to about three quarters.
    let noise = |file: u32| -> Vec<u8> {
        let mut state = file.wrapping_add(1);
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8 & 0x3f
        };
        (0..1 << 20).map(|_| next()).collect()
    };
    // Lines of text that are alike, as a scene file has them.
    let text = |file: u32| -> Vec<u8> {
        let line = |number: u32| {
            let place = number.wrapping_mul(2_654_435_761).wrapping_add(file) % 100_000;
            format!("{{ \"id\": {number}, \"position\": [{place}.5, 0.0, {file}.25] }},\n")
        };
        let mut lines: Vec<u8> = (0..)
            .flat_map(|number| line(number).into_bytes())
            .take(1 << 20)
            .collect();
        lines.truncate(1 << 20);
        lines
    };
    time_of_builds("bytes in no order", noise);
    time_of_builds("text", text);
}
