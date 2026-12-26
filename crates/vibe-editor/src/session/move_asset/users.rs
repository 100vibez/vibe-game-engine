//! What names an asset by its path, and so is not repaired by a move (REQ-EDITOR-276).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use vibe_scene::{ComponentTypes, SceneDocument};

use crate::scene::is_scene_file;

/// The largest file that is read as text. The files that name assets are written by hand or by
/// the editor; larger ones have data.
const MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;

/// The endings of the files besides scenes in which a path can be: the descriptions of assets,
/// and the code and the settings of the game. The links of models are in `models.rs`.
const TEXT_ENDINGS: [&str; 8] = [
    "json", "ron", "rs", "toml", "vsheet", "vsound", "vsurface", "vtiles",
];

/// A place that names an asset by its path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PathUser {
    /// The file that has the name.
    pub file: PathBuf,
    /// Where in the file.
    pub place: UserPlace,
}

/// Where in a file an asset is named by its path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UserPlace {
    /// The entity of a scene.
    Entity(String),
    /// A line of a text, counted from 1.
    Line(usize),
    /// A field of a scene that no component type declares as an asset.
    OtherField,
    /// The file cannot be read, so what it names is not known. The text says why.
    Unreadable(String),
}

/// The paths by which an asset can be named.
pub(super) struct Names<'a> {
    /// The path from the folder of the project, as a scene names it.
    pub(super) in_project: &'a str,
    /// The path from the content folder, as the project file and code can name it.
    pub(super) in_content: &'a str,
}

/// Looks for the names in a scene.
pub(super) fn in_scene(
    file: &Path,
    scene: &SceneDocument,
    types: &ComponentTypes,
    names: &Names<'_>,
) -> Vec<PathUser> {
    let mut scene = scene.clone();
    let mut entities = BTreeSet::new();
    let mut declared = 0;
    scene.visit_asset_names(types, &mut |found| {
        if found.name.as_str() == names.in_project {
            entities.insert(UserPlace::Entity(found.entity.to_owned()));
            declared += 1;
        }
    });
    let texts = serde_json::to_value(&scene).map_or(0, |all| count(&all, names.in_project));
    entities.extend((texts > declared).then_some(UserPlace::OtherField));
    let at = |place| PathUser {
        file: file.to_owned(),
        place,
    };
    entities.into_iter().map(at).collect()
}

/// How many texts in `value` are `text`.
fn count(value: &Value, text: &str) -> usize {
    match value {
        Value::String(other) => usize::from(other == text),
        Value::Array(values) => values.iter().map(|value| count(value, text)).sum(),
        Value::Object(fields) => fields.values().map(|value| count(value, text)).sum(),
        _ => 0,
    }
}

/// Looks for the names in the files under `folders`.
pub(super) fn in_folders(
    folders: &[PathBuf],
    types: &ComponentTypes,
    names: &Names<'_>,
) -> Vec<PathUser> {
    let mut found = Vec::new();
    each_file(folders, &mut |file| {
        found.extend(in_file(file, types, names));
    });
    found
}

/// Gives every file under `folders` to `with`, once. Hidden files and folders are left out, and
/// folders with the output of Cargo.
pub(super) fn each_file(folders: &[PathBuf], with: &mut dyn FnMut(&Path)) {
    let mut folders = folders.to_vec();
    let mut seen = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        let is_new = fs::canonicalize(&folder).is_ok_and(|real| seen.insert(real));
        if !is_new || folder.join("CACHEDIR.TAG").exists() {
            continue;
        }
        let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
        for entry in entries.filter(|entry| !entry.file_name().to_string_lossy().starts_with('.')) {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                with(&path);
            }
        }
    }
}

fn in_file(file: &Path, types: &ComponentTypes, names: &Names<'_>) -> Vec<PathUser> {
    let is_scene = is_scene_file(file);
    let ending = file.extension().and_then(|ending| ending.to_str());
    let is_text = ending.is_some_and(|ending| TEXT_ENDINGS.contains(&ending));
    let is_small = fs::metadata(file).is_ok_and(|meta| meta.len() <= MAX_TEXT_BYTES);
    if !is_scene && !(is_text && is_small) {
        return Vec::new();
    }
    let unreadable = |reason: String| {
        vec![PathUser {
            file: file.to_owned(),
            place: UserPlace::Unreadable(reason),
        }]
    };
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) => return unreadable(error.to_string()),
    };
    if is_scene {
        return match SceneDocument::from_json(&text) {
            Ok(scene) => in_scene(file, &scene, types, names),
            Err(error) => unreadable(error.to_string()),
        };
    }
    let lines = text.lines().enumerate();
    let lines = lines.filter(|(_, line)| line_names(line, names));
    lines
        .map(|(index, _)| PathUser {
            file: file.to_owned(),
            place: UserPlace::Line(index + 1),
        })
        .collect()
}

/// Whether a line has one of the names as a whole text between quotes.
fn line_names(line: &str, names: &Names<'_>) -> bool {
    [names.in_project, names.in_content].iter().any(|name| {
        line.match_indices(name).any(|(at, _)| {
            let is_quote = |c: char| c == '"' || c == '\'';
            line[..at].ends_with(is_quote) && line[at + name.len()..].starts_with(is_quote)
        })
    })
}
