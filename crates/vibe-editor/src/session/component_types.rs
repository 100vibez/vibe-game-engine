//! The component types that the editor knows: those that the engine describes, and those
//! that the game of the open project describes in its file (REQ-EDITOR-073, ADR-0028).

use std::path::{Component, Path};

use uuid::Uuid;
use vibe_scene::{
    ComponentData, ComponentRegistry, ComponentType, ComponentTypes, COMPONENT_TYPES_FILE,
    SCENE_SETTINGS,
};

use super::{EditorSession, NewComponent, NoticeLevel};

/// The registry of the engine as the editor knows it: that of every game, and the components
/// of the physics in 2D, which a 2D game adds (ADR-0112).
pub(crate) fn engine_registry() -> ComponentRegistry {
    let mut registry = vibe_engine::component_registry();
    vibe_engine::register_physics_2d(&mut registry);
    registry
}

/// The types that the engine describes: those that a game can read.
pub(super) fn engine_types() -> ComponentTypes {
    engine_registry().component_types()
}

impl EditorSession {
    /// The component types that the editor knows: those of the engine, and those of the
    /// game of the open project.
    #[must_use]
    pub fn component_types(&self) -> &ComponentTypes {
        &self.component_types
    }

    /// The type of the component `name`, when the editor knows it.
    #[must_use]
    pub fn component_type(&self, name: &str) -> Option<&ComponentType> {
        self.component_types.get(name)
    }

    /// Makes `game` the types of the game: the editor knows them, and those of the engine.
    /// A type of the game with the name of a type of the engine is left out.
    pub fn set_game_component_types(&mut self, game: &ComponentTypes) {
        self.component_types = engine_types().and_missing_from(game);
    }

    /// Reads the types of the game of the open project from its file
    /// [`COMPONENT_TYPES_FILE`]. Without a project or without the file, the editor knows the
    /// types of the engine only. A file that cannot be read is reported as a notice.
    pub(super) fn read_game_component_types(&mut self) {
        let file = self
            .project
            .as_ref()
            .map(|project| project.root.join(COMPONENT_TYPES_FILE))
            .filter(|file| file.exists());
        let Some(file) = file else {
            self.component_types = engine_types();
            return;
        };
        match ComponentTypes::read(&file) {
            Ok(game) => self.set_game_component_types(&game),
            Err(error) => {
                self.component_types = engine_types();
                let message = format!(
                    "Cannot read the components of the game from {}: {error}",
                    file.display()
                );
                self.notify(NoticeLevel::Warn, message);
            }
        }
    }

    /// The described components that can be added to an entity, by name: those that it
    /// does not have and that are not one of [`NewComponent::ALL`] or a setting of the scene
    /// ([`SCENE_SETTINGS`], which the Environment pane adds: REQ-EDITOR-271). Empty when the
    /// active scene has no such entity.
    #[must_use]
    pub fn addable_game_components(&self, entity_id: Uuid) -> Vec<String> {
        let entity = self
            .active_document()
            .and_then(|document| document.get_entity(entity_id));
        let Some(entity) = entity else {
            return Vec::new();
        };
        let built_in = |name: &str| {
            NewComponent::ALL.iter().any(|c| c.name() == name) || SCENE_SETTINGS.contains(&name)
        };
        self.component_types
            .components
            .iter()
            .map(|component| component.name.as_str())
            .filter(|name| !built_in(name) && !entity.has_component(name))
            .map(str::to_owned)
            .collect()
    }

    /// Adds the described component `name` with the data of a new one to an entity, as one
    /// undo step. Returns `true` when it was added, and `false` when it cannot be added:
    /// see [`EditorSession::addable_game_components`].
    pub fn add_game_component(&mut self, entity_id: Uuid, name: &str) -> bool {
        if !self
            .addable_game_components(entity_id)
            .iter()
            .any(|n| n == name)
        {
            return false;
        }
        let Some(component) = self.component_types.get(name) else {
            return false;
        };
        let data = ComponentData(component.default.clone());
        self.insert_component(entity_id, name, data)
    }

    /// The files of the content folders of the open project whose ending is one of
    /// `extensions`, or every file when it is empty, as a scene names them: against the
    /// folder of the project, with `/` (REQ-SCENE-011). Sorted, and empty without a project.
    #[must_use]
    pub fn project_assets(&self, extensions: &[String]) -> Vec<String> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for folder in &project.paths.content_dirs {
            add_files(folder, &mut |file| files.push(file.to_path_buf()));
        }
        let wanted = files.iter().filter(|file| has_ending(file, extensions));
        let mut found: Vec<String> = wanted
            .filter_map(|file| name_in(&project.root, file))
            .collect();
        found.sort();
        found.dedup();
        found
    }
}

/// Gives every file under `folder` to `visit`. Folders that cannot be read are left out.
fn add_files(folder: &Path, visit: &mut impl FnMut(&Path)) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            add_files(&path, visit);
        } else {
            visit(&path);
        }
    }
}

/// Whether the ending of `file` is one of `extensions`, in upper or lower case. Every file
/// has one of no endings, but a `.vmeta` file is never an asset.
fn has_ending(file: &Path, extensions: &[String]) -> bool {
    let ending = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    if ending.eq_ignore_ascii_case("vmeta") {
        return false;
    }
    extensions.is_empty() || extensions.iter().any(|e| e.eq_ignore_ascii_case(ending))
}

/// The name of `file` against the folder of the project, with `/` between its parts.
fn name_in(root: &Path, file: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = file
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    Some(parts?.join("/"))
}
