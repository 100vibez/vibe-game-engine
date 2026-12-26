//! Converts the scenes of a project to names with an identity (REQ-EDITOR-299, criterion 6).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::AssetRoot;
use vibe_scene::{ComponentTypes, SceneDocument, COMPONENT_TYPES_FILE};

use super::{in_text, KeptName, NewNames};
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
    let project = ProjectState::load(project).map_err(|error| error.to_string())?;
    let types = types_of(&project.root)?;
    let mut files = Vec::new();
    for folder in &project.paths.content_dirs {
        scenes_in(folder, &mut files)
            .map_err(|error| format!("cannot read {}: {error}", folder.display()))?;
    }
    files.sort();
    files.dedup();
    let mut converted = Converted {
        looked_at: files.len(),
        ..Converted::default()
    };
    let mut root = AssetRoot::new(&project.root);
    for file in files {
        let mut scene = convert_scene(&file, &types, &root);
        if scene.made > 0 {
            root = AssetRoot::new(&project.root);
        }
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

/// Adds the scene files under a folder. Hidden folders are left out, and links to folders.
fn scenes_in(folder: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            scenes_in(&path, files)?;
        } else if is_scene_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

fn convert_scene(file: &Path, types: &ComponentTypes, root: &AssetRoot) -> ConvertedScene {
    let mut converted = ConvertedScene::default();
    if let Err(failure) = convert_file(file, types, root, &mut converted) {
        converted.changed = 0;
        converted.failure = Some(failure);
    }
    converted
}

fn convert_file(
    file: &Path,
    types: &ComponentTypes,
    root: &AssetRoot,
    converted: &mut ConvertedScene,
) -> Result<(), String> {
    let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
    let mut scene = SceneDocument::from_json(&text).map_err(|error| error.to_string())?;
    let new = NewNames::of(&scene, types, root);
    let mut places = BTreeMap::new();
    scene.visit_asset_names(types, &mut |found| {
        if let Some(new) = new.names.get(found.name) {
            places.insert(found.place.to_vec(), new.clone());
        }
    });
    converted.changed = places.len();
    converted.made = new.made.len();
    converted.kept = new.kept;
    if places.is_empty() {
        return Ok(());
    }
    let text = in_text::with_texts(&text, &places)
        .ok_or("a name of an asset was not found in its text, or is there twice")?;
    crate::session::replace_text(file, text).map_err(|error| error.to_string())
}
