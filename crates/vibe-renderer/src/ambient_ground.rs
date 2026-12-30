//! The colour of the ground of a scene, for the light that the sky sends to its surroundings
//! (REQ-RND-168).
//!
//! It stands in a file of its own and not beside `AmbientLight`, because `light.rs` is over
//! the limit of lines of a file and may not grow.

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// The colour of the ground of a scene, set once per scene as a resource.
///
/// The picture of the sky has no ground in its lower half. Where the sky lights the
/// surroundings, a matt face that looks down or to the side therefore gets light that no
/// ground sent. With this resource such a face receives, in the place of the lower half of
/// the sky, this colour times the light that falls on level ground in the open: that of the
/// sky, the ambient light and the directional lights. A scene without the resource is lit as
/// before.
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::AmbientGround;
///
/// let dry_earth = AmbientGround::new(Vec3::new(0.25, 0.2, 0.15));
/// # assert_eq!(dry_earth.color.x, 0.25);
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbientGround {
    /// The share of the light that the ground sends back, in linear RGB: its albedo. Each
    /// part counts from 0 to 1. Defaults to a grey of 0.2.
    pub color: Vec3,
}
vibe_core::resource!(AmbientGround);

impl Default for AmbientGround {
    fn default() -> Self {
        Self {
            color: Vec3::splat(0.2),
        }
    }
}

impl AmbientGround {
    /// Creates the ground of a colour.
    #[must_use]
    pub fn new(color: Vec3) -> Self {
        Self { color }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-168, criterion 1
    #[test]
    fn req_rnd_168_a_scene_file_names_the_colour_of_its_ground() {
        let text = r#"{ "color": [0.25, 0.2, 0.15] }"#;
        let ground: AmbientGround = serde_json::from_str(text).expect("the ground reads");
        assert_eq!(ground, AmbientGround::new(Vec3::new(0.25, 0.2, 0.15)));
        let written = serde_json::to_value(&ground).expect("the ground is written");
        let read: AmbientGround = serde_json::from_value(written).expect("it reads back");
        assert_eq!(read, ground);
        // A setting without its colour reads, as the other settings of a scene do.
        let empty: AmbientGround = serde_json::from_str("{}").expect("an empty one reads");
        assert_eq!(empty, AmbientGround::default());
    }
}
