//! The level: four layers of a tile map, in the scene `assets/level.vscene`. The engine
//! makes the colliders of the ground and of the planks from their tiles, because both layers
//! have [`TileColliders`]; those of the planks are solid only from above
//! (`TileColliders::one_way`). The clouds are far away: they go by at half the speed of the
//! level ([`CLOUDS`]).

use vibe_engine::prelude::*;
use vibe_engine::TileColliders;

use crate::mode::Mode;
use crate::player;

/// The width and the height of the level, in tiles and in units of the world. The files in
/// `assets/level/` have this many columns and rows. The level begins at 0, 0.
pub const SIZE: Vec2 = Vec2::new(96.0, 20.0);

/// How fast the clouds go by when the camera moves, as a part of how fast the level does:
/// the `Parallax` of the clouds in `assets/level.vscene`.
pub const CLOUDS: f32 = 0.5;

/// Lets the character in once the tiles of every layer with colliders are loaded. The engine
/// made their colliders in the frame in which they were loaded, so the character does not
/// fall through a ground that is not there yet. Only while the level is played: on the
/// title screen there is no character.
pub(crate) fn let_player_in(
    mut commands: Commands,
    mode: Res<Mode>,
    grids: Res<Assets<TileGrid>>,
    ground: Query<&TileLayerAssets, With<TileColliders>>,
    players: Query<&player::Player>,
) {
    if *mode != Mode::Playing || !players.is_empty() {
        return;
    }
    let loaded = |files: &TileLayerAssets| files.map().is_some_and(|map| grids.contains(&map));
    if !ground.is_empty() && ground.iter().all(loaded) {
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

    /// The place of a layer that goes by at [`CLOUDS`], so that it is drawn with its upper
    /// left corner at the top of the level while the camera is at the lower left corner of the
    /// level, where it starts. It is a whole number of pixels of the pictures, so that the
    /// tiles are on the pixels of the view.
    fn far_corner() -> Vec3 {
        use crate::{PIXELS_PER_UNIT, VIEW};
        let start = Vec2::new(VIEW.0 as f32, VIEW.1 as f32) / 2.0 / PIXELS_PER_UNIT;
        let pixels = ((1.0 - CLOUDS) * start * PIXELS_PER_UNIT).round();
        let back = pixels / PIXELS_PER_UNIT;
        Vec3::new(0.0, SIZE.y, -3.0) - back.extend(0.0)
    }

    #[test]
    fn the_clouds_go_by_at_their_speed_from_where_they_are_drawn_at_the_start() {
        let scene = SceneDocument::load(format!("{}/level.vscene", crate::ASSETS));
        let scene = scene.expect("the scene of the level");
        let clouds = scene.entities.iter().find(|entity| entity.name == "Clouds");
        let clouds = clouds.expect("the scene has the clouds");
        assert_eq!(clouds.transform.position, far_corner());
        let factor = clouds
            .components
            .get("Parallax")
            .and_then(|p| p.get("factor"));
        let factor = factor
            .and_then(|factor| factor.as_array())
            .expect("a factor");
        let factor: Vec<_> = factor.iter().filter_map(|part| part.as_f64()).collect();
        assert_eq!(factor, [f64::from(CLOUDS); 2]);
    }

    #[test]
    fn every_layer_has_the_size_of_the_level() {
        let layers = layers();
        let names: Vec<&str> = layers.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Clouds", "Ground", "Planks", "Plants"]);
        for (name, map) in layers {
            let path = format!("{}/{map}", crate::ASSETS);
            let text = std::fs::read_to_string(&path).expect("the file of the layer");
            let tiles = TileGrid::parse(&text).expect("tiles that the engine reads");
            let size = Vec2::new(tiles.columns() as f32, tiles.rows() as f32);
            assert_eq!(size, SIZE, "{name}");
        }
    }
}
