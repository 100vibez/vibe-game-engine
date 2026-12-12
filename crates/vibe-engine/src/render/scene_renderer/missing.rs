//! What is in a scene and not in its picture.

use uuid::Uuid;
use vibe_assets::{AssetNames, HandleUntyped};
use vibe_scene::EntityIdMap;

use super::SceneRenderer;
use crate::asset_loading::{AssetFailed, Stores};

impl SceneRenderer {
    /// The files that the shown scene names and that could not be read, with the reason, in
    /// the order of their names. They are known after a picture was drawn.
    ///
    /// An entity whose model is one of them is not in the picture. A picture of a material is
    /// replaced by a plain one. The list stays as it is until another scene is shown.
    #[must_use]
    pub fn failures(&self) -> Vec<AssetFailed> {
        let stores = Stores::of(&self.world);
        let names = self.world.get_resource::<AssetNames>();
        let failed = self.named.iter().filter_map(|named| {
            Some(AssetFailed {
                asset: HandleUntyped::new(named.id()),
                name: names.and_then(|names| names.name_of(named.id()).cloned()),
                reason: stores.failure(*named)?,
            })
        });
        let mut failed: Vec<_> = failed.collect();
        let name = |failed: &AssetFailed| failed.name.as_ref().map(|name| name.as_str().to_owned());
        failed.sort_by_key(name);
        failed
    }

    /// The ids of the entities that a picture should show and the last one did not, because
    /// the GPU has no room for them: for their rows in the table of everything that is drawn,
    /// or for the meshes of their model. The others are drawn.
    #[must_use]
    pub fn left_out(&self) -> Vec<Uuid> {
        let ids = self.world.get_resource::<EntityIdMap>();
        let left_out = self.state.left_out().iter();
        left_out.filter_map(|entity| ids?.get_id(*entity)).collect()
    }

    /// Limits how much a picture shows: at most `room` rows, one for each material of each
    /// entity. `None`, which is also the value at first, leaves the limit to the GPU.
    ///
    /// It is there to test what a program does with [`Self::left_out`].
    pub fn set_room(&mut self, room: Option<usize>) {
        self.state.set_room(room);
    }
}
