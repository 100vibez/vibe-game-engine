//! How deep level water is, and what it takes from the light on the way (REQ-RND-163).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use wgpu::TextureView;

/// Shows the bed below [`LevelWater`](crate::LevelWater), the less of it the deeper the water is.
/// The colour of deep water is that of its material, which the scene lights.
///
/// It belongs on the entity that has the `LevelWater`. That one alone does not change without it.
///
/// ```
/// use vibe_renderer::WaterDepth;
///
/// // What `scripts/water_depth.py` says about the map that it makes, in the space of the mesh.
/// let pond = WaterDepth {
///     loss: [0.9, 0.4, 0.5],
///     deepest: 4.683,
///     highest: 0.41,
///     map: Some("pond-depth.png".into()),
///     corner: [-263.25, 305.5],
///     size: [112.25, 74.75],
/// };
/// // Red light is lost first.
/// assert!(pond.loss[0] > pond.loss[1]);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterDepth {
    /// How much of red, green and blue light is lost on each metre through the water: after
    /// `d` metres `exp(-loss * d)` is left.
    pub loss: [f32; 3],
    /// The greatest depth in metres, which the map counts from. Without a map the water is this
    /// deep everywhere.
    pub deepest: f32,
    /// How far the highest ground beside the water stands above it, in metres, which the map
    /// counts dry ground from. A map that says nothing about it has 0: it counts dry ground from
    /// [`Self::deepest`], and its shore is moved where a bank is higher than that.
    pub highest: f32,
    /// The picture with the depth, as the path of its file. `scripts/water_depth.py` makes it.
    pub map: Option<String>,
    /// The place of the first point of the map, along X and Z in the space of the entity: a
    /// `Transform` moves, turns and scales it as it does the mesh.
    pub corner: [f32; 2],
    /// How far the last point is from the first, along X and Z in the same space.
    pub size: [f32; 2],
}
vibe_core::component!(WaterDepth);

impl Default for WaterDepth {
    fn default() -> Self {
        Self {
            loss: [0.9, 0.4, 0.5],
            deepest: 2.0,
            highest: 0.0,
            map: None,
            corner: [0.0; 2],
            size: [1.0; 2],
        }
    }
}

/// The depth of a body of water in a frame.
#[derive(Clone, Debug)]
pub struct DepthOfWater {
    loss: Vec3,
    deepest: f32,
    highest: f32,
    to_map: [Vec4; 2],
    /// The picture of [`WaterDepth::map`], once it is there.
    pub map: Option<TextureView>,
}

impl DepthOfWater {
    /// The depth of water whose entity stands at `place`.
    #[must_use]
    pub fn of(water: &WaterDepth, place: &Mat4) -> Self {
        let to_entity = place.inverse();
        let across = |row: usize, axis: usize| {
            let size = water.size[axis].abs().max(1e-3);
            (to_entity.row(row) - Vec4::W * water.corner[axis]) / size
        };
        Self {
            loss: Vec3::from(water.loss).max(Vec3::ZERO),
            // Water without a depth is no water.
            deepest: water.deepest.max(0.0),
            highest: if water.highest > 0.0 {
                water.highest
            } else {
                water.deepest.max(0.0)
            },
            to_map: [across(0, 0), across(2, 1)],
            map: None,
        }
    }

    /// The numbers for the shader.
    pub(super) fn uniform(&self) -> DepthUniform {
        DepthUniform {
            loss: self.loss.extend(self.deepest).to_array(),
            across: self.to_map[0].to_array(),
            down: self.to_map[1].to_array(),
            has_map: [f32::from(self.map.is_some()), self.highest, 0.0, 0.0],
        }
    }
}

/// The part of `WaterView` in `surface/level_water.wgsl` that tells the depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct DepthUniform {
    loss: [f32; 4],
    across: [f32; 4],
    down: [f32; 4],
    has_map: [f32; 4],
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-163
    #[test]
    fn the_map_lies_where_the_entity_puts_it() {
        let water = WaterDepth {
            corner: [-4.0, 10.0],
            size: [8.0, 5.0],
            ..WaterDepth::default()
        };
        let place = Mat4::from_translation(Vec3::new(100.0, 3.0, -20.0));
        let depth = DepthOfWater::of(&water, &place);
        let on_map = |x: f32, z: f32| {
            let place = Vec4::new(x, 3.0, z, 1.0);
            depth.to_map.map(|row| row.dot(place))
        };
        for (found, expected) in [
            (on_map(96.0, -10.0), [0.0, 0.0]),
            (on_map(104.0, -5.0), [1.0, 1.0]),
            (on_map(98.0, -7.5), [0.25, 0.5]),
        ] {
            assert!((found[0] - expected[0]).abs() < 1e-4, "{found:?}");
            assert!((found[1] - expected[1]).abs() < 1e-4, "{found:?}");
        }
    }
}
