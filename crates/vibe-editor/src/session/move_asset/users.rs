//! What names an asset by its path, and so is not repaired by a move (REQ-EDITOR-276).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use vibe_assets::{AssetGuid, AssetPath, IdentityName};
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
    /// The file that is named: the asset, or one that comes along with it. The asset for a
    /// file that cannot be read.
    pub named: PathBuf,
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
    /// A link of a model.
    Link,
    /// The scene with which the project starts.
    StartScene,
    /// The file cannot be read, so what it names is not known. The text says why.
    Unreadable(String),
}

/// A file that moves, and the paths by which it can be named.
pub(super) struct Named {
    pub(super) file: PathBuf,
    /// The path from the folder of the project, as a scene names it.
    pub(super) in_project: String,
    /// The path from the content folder, as the project file and code can name it.
    pub(super) in_content: String,
    /// The identity, when a name by it counts too: a move keeps it, and a deletion does not.
    pub(super) identity: Option<AssetGuid>,
}

impl Named {
    fn has_identity(&self, name: &str) -> bool {
        let guid = IdentityName::parse(name).and_then(Result::ok);
        self.identity.is_some() && guid.map(|name| name.guid) == self.identity
    }
}

/// Looks in a scene for the names of the files `named`.
pub(super) fn in_scene(
    file: &Path,
    scene: &SceneDocument,
    types: &ComponentTypes,
    named: &[Named],
) -> Vec<PathUser> {
    // A scene loads an asset by any spelling of its path (REQ-ASSET-002).
    let place_of = |text: &str| {
        let path = AssetPath::new(text);
        let is_it = |one: &Named| one.in_project == path.as_str() || one.has_identity(text);
        named.iter().position(is_it)
    };
    let mut scene = scene.clone();
    let mut found = BTreeSet::new();
    let mut declared = vec![0; named.len()];
    scene.visit_asset_names(types, &mut |name| {
        if let Some(index) = place_of(name.name) {
            found.insert((index, UserPlace::Entity(name.entity.to_owned())));
            declared[index] += 1;
        }
    });
    let mut texts = vec![0; named.len()];
    if let Ok(all) = serde_json::to_value(&scene) {
        each_text(&all, &mut |text| {
            if let Some(index) = place_of(text) {
                texts[index] += 1;
            }
        });
    }
    let others = (0..named.len()).filter(|index| texts[*index] > declared[*index]);
    found.extend(others.map(|index| (index, UserPlace::OtherField)));
    let user = |(index, place): (usize, UserPlace)| PathUser {
        file: file.to_owned(),
        named: named[index].file.clone(),
        place,
    };
    found.into_iter().map(user).collect()
}

/// Gives every text in `value` to `with`.
pub(in crate::session) fn each_text(value: &Value, with: &mut dyn FnMut(&str)) {
    match value {
        Value::String(text) => with(text),
        Value::Array(values) => values.iter().for_each(|value| each_text(value, with)),
        Value::Object(fields) => fields.values().for_each(|value| each_text(value, with)),
        _ => {}
    }
}

/// Looks for the names of the files `named` in the files under `folders`, each of which is read
/// once. The first of `named` is the asset.
pub(super) fn in_folders(
    folders: &[PathBuf],
    types: &ComponentTypes,
    named: &[Named],
) -> Vec<PathUser> {
    let mut found = Vec::new();
    each_file(folders, &mut |file| {
        found.extend(in_file(file, types, named));
    });
    found
}

/// Gives every file under `folders` to `with`, once. Hidden files and folders are left out, and
/// folders with the output of Cargo.
pub(in crate::session) fn each_file(folders: &[PathBuf], with: &mut dyn FnMut(&Path)) {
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

fn in_file(file: &Path, types: &ComponentTypes, named: &[Named]) -> Vec<PathUser> {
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
            named: named[0].file.clone(),
            place: UserPlace::Unreadable(reason),
        }]
    };
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) => return unreadable(error.to_string()),
    };
    if is_scene {
        return match SceneDocument::from_json(&text) {
            Ok(scene) => in_scene(file, &scene, types, named),
            Err(error) => unreadable(error.to_string()),
        };
    }
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let here = named.iter().filter(|one| line_names(line, one));
        found.extend(here.map(|one| PathUser {
            file: file.to_owned(),
            named: one.file.clone(),
            place: UserPlace::Line(index + 1),
        }));
    }
    found
}

/// Whether a line has the identity or one of the names as a whole text between quotes.
fn line_names(line: &str, named: &Named) -> bool {
    let mut texts = line.split(['"', '\'']);
    if texts.any(|text| named.has_identity(text)) {
        return true;
    }
    [&named.in_project, &named.in_content].iter().any(|name| {
        line.match_indices(name.as_str()).any(|(at, _)| {
            let is_quote = |c: char| c == '"' || c == '\'';
            line[..at].ends_with(is_quote) && line[at + name.len()..].starts_with(is_quote)
        })
    })
}
