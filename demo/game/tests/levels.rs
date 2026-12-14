//! The levels are made of the fetched CC0 content (#660): their materials, models and sky
//! are files that `scripts/fetch_demo_content.py` fetches, and a build packs them.
//!
//! The content is not kept in git (ADR-0023). The first test reads only the scenes and the
//! manifest of the script, so it runs without the content. The build of the levels needs it:
//!
//! ```text
//! python3 scripts/fetch_demo_content.py
//! cargo test -p vibe-demo --test levels -- --ignored
//! ```

use std::path::{Path, PathBuf};

use vibe_demo::{game, FETCHED_CONTENT, PROJECT_FOLDER};
use vibe_engine::assets::project::Project;

/// The levels of the demo, by their files in the project.
const LEVELS: [&str; 2] = [
    "Content/Scenes/Courtyard.vscene",
    "Content/Scenes/Room.vscene",
];

/// The manifest of the fetched content, which lists each file by its path in the folder of
/// the fetched content.
const MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/fetch_demo_content.json"
);

/// The fetched files that the text of a scene names, by their paths in the project.
fn fetched_names(level: &str) -> Vec<String> {
    let text =
        std::fs::read_to_string(Path::new(PROJECT_FOLDER).join(level)).expect("the scene is read");
    let start = format!("\"{FETCHED_CONTENT}/");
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

#[test]
#[ignore = "needs the fetched content: python3 scripts/fetch_demo_content.py"]
fn a_build_packs_the_fetched_content_of_the_levels() {
    let project = Project::open(Path::new(PROJECT_FOLDER)).expect("the demo opens");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo_build");
    let report = game(project)
        .build_packs(&folder)
        .unwrap_or_else(|err| panic!("the packs are not built: {err}"));
    let packed = &report.assets.names;
    for level in LEVELS {
        for name in fetched_names(level) {
            assert!(packed.contains(&name), "{name} of {level} is not packed");
        }
    }
    // A model comes with the files that it names: its buffer and its pictures.
    let crate_files = format!("{FETCHED_CONTENT}/Models/wooden_crate_01/");
    let of_crate = |ending: &str| {
        packed
            .iter()
            .any(|name| name.starts_with(&crate_files) && name.ends_with(ending))
    };
    assert!(of_crate(".bin") && of_crate("_diff_1k.jpg"), "{packed:?}");
}
