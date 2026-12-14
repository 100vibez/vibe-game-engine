//! A large world for measurements: a square field with units of content at places that a
//! fixed series of numbers gives.

use serde_json::json;
use vibe_engine::scene::SceneDocument;

use super::{block, id, point, scene, with};

/// A field with this many units and this half of its side. A unit is a cube with four
/// entities under it, each with a component of the game: five entities.
pub fn field(units: u128, half: f32) -> SceneDocument {
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut place = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let part = (seed >> 40) as f32 / (1u64 << 24) as f32;
        part * 2.0 * half - half
    };
    let mut entities = Vec::new();
    for unit in 0..units {
        let first = unit * 5 + 1;
        let (x, z) = (place(), place());
        let name = format!("Block {unit}");
        entities.push(block(first, &name, x, z, [2.0, 2.0, 2.0]));
        for part in 1..5 {
            let door = point(first + part, "Door", 0.1 * part as f32, 0.0);
            let door = door.with_parent(id(first));
            entities.push(with(door, "Door", json!({ "open": part % 2 == 0 })));
        }
    }
    scene("Field", entities)
}
