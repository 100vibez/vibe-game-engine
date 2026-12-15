//! Colliders of the physics in 2D from the tiles of a tile map (REQ-PHYS-029,
//! `docs/decisions/ADR-0108-colliders-from-tiles.md`). Built with the feature `physics-2d`.

mod outline;
mod remake;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use vibe_core::ecs::SystemOrder;
use vibe_core::plugin::Plugin;
use vibe_core::{App, Phase};

/// Makes every tile of the [`TileLayer`](crate::TileLayer) of its entity solid for the
/// physics in 2D of `vibe-physics-2d`. Needs [`TileCollidersPlugin`].
///
/// The outline of the solid tiles becomes static colliders, in straight pieces as long as
/// the outline goes straight: a floor of 90 tiles is one piece, so a body that slides along
/// it meets no seam between two colliders. Each line of the grid that has pieces is one
/// collider, a `ColliderShape::Segments` with them: an entity of its own, a child of the
/// layer, in the plane of the layer, without a body.
///
/// The colliders are made in the frame in which the tiles are loaded, and are in the
/// simulation from its next step. When the game changes a tile with
/// [`TileLayer::set_tile`](crate::TileLayer::set_tile) from empty to solid or back, the
/// colliders of the four lines of the grid around it are made again, and the others stay.
/// When the file of the tiles, the size of a tile, `friction` or the `Transform` of the
/// layer change, all of them are made again.
///
/// ```
/// use vibe_engine::prelude::*;
/// use vibe_engine::TileColliders;
///
/// fn spawn_walls(mut commands: Commands) {
///     commands.spawn((
///         Transform::from_xyz(0.0, 20.0, -2.0),
///         TileLayer::new("levels/walls.vtiles", "sprites/walls.vsheet"),
///         TileColliders::default().with_friction(0.0),
///     ));
/// }
/// ```
///
/// A layer whose tiles are not all solid is two layers: one for the walls, with this
/// component, and one for what is drawn in front of them or behind them.
///
/// With `one_way`, the tiles are platforms solid from above only: the colliders are the upper
/// edges of the solid tiles, each with `OneWay` of `vibe-physics-2d`.
///
/// A scene file gives a layer the component as `"TileColliders": { "friction": 0.0 }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TileColliders {
    /// The friction of the colliders, as `Collider::friction` of `vibe-physics-2d`.
    /// Default: 0.5, that of a `Collider`.
    pub friction: f32,
    /// Only the upper edges of the solid tiles are colliders, and they hold only what is
    /// over them (`vibe_physics_2d::OneWay`). Default: `false`.
    pub one_way: bool,
}
vibe_core::component!(TileColliders);

impl Default for TileColliders {
    fn default() -> Self {
        Self {
            friction: vibe_physics_2d::Collider::default().friction,
            one_way: false,
        }
    }
}

impl TileColliders {
    /// Sets the friction of the colliders.
    #[must_use]
    pub fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction;
        self
    }

    /// Makes the tiles platforms solid from above only.
    #[must_use]
    pub fn one_way(mut self) -> Self {
        self.one_way = true;
        self
    }
}

/// Adds the system that makes the colliders of layers with [`TileColliders`]. It runs in the
/// phase `Derive`, after the systems of the assets, so that it sees in the same frame the
/// tiles that were loaded and those that the game set in `Update`.
///
/// The colliders are components of `vibe-physics-2d`: the game adds its plugin too.
pub struct TileCollidersPlugin;

impl Plugin for TileCollidersPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().init_resource::<remake::MadeColliders>();
        app.add_system_in(
            Phase::Derive,
            remake::make_tile_colliders.after(crate::asset_uses::remove_unused),
        );
    }
}
