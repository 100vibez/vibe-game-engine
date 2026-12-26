//! The list of the game: the assets that no scene names, which the code of the game names
//! for the build step of a pack (REQ-ASSET-012, criteria 2 and 4). The files are in memory.

mod asset_files;
mod sheet_files;

use std::fs;
use std::path::PathBuf;

use asset_files::*;
use sheet_files::{sheet_files, HERO, PICTURE, TEXT};
use vibe_engine::assets::{AssetPackReport, AssetReader, AssetRoot};
use vibe_engine::{SceneAssets, SceneAssetsError};

const STONE: &str = "textures/stone.png";
const WIN: &str = "sounds/win.ogg";
const SAYS: &str = "the code of the game names";

/// A build of the list alone, into a folder of one test.
struct Build {
    files: Files,
    root: AssetRoot,
    out: PathBuf,
}

impl Build {
    fn new(test: &str, files: Files) -> Self {
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        if out.exists() {
            fs::remove_dir_all(&out).expect("the old folder is removed");
        }
        fs::create_dir_all(&out).expect("the folder is made");
        let root = AssetRoot::default();
        Self { files, root, out }
    }

    /// The same build with every file of `names` under the folder `root`.
    fn rooted(test: &str, root: &str, names: &[&str]) -> Self {
        let root = AssetRoot::new(root);
        let files = Files::default();
        let good = sheet_files().reader();
        for name in names {
            let bytes = good.read(name).expect("a file of the tests");
            files.write(&root.file_of(name), bytes);
        }
        let mut build = Self::new(test, files);
        build.root = root;
        build
    }

    fn pack(&self) -> PathBuf {
        self.out.join("game.vpack")
    }

    fn index(&self) -> PathBuf {
        self.out.join("game.vidx")
    }

    fn run(&self, more: &[&str]) -> Result<AssetPackReport, SceneAssetsError> {
        let (reader, none) = (self.files.reader(), SceneAssets::default());
        none.build_pack_files(&self.root, &reader, more, &self.pack(), &self.index())
    }

    /// The error of a build that fails, which writes nothing.
    fn fails(&self, more: &[&str]) -> SceneAssetsError {
        let failed = self.run(more).expect_err("the build fails");
        assert!(!self.pack().exists() && !self.index().exists(), "{more:?}");
        failed
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.out);
    }
}

/// Criterion 2: a model that only the list names comes with the picture that it shows, and a
/// sheet with its picture, as those that a scene names.
#[test]
fn req_asset_012_a_model_and_a_sheet_of_the_list_come_with_their_pictures() {
    let build = Build::new("list_with_pictures", sheet_files());
    build.files.write(WIN, b"a sound".to_vec());

    let built = build.run(&["./models//triangle.gltf", HERO, WIN]);

    let report = built.expect("the pack is built");
    assert_eq!(report.names, [MODEL, WIN, PICTURE, HERO, WOOD]);
}

/// Criterion 4: an asset of the list that cannot be read stops the build with an error that
/// names it and says that the code of the game names it. For a picture of a model or of a
/// sheet of the list, the error names the model or the sheet too.
#[test]
fn req_asset_012_a_missing_asset_of_the_list_says_that_the_code_names_it() {
    let build = Build::new("missing_of_the_list", sheet_files());
    let (bare, torn, blank) = (
        "models/bare.gltf",
        "sprites/torn.vsheet",
        "sprites/blank.vsheet",
    );
    let model = triangle("../textures/missing.png").into_bytes();
    build.files.write(bare, model);
    build.files.write(torn, b"not a sheet".to_vec());
    let sheet = TEXT.replace(PICTURE, MISSING).into_bytes();
    build.files.write(blank, sheet);

    let cases = [
        ("sounds/none.ogg", "sounds/none.ogg"),
        ("models/ghost.glb", "models/ghost.glb"),
        (bare, MISSING),
        ("sprites/none.vsheet", "sprites/none.vsheet"),
        (torn, torn),
        (blank, MISSING),
    ];
    for (listed, unread) in cases {
        let failed = build.fails(&[MODEL, listed]);
        let SceneAssetsError::Listed { name, from, .. } = &failed else {
            panic!("{listed}: {failed:?}");
        };
        assert_eq!((name.as_str(), from.as_str()), (unread, listed));
        let text = failed.to_string();
        let says = text.contains(unread) && text.contains(listed) && text.contains(SAYS);
        assert!(says, "{text}");
    }
}

/// Criterion 4, with REQ-RND-038, criterion 6: settings of an asset of the list that are not
/// valid stop the build with the same error, which names the asset of the list, or the model
/// that shows the picture.
#[test]
fn req_asset_012_settings_of_the_list_that_are_not_valid_say_that_the_code_names_them() {
    let build = Build::new("settings_of_the_list", sheet_files());
    let settings = format!("{WOOD}.vmeta");
    build.files.write(&settings, b"not JSON".to_vec());

    for (listed, from) in [(WOOD, WOOD), (MODEL, MODEL), ("./textures//wood.png", WOOD)] {
        let failed = build.fails(&[STONE, listed]);
        let SceneAssetsError::Listed { name, from: of, .. } = &failed else {
            panic!("{listed}: {failed:?}");
        };
        assert_eq!((name.as_str(), of.as_str()), (settings.as_str(), from));
        assert!(failed.to_string().contains(SAYS), "{failed}");
    }
    // A picture that the list names too is a name of the list, not only of its model.
    let failed = build.fails(&[MODEL, WOOD]);
    let named = matches!(&failed, SceneAssetsError::Listed { from, .. } if from == WOOD);
    assert!(named, "{failed:?}");
}

/// Criterion 2: a name of the list is a path against the asset root, in any spelling that
/// stays under the root. It is in the pack once, and a game in another folder finds it by
/// that path.
#[test]
fn req_asset_012_a_name_of_the_list_is_a_path_against_the_root() {
    let files = [MODEL, WOOD, STONE, HERO, PICTURE];
    let build = Build::rooted("list_against_the_root", "/games/chess", &files);
    let more = [
        "./models//triangle.gltf",
        "sprites\\hero.vsheet",
        "textures/../textures/stone.png",
        STONE,
        MODEL,
    ];

    let report = build.run(&more).expect("the pack is built");

    assert_eq!(report.names, [MODEL, PICTURE, HERO, STONE, WOOD]);
    let moved = AssetRoot::new("/builds/chess");
    let reader = AssetReader::of_pack_files(&build.pack(), &build.index(), &moved);
    let reader = reader.expect("the pack opens");
    let read = reader.read(moved.file_of(STONE)).expect("the picture");
    assert_eq!(read, png());
}

/// Criterion 4: a name of the list that is absolute, begins with a drive or leaves the asset root stops
/// the build, also when its file is under the root, with an error that gives the name as
/// the game gave it, and the root.
#[test]
fn req_asset_012_a_name_of_the_list_that_is_not_a_path_under_the_root_is_refused() {
    let rooted = Build::rooted("list_outside_the_root", "/games/chess", &[WOOD, STONE]);
    let free = Build::new("list_outside_the_folder", sheet_files());
    let names = [
        "/games/chess/textures/wood.png",
        "../chess/textures/wood.png",
        "/games/other/wood.png",
        "../wood.png",
        "textures/../../wood.png",
        "",
        // A drive of Windows, refused on every system: with and without a root after it, and
        // when it is seen only in the one spelling of the name.
        "C:coin.gltf",
        "C:/x.png",
        "z:\\x.png",
        "./C:coin.gltf",
        "textures/../C:coin.gltf",
    ];

    for build in [&rooted, &free] {
        for given in names {
            let failed = build.fails(&[STONE, given]);
            let SceneAssetsError::OutsideTheRoot { name, root } = &failed else {
                panic!("{given}: {failed:?}");
            };
            assert_eq!(
                (name.as_str(), root.as_path()),
                (given, build.root.folder())
            );
            let text = failed.to_string();
            assert!(
                text.contains(&format!("'{given}'")) && text.contains(SAYS),
                "{text}"
            );
        }
    }
    let text = rooted.fails(&["../wood.png"]).to_string();
    assert!(text.contains("'/games/chess'"), "{text}");
    let text = free.fails(&["../wood.png"]).to_string();
    assert!(text.contains("the working directory"), "{text}");
}

/// Criterion 2: a colon is part of a name when it does not follow a single letter at its start,
/// which is how a drive is written.
#[test]
fn req_asset_012_a_name_of_the_list_with_a_colon_is_no_drive() {
    let build = Build::new("list_with_a_colon", sheet_files());
    let names = ["Content/a:b.png", "ab:c.png", "1:c.png"];

    for given in names {
        let failed = build.fails(&[STONE, given]);
        // The name is taken, and its file is not there.
        let SceneAssetsError::Listed { name, .. } = &failed else {
            panic!("{given}: {failed:?}");
        };
        assert_eq!(name, given);
    }
}

/// Criterion 4: a scene in the list stops the build, whether its file is there or not, with
/// an error that says where the scenes of a build come from.
#[test]
fn req_asset_012_a_scene_in_the_list_is_refused() {
    let build = Build::new("scene_in_the_list", sheet_files());
    build.files.write("levels/two.vscene", b"{}".to_vec());

    for given in [
        "levels/two.vscene",
        "levels/NONE.VSCENE",
        "/games/two.vscene",
    ] {
        let failed = build.fails(&[STONE, given]);
        let SceneAssetsError::ListedScene { name } = &failed else {
            panic!("{given}: {failed:?}");
        };
        assert_eq!(name, given);
        let text = failed.to_string();
        assert!(
            text.contains(given) && text.contains("pack of scenes"),
            "{text}"
        );
    }
}
