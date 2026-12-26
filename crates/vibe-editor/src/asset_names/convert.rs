//! Converts the scenes of a project to names with an identity (REQ-EDITOR-299, criterion 6).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::{each_asset_file, AssetRoot};
use vibe_scene::{ComponentTypes, SceneDocument, COMPONENT_TYPES_FILE};

use super::{in_text, KeptName, NewNames, RepairedName};
use crate::project::ProjectState;
use crate::scene::is_scene_file;
use crate::session::engine_registry;

/// What the conversion of a project did.
#[derive(Debug, Default)]
pub struct Converted {
    /// The scenes that have changed or have a problem, sorted by path.
    pub scenes: Vec<ConvertedScene>,
    /// The number of scenes that were looked at.
    pub looked_at: usize,
}

/// What the conversion did to one scene.
#[derive(Debug, Default)]
pub struct ConvertedScene {
    /// Its file, relative to the folder of the project.
    pub path: PathBuf,
    /// The number of names that were changed.
    pub changed: usize,
    /// The assets that got a `.vmeta`.
    pub made: usize,
    /// The names whose identity was lost, with the file at the old path that they name now.
    pub repaired: Vec<RepairedName>,
    /// The names that stay, since they give no asset.
    pub kept: Vec<KeptName>,
    /// Why the scene as a whole stays as it was.
    pub failure: Option<String>,
}

impl Converted {
    /// Whether every name of an asset in every scene has an identity now.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        let is_complete = |scene: &ConvertedScene| scene.kept.is_empty() && scene.failure.is_none();
        self.scenes.iter().all(is_complete)
    }
}

impl fmt::Display for Converted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for scene in &self.scenes {
            let path = scene.path.display();
            if let Some(failure) = &scene.failure {
                writeln!(f, "{path}: not converted: {failure}")?;
            } else {
                writeln!(f, "{path}: {} names changed", scene.changed)?;
            }
            if scene.made > 0 {
                writeln!(f, "  {} assets got a .vmeta file", scene.made)?;
            }
            for RepairedName { entity, name, path } in &scene.repaired {
                writeln!(f, "  '{name}' of '{entity}' names '{path}' again")?;
            }
            for KeptName {
                entity,
                name,
                reason,
            } in &scene.kept
            {
                writeln!(f, "  '{name}' of '{entity}' stays: {reason}")?;
            }
        }
        let changed: usize = self.scenes.iter().map(|scene| scene.changed).sum();
        let kept: usize = self.scenes.iter().map(|scene| scene.kept.len()).sum();
        let failed = self.scenes.iter().filter(|scene| scene.failure.is_some());
        write!(
            f,
            "{} scenes: {changed} names changed, {kept} stay, {} scenes not converted",
            self.looked_at,
            failed.count()
        )
    }
}

/// Writes the names of the assets in every scene of the project `project` (its file or its
/// folder) with their identities, and changes nothing else in the files. A second call changes
/// nothing.
///
/// # Errors
///
/// When the project or the description of the components of its game cannot be read. Then no
/// scene is changed.
pub fn convert_project(project: &Path) -> Result<Converted, String> {
    convert_with(project, NewNames::of)
}

/// Does what [`convert_project`] does, and gives a name whose identity no file has the identity
/// of the file at its old path: for a project whose `.vmeta` files were lost (REQ-EDITOR-303).
/// Another file can be at that path now, so a person has to look at what it says.
///
/// # Errors
///
/// As for [`convert_project`].
pub fn repair_project(project: &Path) -> Result<Converted, String> {
    convert_with(project, NewNames::by_old_paths)
}

/// Finds the new names of a scene.
type Find = fn(&SceneDocument, &ComponentTypes, &AssetRoot) -> NewNames;

fn convert_with(project: &Path, find: Find) -> Result<Converted, String> {
    let project = ProjectState::load(project).map_err(|error| error.to_string())?;
    let types = types_of(&project.root)?;
    let files = scenes_in(&project.paths.content_dirs)?;
    let mut converted = Converted {
        looked_at: files.len(),
        ..Converted::default()
    };
    let root = AssetRoot::new(&project.root);
    for file in files {
        let mut scene = convert_scene(&file, &types, &root, find);
        let is_quiet = scene.changed + scene.made + scene.kept.len() == 0;
        if is_quiet && scene.failure.is_none() {
            continue;
        }
        scene.path = file.strip_prefix(&project.root).unwrap_or(&file).to_owned();
        converted.scenes.push(scene);
    }
    Ok(converted)
}

/// The types of the engine and those of the game. Without those of the game its names of assets
/// would stay without a word, so a file that cannot be read ends the conversion.
fn types_of(root: &Path) -> Result<ComponentTypes, String> {
    let engine = engine_registry().component_types();
    let file = root.join(COMPONENT_TYPES_FILE);
    if !file.exists() {
        return Ok(engine);
    }
    let game = ComponentTypes::read(&file);
    let game = game.map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    Ok(engine.and_missing_from(&game))
}

/// The scenes in the folders of the content, also those that a link leads to.
fn scenes_in(folders: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut scenes = Vec::new();
    let mut failure = None;
    each_asset_file(folders, &mut |file| match file {
        Ok(file) if is_scene_file(file) => scenes.push(file.to_owned()),
        Ok(_) => {}
        Err(error) => failure = failure.take().or(Some(error)),
    });
    scenes.sort();
    match failure {
        None => Ok(scenes),
        Some(error) => Err(format!("cannot read {error}")),
    }
}

fn convert_scene(
    file: &Path,
    types: &ComponentTypes,
    root: &AssetRoot,
    find: Find,
) -> ConvertedScene {
    let mut converted = ConvertedScene::default();
    let result = convert_file(
        file,
        &mut converted,
        |scene| find(scene, types, root),
        types,
    );
    if let Err(failure) = result {
        converted.changed = 0;
        converted.repaired.clear();
        converted.failure = Some(failure);
    }
    converted
}

fn convert_file(
    file: &Path,
    converted: &mut ConvertedScene,
    find: impl Fn(&SceneDocument) -> NewNames,
    types: &ComponentTypes,
) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
    let mut scene = SceneDocument::from_json(&text).map_err(|error| error.to_string())?;
    let new = find(&scene);
    let mut places = BTreeMap::new();
    scene.visit_asset_names(types, &mut |found| {
        if let Some(new) = new.names.get(found.name) {
            let texts = (found.name.clone(), new.clone());
            places.insert(found.place.to_vec(), texts);
        }
    });
    converted.changed = places.len();
    converted.made = new.made.len();
    converted.repaired = new.repaired;
    converted.kept = new.kept;
    if places.is_empty() {
        return Ok(());
    }
    let text = in_text::with_texts(&text, &places)
        .ok_or("a name of an asset was not found at its place in the text, or is there twice")?;
    // A link to a scene stays a link, and the scene that it leads to gets the text.
    let file = fs::canonicalize(file).map_err(|error| error.to_string())?;
    crate::session::replace_text(&file, text).map_err(|error| error.to_string())
}
