//! A colour that a placed mesh has of its own (REQ-RND-172).

use glam::Vec3;
use serde::{Deserialize, Serialize, Serializer};

/// Multiplies the colours of the mesh of an entity, so that placements of one model differ.
///
/// It works on every part of a model with the materials of its file, and on a
/// [`Material`](crate::Material) of the entity. A thin leaf passes the light of the sun with
/// the tint as well. Transparency and the light that a surface sends out stay as they are.
///
/// Placements that differ only in their tint are still drawn together, so a wood of a few tree
/// models can have a colour for each tree.
///
/// ```
/// use glam::Vec3;
/// use vibe_core::Transform;
/// use vibe_renderer::{Mesh, Tint};
///
/// // A tree that is a little darker and more yellow than its model.
/// let tree = (
///     Transform::default(),
///     Mesh::asset("oak.glb"),
///     Tint::new(Vec3::new(0.95, 0.9, 0.7)),
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tint {
    /// What red, green and blue are multiplied by, as linear numbers. White changes nothing. With
    /// numbers above 1 a colour gets brighter than its material, up to white. A number that is
    /// negative or not finite counts as 1, and is written as 1.
    #[serde(serialize_with = "write_factor")]
    pub color: Vec3,
}
vibe_core::component!(Tint);

/// Writes the factor of a colour. JSON has no word for a number that is none, and one such channel
/// would make the whole component unreadable.
fn write_factor<S: Serializer>(color: &Vec3, serializer: S) -> Result<S::Ok, S::Error> {
    Tint::new(*color).factor().serialize(serializer)
}

impl Default for Tint {
    /// White, which changes nothing.
    fn default() -> Self {
        Self::new(Vec3::ONE)
    }
}

impl Tint {
    /// A tint of this linear colour.
    #[must_use]
    pub const fn new(color: Vec3) -> Self {
        Self { color }
    }

    /// The colour to multiply by, with 1 for each number that is none.
    #[must_use]
    pub fn factor(&self) -> Vec3 {
        let usable = |number: f32| {
            if number.is_finite() && number >= 0.0 {
                number
            } else {
                1.0
            }
        };
        Vec3::from(self.color.to_array().map(usable))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-172, criterion 7
    #[test]
    fn req_rnd_172_a_number_that_is_no_colour_counts_as_one() {
        assert_eq!(Tint::default().factor(), Vec3::ONE);
        let odd = Tint::new(Vec3::new(f32::NAN, -0.5, 0.25));
        assert_eq!(odd.factor(), Vec3::new(1.0, 1.0, 0.25));
        assert_eq!(Tint::new(Vec3::splat(f32::INFINITY)).factor(), Vec3::ONE);
        assert_eq!(Tint::new(Vec3::splat(1.5)).factor(), Vec3::splat(1.5));

        // Also when it is written, and the good channels stay.
        let written = serde_json::to_string(&odd).expect("JSON");
        assert_eq!(written, r#"{"color":[1.0,1.0,0.25]}"#);
        let read: Tint = serde_json::from_str(&written).expect("a tint");
        assert_eq!(read.color, odd.factor());
    }
}
