//! The program of the engine that builds a pack of scenes (REQ-SCENE-026, criterion 9).
//! Each test runs the program in a folder of its own, with scene files on the disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument, SceneSources};
use vibe_engine::{build_scene_pack_files, component_registry, ScenePack, ScenePackSettings};

const ONE: &str = "levels/one.vscene";
const TWO: &str = "levels/two.vscene";
const TREE: &str = "props/tree.vscene";
/// A scene with a component type that the engine does not have.
const ODD: &str = "levels/odd.vscene";

fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(Uuid::from_u128(number), name)
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = Uuid::from_u128(1000);
    scene.entities = entities;
    scene
}

/// The folder of a game: a level with an instance of a tree, a second level with a body,
/// the tree, and a level with a component of the game.
struct Game(PathBuf);

impl Game {
    fn new(test: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("the old folder is removed");
        }
        let game = Self(folder);
        let maple = entity(2, "Maple").with_instance(TREE);
        let floor = with(entity(1, "Floor"), "RigidBody", json!("Static"));
        let bird = with(entity(1, "Bird"), "Wings", json!({ "span": 2 }));
        game.write(ONE, &scene("One", vec![entity(1, "Hero"), maple]));
        game.write(TWO, &scene("Two", vec![floor]));
        game.write(TREE, &scene("Tree", vec![entity(11, "Trunk")]));
        game.write(ODD, &scene("Odd", vec![bird]));
        game
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, scene: &SceneDocument) {
        let file = self.path(name);
        fs::create_dir_all(file.parent().expect("a scene is in a folder")).expect("the folder");
        scene.save(&file).expect("the scene is written");
    }

    /// Runs the program in the folder of the game.
    fn run(&self, arguments: &[&str]) -> Ran {
        let program = env!("CARGO_BIN_EXE_vibe-scene-pack");
        let output = Command::new(program)
            .current_dir(&self.0)
            .args(arguments)
            .output()
            .expect("the program runs");
        Ran::of(output)
    }

    /// The bytes of a file of the game, and `None` when it is not there.
    fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.path(name)).ok()
    }

    /// The files of a folder of the game, sorted.
    fn files(&self, folder: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.path(folder)) else {
            return Vec::new();
        };
        let name = |entry: fs::DirEntry| entry.file_name().to_string_lossy().into_owned();
        let mut names: Vec<String> = entries.flatten().map(name).collect();
        names.sort();
        names
    }
}

/// What a run of the program gave.
struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Ran {
    fn of(output: Output) -> Self {
        Self {
            code: output.status.code(),
            out: String::from_utf8(output.stdout).expect("the output is text"),
            err: String::from_utf8(output.stderr).expect("the errors are text"),
        }
    }
}

/// When a file was last written.
fn time(file: &Path) -> std::time::SystemTime {
    let data = fs::metadata(file).expect("the file is there");
    data.modified().expect("the time of the file")
}

/// The pack is the one that a game gets from the function with the registry of the engine,
/// byte for byte, and a game reads it: each scene under its name, with the entities of its
/// instances.
#[test]
fn req_scene_026_the_program_builds_the_pack_of_the_function() {
    let game = Game::new("scene_026_program_builds");
    fs::create_dir_all(game.path("out")).expect("the folder of the pack");

    let ran = game.run(&["--pack", "out/scenes.vpack", TWO, ONE]);

    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let root = game.0.clone();
    let sources = SceneSources::new(move |path| SceneDocument::load(root.join(path)));
    let (pack, index) = (game.path("by_hand.vpack"), game.path("by_hand.vidx"));
    let settings = ScenePackSettings::default();
    let registry = component_registry();
    build_scene_pack_files(&[TWO, ONE], &sources, &registry, settings, &pack, &index)
        .expect("the function builds the pack");
    assert_eq!(game.bytes("out/scenes.vpack"), game.bytes("by_hand.vpack"));
    assert_eq!(game.bytes("out/scenes.vidx"), game.bytes("by_hand.vidx"));
    assert_eq!(game.files("out"), ["scenes.vidx", "scenes.vpack"]);

    let (pack, index) = (game.path("out/scenes.vpack"), game.path("out/scenes.vidx"));
    let scenes = ScenePack::open_files(&pack, &index, &registry).expect("a game opens the pack");
    let one = scenes.scene(ONE).expect("the pack has the first level");
    let names: Vec<&str> = one.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names.len(),
        3,
        "the hero, the maple and its trunk: {names:?}"
    );
    assert!(scenes.scene(TWO).is_ok());
    assert!(scenes.scene(TREE).is_err(), "only the named scenes are in");
}

/// The program says what it did: a line for each scene and one for the pack.
#[test]
fn req_scene_026_the_program_prints_each_scene_and_the_pack() {
    let game = Game::new("scene_026_program_prints");

    let first = game.run(&["--pack", "scenes.vpack", "--index", "names.vidx", TWO, ONE]);
    let written = time(&game.path("scenes.vpack"));
    let second = game.run(&["--pack", "scenes.vpack", "--index", "names.vidx", TWO, ONE]);

    assert_eq!((first.code, second.code), (Some(0), Some(0)));
    let lines: Vec<&str> = first.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", first.out);
    assert_eq!(lines[0], format!("{ONE}: built"));
    assert_eq!(lines[1], format!("{TWO}: built"));
    assert!(lines[2].contains("scenes.vpack") && lines[2].contains("2 scenes"));
    assert!(lines[2].ends_with("written"), "{}", lines[2]);
    assert_eq!(first.err, "");
    assert!(
        game.bytes("names.vidx").is_some(),
        "the index has the given name"
    );
    // Nothing changed, so the second run leaves the two files (REQ-ASSET-012).
    let last = second.out.lines().last().expect("a line for the pack");
    assert!(last.ends_with("as it was"), "{last}");
    assert_eq!(time(&game.path("scenes.vpack")), written);
}

/// Criterion 5: a scene that is not valid stops the program with a code of its own and
/// the name of the scene, and the pack that was there stays.
#[test]
fn req_scene_026_the_program_stops_for_a_scene_that_is_not_valid() {
    let game = Game::new("scene_026_program_not_valid");
    let good = game.run(&["--pack", "scenes.vpack", ONE]);
    assert_eq!(good.code, Some(0), "{}", good.err);
    let before = (game.bytes("scenes.vpack"), game.bytes("scenes.vidx"));

    let missing = game.run(&["--pack", "scenes.vpack", ONE, "levels/none.vscene"]);
    fs::write(game.path(TREE), "{ not a scene").expect("the tree is damaged");
    let damaged = game.run(&["--pack", "scenes.vpack", ONE]);

    assert_eq!((missing.code, damaged.code), (Some(1), Some(1)));
    assert!(
        missing.err.contains("levels/none.vscene"),
        "{}",
        missing.err
    );
    assert!(damaged.err.contains(ONE), "{}", damaged.err);
    assert_eq!((missing.out.as_str(), damaged.out.as_str()), ("", ""));
    let after = (game.bytes("scenes.vpack"), game.bytes("scenes.vidx"));
    assert!(before == after, "the pack is not as it was");
    assert_eq!(
        game.files(""),
        ["levels", "props", "scenes.vidx", "scenes.vpack"]
    );
}

/// Criterion 6: a warning is printed with its scene and the pack is written; with the
/// setting, the program stops and writes nothing.
#[test]
fn req_scene_026_the_program_prints_warnings_and_can_stop_for_them() {
    let game = Game::new("scene_026_program_warnings");

    let loose = game.run(&["--pack", "loose.vpack", ODD, TWO]);
    let strict = game.run(&["--pack", "strict.vpack", "--warnings-are-errors", ODD, TWO]);

    assert_eq!(loose.code, Some(0), "{}", loose.err);
    let warnings: Vec<&str> = loose.err.lines().collect();
    assert_eq!(warnings.len(), 1, "{}", loose.err);
    assert!(warnings[0].starts_with("warning: "), "{}", warnings[0]);
    assert!(warnings[0].contains(ODD) && warnings[0].contains("Wings"));
    assert!(game.bytes("loose.vpack").is_some());

    assert_eq!(strict.code, Some(1));
    assert!(
        strict.err.contains(ODD) && strict.err.contains("Wings"),
        "{}",
        strict.err
    );
    assert_eq!(strict.out, "");
    assert!(game.bytes("strict.vpack").is_none() && game.bytes("strict.vidx").is_none());
}

/// Arguments that are wrong end the program with another code than a build that failed,
/// say what is wrong and how the program is called, and write nothing.
#[test]
fn req_scene_026_the_program_refuses_arguments_that_are_wrong() {
    let game = Game::new("scene_026_program_arguments");
    let wrong: [(&[&str], &str); 7] = [
        (&[], "--pack"),
        (&[ONE], "--pack"),
        (&["--pack", "scenes.vpack"], "scene"),
        (&[ONE, "--pack"], "--pack"),
        (&["--pack", "a.vpack", "--pack", "b.vpack", ONE], "--pack"),
        (&["--pack", "scenes.vpack", "--fast", ONE], "--fast"),
        (&["--pack", "scenes.vpack", "--every-scene", ONE], "--kept"),
    ];

    for (arguments, word) in wrong {
        let ran = game.run(arguments);
        assert_eq!(ran.code, Some(2), "{arguments:?}: {}", ran.err);
        assert!(ran.err.contains(word), "{arguments:?}: {}", ran.err);
        assert!(ran.err.contains("Usage:"), "{arguments:?}: {}", ran.err);
        assert_eq!(ran.out, "", "{arguments:?}");
    }
    assert_eq!(game.files(""), ["levels", "props"]);

    let help = game.run(&["--pack", "scenes.vpack", ONE, "--help"]);
    assert_eq!(help.code, Some(0));
    assert!(help.out.contains("Usage:") && help.out.contains("--warnings-are-errors"));
    assert_eq!(help.err, "");
    assert_eq!(game.files(""), ["levels", "props"]);
}

/// With a folder for what was built (REQ-SCENE-030), a second run builds only the scene
/// that changed, and the program can be told to build every scene.
#[test]
fn req_scene_026_the_program_keeps_what_it_built() {
    let game = Game::new("scene_026_program_keeps");
    let arguments = ["--pack", "scenes.vpack", "--kept", "kept", ONE, TWO];

    let first = game.run(&arguments);
    game.write(
        TWO,
        &scene("Two", vec![entity(1, "Floor"), entity(2, "Wall")]),
    );
    let second = game.run(&arguments);
    let every = game.run(&[&arguments[..], &["--every-scene"]].concat());

    for ran in [&first, &second, &every] {
        assert_eq!(ran.code, Some(0), "{}", ran.err);
    }
    let lines = |ran: &Ran| -> Vec<String> { ran.out.lines().take(2).map(String::from).collect() };
    assert_eq!(
        lines(&first),
        [format!("{ONE}: built"), format!("{TWO}: built")]
    );
    assert_eq!(
        lines(&second),
        [format!("{ONE}: kept"), format!("{TWO}: built")]
    );
    assert_eq!(
        lines(&every),
        [format!("{ONE}: built"), format!("{TWO}: built")]
    );
    assert!(
        !game.files("kept").is_empty(),
        "the folder has what was built"
    );
}

/// REQ-SCENE-055, criterion 6: the program prints the units of each scene only when it is
/// asked to, and its other lines stay as they are.
#[test]
fn req_scene_055_the_program_prints_the_units_when_asked() {
    let game = Game::new("scene_055_program_units");

    let plain = game.run(&["--pack", "plain.vpack", ONE, TWO]);
    let asked = game.run(&["--pack", "asked.vpack", "--units", ONE, TWO]);

    assert_eq!(
        (plain.code, asked.code),
        (Some(0), Some(0)),
        "{}",
        asked.err
    );
    assert!(!plain.out.contains("units of"), "{}", plain.out);
    let of_units = |line: &&str| line.starts_with("units of ") || line.starts_with("  ");
    let (units, rest): (Vec<&str>, Vec<&str>) = asked.out.lines().partition(of_units);
    assert_eq!(
        rest.join("\n"),
        plain.out.trim_end().replace("plain", "asked")
    );
    assert_eq!(
        game.bytes("asked.vpack"),
        game.bytes("plain.vpack"),
        "the same pack"
    );
    let maple = Uuid::from_u128(2);
    assert_eq!(
        units,
        [
            "units of levels/one.vscene: 2 units, 3 entities, the largest has 2".to_owned(),
            format!("  tree Maple ({maple}): 2 entities"),
            "units of levels/two.vscene: 1 unit, 1 entity, the largest has 1".to_owned(),
            format!("  tree Floor ({}): 1 entity", Uuid::from_u128(1)),
        ]
    );
}
