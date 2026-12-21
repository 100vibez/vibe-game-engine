//! The sky of the world.

use vibe_assets::AssetId;
use vibe_core::ecs::{Active, World};
use vibe_renderer::Skybox;

use super::super::asset_paths;
use super::with_names;

/// The sky of the scene, if it has one, and the handle of its picture.
pub(super) fn get_skybox(world: &mut World) -> Option<(Skybox, Option<AssetId>)> {
    let root = asset_paths::root_of(world);
    with_names(world, |world, names| {
        let mut query = world.query_filtered::<&Skybox, Active>();
        let sky = query.iter(world).next()?;
        let picture = asset_paths::picture_id(names, sky);
        Some((asset_paths::skybox(&root, sky), picture))
    })
}
