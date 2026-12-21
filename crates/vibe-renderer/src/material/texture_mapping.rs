//! How a material places its textures on a surface.

use serde::{Deserialize, Serialize};

/// How a material places its textures on a surface (REQ-RND-046, ADR-0041).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextureMapping {
    /// By the texture coordinates of the mesh, as a model file gives them.
    #[default]
    Mesh,
    /// At the size of the texture in metres, on each face of the object: each face shows the
    /// textures in the plane of the two axes of the object that lie nearest to it, measured
    /// in metres along them. A box that is scaled shows the textures at the same size on
    /// each face, and they move with the object. For meshes with flat faces, such as boxes,
    /// planes and walls; a face is placed by the normals of its corners.
    Box,
    /// Box coordinates with a fine, neutral ground pattern in the base colour (ADR-0155).
    Ground,
}
