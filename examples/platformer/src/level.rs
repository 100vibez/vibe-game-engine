//! The level: three layers of a tile map, in the scene `assets/level.vscene`. The engine
//! makes the colliders of the ground from its tiles, because the ground has
//! [`TileColliders`].

use vibe_engine::prelude::*;
use vibe_engine::TileColliders;

use crate::player;

/// The width and the height of the level, in tiles and in units of the world. The files in
/// `assets/level/` have this many columns and rows. The level begins at 0, 0.
pub const SIZE: Vec2 = Vec2::new(96.0, 20.0);

/// Lets the character in once the tiles of the ground are loaded. The engine made their
/// colliders in the frame in which they were loaded, so the character does not fall through
/// a ground that is not there yet.
pub(crate) fn let_player_in(
    mut commands: Commands,
    grids: Res<Assets<TileGrid>>,
    ground: Query<&TileLayerAssets, With<TileColliders>>,
    players: Query<&player::Player>,
) {
    if !players.is_empty() {
        return;
    }
    let loaded = |files: &TileLayerAssets| files.map().is_some_and(|map| grids.contains(&map));
    if ground.iter().any(loaded) {
        player::spawn(&mut commands);
    }
}

#[cfg(test)]
mod tests {
    use vibe_engine::scene::SceneDocument;

    use super::*;

    /// The file of the tiles of each layer of the scene, by the name of the layer.
    fn layers() -> Vec<(String, String)> {
        let scene = SceneDocument::load(format!("{}/level.vscene", crate::ASSETS));
        let scene = scene.expect("the scene of the level");
        let map = |entity: &vibe_engine::scene::EntityData| {
            let layer = entity.components.get("TileLayer")?;
            Some((entity.name.clone(), layer.get("map")?.as_str()?.to_owned()))
        };
        scene.entities.iter().filter_map(map).collect()
    }

    #[test]
    fn every_layer_has_the_size_of_the_level() {
        let layers = layers();
        let names: Vec<&str> = layers.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Clouds", "Ground", "Plants"]);
        for (name, map) in layers {
            let path = format!("{}/{map}", crate::ASSETS);
            let text = std::fs::read_to_string(&path).expect("the file of the layer");
            let tiles = TileGrid::parse(&text).expect("tiles that the engine reads");
            let size = Vec2::new(tiles.columns() as f32, tiles.rows() as f32);
            assert_eq!(size, SIZE, "{name}");
        }
    }
}
