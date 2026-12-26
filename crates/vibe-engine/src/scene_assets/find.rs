//! Finds the assets that the entities of scenes name, with the components of the engine and
//! with those that a game describes.

use std::collections::BTreeMap;

use vibe_assets::{AssetPath, AssetRoot, AssetType};
use vibe_scene::{ComponentType, ComponentTypes, EntityData, SceneDocument};

use super::listed::is_sheet_ending;
use super::{
    collider_model_of, files_named_by, model_of, sheets_of, unread, NamedBy, SceneAssets,
    SceneAssetsError,
};

/// The component types that a game describes, without those of the engine: the build step reads
/// these as the engine does.
#[derive(Default)]
pub(crate) struct TypesOfTheGame(ComponentTypes);

impl TypesOfTheGame {
    /// Those among `types`, which can have the types of the engine too.
    pub(crate) fn among(types: ComponentTypes) -> Self {
        let engine = crate::component_registry().component_types();
        let is_of_the_game = |kind: &ComponentType| engine.get(&kind.name).is_none();
        Self(ComponentTypes::new(
            types.components.into_iter().filter(is_of_the_game),
        ))
    }

    /// The names in the fields of `entity` that these types declare as assets.
    fn names_of(&self, entity: &EntityData) -> Vec<String> {
        let mut entity = entity.clone();
        entity
            .components
            .retain(|name, _| self.0.get(name).is_some());
        let mut names = Vec::new();
        if entity.components.is_empty() {
            return names;
        }
        let mut scene = SceneDocument::new("");
        scene.entities = vec![entity];
        scene.visit_asset_names(&self.0, &mut |found| names.push(found.name.clone()));
        names
    }
}

/// The search through the entities of the scenes.
pub(super) struct Search<'a> {
    pub(super) root: &'a AssetRoot,
    pub(super) game: &'a TypesOfTheGame,
    /// The scenes of the build, each in its one spelling.
    pub(super) scenes: Vec<AssetPath>,
    pub(super) assets: SceneAssets,
    /// The models that are named, whose pictures are still to be found.
    pub(super) models: BTreeMap<String, NamedBy>,
    /// The sheets that are named, whose picture is still to be found.
    pub(super) sheets: BTreeMap<String, NamedBy>,
}

impl Search<'_> {
    /// Notes every asset that `entity` names.
    pub(super) fn entity(
        &mut self,
        entity: &EntityData,
        from: &NamedBy,
    ) -> Result<(), SceneAssetsError> {
        let models = [model_of(entity), collider_model_of(entity)];
        for model in models.into_iter().flatten() {
            let model = self.assets.spelled(&model, from, self.root)?;
            self.models.entry(model).or_insert_with(|| from.clone());
        }
        for sheet in sheets_of(entity) {
            let sheet = self.assets.spelled(&sheet, from, self.root)?;
            self.sheets.entry(sheet).or_insert_with(|| from.clone());
        }
        for file in files_named_by(entity) {
            let file = self.assets.spelled(&file, from, self.root)?;
            self.assets.add(&file, from);
        }
        for name in self.game.names_of(entity) {
            self.of_the_game(&name, from)?;
        }
        Ok(())
    }

    /// Notes an asset that a component of the game names. Its ending tells the kind.
    fn of_the_game(&mut self, name: &str, from: &NamedBy) -> Result<(), SceneAssetsError> {
        let name = self.assets.spelled(name, from, self.root)?;
        let path = AssetPath::new(name.as_str());
        match AssetType::from_path(&path) {
            // The pack of scenes has it.
            AssetType::Scene if self.scenes.contains(&path) => {}
            AssetType::Scene => {
                let error = "it is not a scene of the content folders of the project, and a \
                             build has only these";
                return Err(unread(&name, from, error.to_owned()));
            }
            AssetType::Mesh => {
                self.models.entry(name).or_insert_with(|| from.clone());
            }
            _ if path.extension().is_some_and(is_sheet_ending) => {
                self.sheets.entry(name).or_insert_with(|| from.clone());
            }
            _ => self.assets.add(&name, from),
        }
        Ok(())
    }
}
