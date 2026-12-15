//! The level: three layers of a tile map. The engine makes the colliders of the ground from
//! its tiles ([`TileColliders`]).

use vibe_engine::prelude::*;
use vibe_engine::TileColliders;

use crate::player;

/// The sheet whose cells the tiles show.
pub const SHEET: &str = "sprites/tiles.vsheet";

/// The width and the height of the level, in tiles and in units of the world. The files in
/// `assets/level/` have this many columns and rows. The level begins at 0, 0.
pub const SIZE: Vec2 = Vec2::new(96.0, 20.0);

/// The layers, from the farthest: the file of their tiles and their Z. The character is at
/// 0, in front of all of them.
const LAYERS: [(&str, f32); 3] = [
    ("level/clouds.vtiles", -3.0),
    ("level/ground.vtiles", -2.0),
    ("level/plants.vtiles", -1.0),
];

/// The layer whose tiles are solid.
pub struct Ground;
component!(Ground);

/// Puts the layers into the world, with their upper left corner at the top of the level. The
/// ground is solid, and nothing rubs on it: the character runs as fast as the keys say.
pub(crate) fn spawn_layers(mut commands: Commands) {
    for (map, z) in LAYERS {
        let corner = Transform::from_position(Vec3::new(0.0, SIZE.y, z));
        let layer = commands.spawn((corner, TileLayer::new(map, SHEET)));
        if map.ends_with("ground.vtiles") {
            commands.insert(layer, (Ground, TileColliders::default().with_friction(0.0)));
        }
    }
}

/// Lets the character in once the tiles of the ground are loaded. The engine made their
/// colliders in the frame in which they were loaded, so the character does not fall through
/// a ground that is not there yet.
pub(crate) fn let_player_in(
    mut commands: Commands,
    grids: Res<Assets<TileGrid>>,
    ground: Query<&TileLayerAssets, With<Ground>>,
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
    use super::*;

    /// The files of the level, read as the engine reads them.
    fn level_file(name: &str) -> TileGrid {
        let path = format!("{}/level/{name}", crate::ASSETS);
        let text = std::fs::read_to_string(&path).expect("the file of the level");
        TileGrid::parse(&text).expect("tiles that the engine reads")
    }

    #[test]
    fn every_layer_has_the_size_of_the_level() {
        for name in ["clouds.vtiles", "ground.vtiles", "plants.vtiles"] {
            let tiles = level_file(name);
            let size = Vec2::new(tiles.columns() as f32, tiles.rows() as f32);
            assert_eq!(size, SIZE, "{name}");
        }
    }
}
