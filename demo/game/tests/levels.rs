//! The levels are made of the fetched CC0 content (#660, #795): their materials, models and
//! sky are files that `scripts/fetch_demo_content.py` fetches, and a build packs them. Their
//! entities are grouped under parents, the pieces of their puzzles keep colliders of
//! primitives, and their materials show their pictures at their size (REQ-DEMO-003).
//!
//! The content is not kept in git (ADR-0023). The first test reads only the scenes and the
//! manifest of the script, so it runs without the content. The build of the levels needs it:
//!
//! ```text
//! python3 scripts/fetch_demo_content.py
//! cargo test -p vibe-demo --test levels -- --ignored
//! ```

#[path = "levels/archive.rs"]
mod archive;
#[path = "levels/faces.rs"]
mod faces;

use std::path::{Path, PathBuf};

use vibe_demo::{game, FETCHED_CONTENT, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;
use vibe_engine::assets::{read_model, AssetReader, AssetRoot, Model};
use vibe_engine::scene::{EntityData, SceneDocument};

/// The levels of the demo, by their files in the project.
const LEVELS: [&str; 4] = [
    "Content/Scenes/Courtyard.vscene",
    "Content/Scenes/Room.vscene",
    "Content/Scenes/Archive.vscene",
    "Content/Scenes/Tower.vscene",
];

/// The manifest of the fetched content, which lists each file by its path in the folder of
/// the fetched content.
const MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/fetch_demo_content.json"
);

/// The fetched files that the text of a scene names by their identities, by the paths in the
/// project that the names have.
fn fetched_names(level: &str) -> Vec<String> {
    let text =
        std::fs::read_to_string(Path::new(PROJECT_FOLDER).join(level)).expect("the scene is read");
    let start = format!("?path={FETCHED_CONTENT}/");
    let mut names: Vec<String> = text
        .split(start.as_str())
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(|path| format!("{FETCHED_CONTENT}/{path}"))
        .collect();
    names.sort();
    names.dedup();
    names
}

#[test]
fn each_fetched_file_that_a_level_names_is_in_the_manifest() {
    let manifest = std::fs::read_to_string(MANIFEST).expect("the manifest is read");
    for level in LEVELS {
        let names = fetched_names(level);
        for kind in ["/Materials/", "/Models/", "/Sky/"] {
            assert!(
                names.iter().any(|name| name.contains(kind)),
                "{level} names nothing of {kind}: {names:?}"
            );
        }
        for name in &names {
            let path = name.trim_start_matches(&format!("{FETCHED_CONTENT}/"));
            assert!(
                manifest.contains(&format!("\"path\": \"{path}\"")),
                "{level} names {name}, which scripts/fetch_demo_content.json does not fetch"
            );
        }
    }
}

/// Whether the name of a file ends in `.ending`, in any case of its letters.
fn ends_in(name: &str, ending: &str) -> bool {
    let found = Path::new(name).extension();
    found.is_some_and(|found| found.eq_ignore_ascii_case(ending))
}

/// The picture files that a material of a model shows, by their names under `root`. These are
/// the pictures that the engine loads with the model.
fn pictures_shown(model: &Model, root: &Path) -> Vec<String> {
    let shown = model.materials.iter().flat_map(|material| {
        [
            material.base_color_texture_index,
            material.metallic_roughness_texture_index,
            material.normal_texture_index,
            material.emissive_texture_index,
            material.occlusion_texture_index,
            material.transmission_texture_index,
            material.clearcoat_texture_index,
            material.diffuse_transmission_color_texture_index,
            material.diffuse_transmission_texture_index,
        ]
    });
    let files = shown.flatten().filter_map(|index| {
        let file = model.textures.get(index)?.path.as_deref()?;
        let name = file.strip_prefix(root).unwrap_or(file);
        Some(name.to_string_lossy().into_owned())
    });
    let mut names: Vec<String> = files.collect();
    names.sort();
    names.dedup();
    names
}

/// Reads the model `name` from the pack alone and from its source file, checks that the two
/// have the same geometry, and that every picture that the source shows is read from the pack
/// (REQ-ASSET-018, criteria 1, 3 and 4). Returns the names of these pictures.
fn the_pack_has_the_model(pack: &AssetReader, build: &AssetRoot, name: &str) -> Vec<String> {
    let project = AssetRoot::new(PROJECT_FOLDER);
    let source = read_model(&AssetReader::default(), project.file_of(name))
        .unwrap_or_else(|err| panic!("the source of {name} is not read: {err}"));
    let packed = read_model(pack, build.file_of(name))
        .unwrap_or_else(|err| panic!("{name} is not read from the pack: {err}"));
    let vertices = |model: &Model| -> usize {
        let parts = model.meshes.iter().flat_map(|mesh| &mesh.parts);
        parts.map(|part| part.positions.len()).sum()
    };
    assert!(vertices(&packed) > 0, "{name} has no geometry in the pack");
    assert!(
        !packed.nodes.is_empty(),
        "{name} places no mesh in the pack"
    );
    // Not `assert_eq!`: a failure would print every vertex of both.
    assert!(
        packed.meshes == source.meshes && packed.nodes == source.nodes,
        "{name} has other geometry in the pack than in its source file: {} and {} vertices",
        vertices(&packed),
        vertices(&source)
    );
    let pictures = pictures_shown(&source, project.folder());
    assert_eq!(
        pictures_shown(&packed, build.folder()),
        pictures,
        "{name} names other pictures in the pack than in its source file"
    );
    for picture in &pictures {
        let read = pack.read(build.file_of(picture));
        let bytes = read.unwrap_or_else(|err| panic!("a picture of {name} is not packed: {err}"));
        assert!(
            !bytes.is_empty(),
            "{picture} of {name} is empty in the pack"
        );
    }
    pictures
}

/// A build packs every fetched file that a level names, and each model of the levels is whole
/// in the pack: it loads from the pack alone, in the form of the engine with its buffers
/// inside, and its pictures are assets of the pack (REQ-ASSET-012, criterion 2;
/// REQ-ASSET-018, criteria 1, 3 and 4).
#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn a_build_packs_the_fetched_content_of_the_levels() {
    let project = Project::open(Path::new(PROJECT_FOLDER)).expect("the demo opens");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo_build");
    let report = game(project)
        .build_packs(&folder)
        .unwrap_or_else(|err| panic!("the packs are not built: {err}"));
    let packed = &report.assets.names;
    let mut models = Vec::new();
    for level in LEVELS {
        for name in fetched_names(level) {
            assert!(packed.contains(&name), "{name} of {level} is not packed");
            if ends_in(&name, "gltf") {
                models.push(name);
            }
        }
    }
    models.sort();
    models.dedup();
    // The folder of the build has no loose file of the project, so only the pack answers.
    let build = AssetRoot::new(&folder);
    let (pack, index) = (&report.packs.assets, &report.packs.asset_index);
    let pack = AssetReader::of_pack_files(pack, index, &build).expect("the pack of assets opens");
    let mut pictures = Vec::new();
    for model in &models {
        pictures.extend(the_pack_has_the_model(&pack, &build, model));
    }
    let crate_picture =
        format!("{FETCHED_CONTENT}/Models/wooden_crate_01/textures/wooden_crate_01_diff_1k.jpg");
    assert!(pictures.contains(&crate_picture), "{pictures:?}");
    // The buffers of a model are inside its form, not assets of their own.
    let buffers: Vec<&String> = packed.iter().filter(|n| ends_in(n, "bin")).collect();
    assert!(buffers.is_empty(), "buffer files are packed: {buffers:?}");
}

/// The parents that group the entities of a level in the Hierarchy (REQ-DEMO-003).
const GROUPS: [&str; 5] = ["Floor", "Gameplay", "Lighting", "Props", "Walls"];

/// The pieces of the puzzles of each level, whose colliders are primitives so that the
/// playthrough is the same with and without the fetched content.
const PIECES: [(&str, &[&str]); 4] = [
    (
        LEVELS[0],
        &["Box", "Exit", "Gate", "Ledge", "Plate", "Player"],
    ),
    (LEVELS[1], &["Exit", "Player"]),
    (
        LEVELS[2],
        &[
            "Player",
            "Exit",
            "BoxLeft",
            "BoxRight",
            "PlateLeft",
            "PlateRight",
            "Gate",
            "Lever",
            "PowerDoor",
        ],
    ),
    (
        LEVELS[3],
        &[
            "Player", "Lift", "Crate1", "Crate2", "Crate3", "Crate4", "Crate5", "Beacon",
        ],
    ),
];

/// A level, read as the game reads it.
fn level(file: &str) -> SceneDocument {
    SceneDocument::load(Path::new(PROJECT_FOLDER).join(file)).expect("the level is read")
}

#[test]
fn req_demo_003_the_entities_of_a_level_are_grouped_under_parents() {
    for file in LEVELS {
        let scene = level(file);
        let mut top: Vec<&EntityData> = scene
            .entities
            .iter()
            .filter(|e| e.parent.is_none())
            .collect();
        top.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = top.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, GROUPS, "{file}");
        for group in top {
            assert!(
                group.components.is_empty(),
                "{file}: {} is a group",
                group.name
            );
        }
    }
}

#[test]
fn req_demo_003_the_pieces_of_the_puzzles_have_colliders_of_primitives() {
    for (file, pieces) in PIECES {
        let scene = level(file);
        let gameplay = scene.entities.iter().find(|e| e.name == "Gameplay");
        let gameplay = gameplay.expect("a group Gameplay").id;
        for name in pieces {
            let piece = scene.entities.iter().find(|e| e.name == *name);
            let piece = piece.unwrap_or_else(|| panic!("{file} has no {name}"));
            assert_eq!(
                piece.parent,
                Some(gameplay),
                "{file}: {name} is under Gameplay"
            );
            let collider = piece.components.get("Collider").expect("a collider");
            let shape = collider.0["shape"].as_object().expect("a shape");
            let primitive = ["Box", "Capsule", "Sphere", "Cylinder"];
            assert!(
                shape.keys().all(|kind| primitive.contains(&kind.as_str())),
                "{file}: the collider of {name} is {shape:?}"
            );
        }
    }
}

/// The size in metres of the pictures of a fetched material, from the manifest.
fn metres_of(manifest: &str, folder: &str) -> f64 {
    let at = manifest
        .find(&format!("\"path\": \"{folder}"))
        .expect("the material is fetched");
    let before = &manifest[..at];
    let field = before
        .rfind("\"metres\": ")
        .expect("the material has its size")
        + 10;
    let number = before[field..].split([',', '\n']).next().expect("a number");
    number.trim().parse().expect("the size is a number")
}

#[test]
fn req_demo_003_a_material_of_a_level_shows_its_pictures_at_their_size() {
    let manifest = std::fs::read_to_string(MANIFEST).expect("the manifest is read");
    let start = format!("{FETCHED_CONTENT}/");
    for file in LEVELS {
        for entity in level(file).entities {
            let Some(material) = entity.components.get("Material") else {
                continue;
            };
            let material = &material.0;
            let Some(picture) = material["base_color_texture"].as_str() else {
                continue;
            };
            let Some(path) = picture.strip_prefix(&start) else {
                continue;
            };
            let folder = &path[..=path.rfind('/').expect("a folder")];
            let scale = material["uv_scale"][0].as_f64().expect("a scale");
            let metres = metres_of(&manifest, folder);
            if material["texture_mapping"] != "Box" {
                continue;
            }
            let shown = 1.0 / scale;
            assert!(
                (shown - metres).abs() < 0.01,
                "{file}: {} shows {folder} {shown:.2} m wide; it is {metres} m",
                entity.name
            );
        }
    }
}

#[path = "levels/climb.rs"]
mod climb;
