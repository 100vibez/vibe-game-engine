//! Cascaded shadow maps for the sun.
//!
//! Several shadow maps of the same size cover areas of growing size around the camera, or
//! around what an orthographic camera shows ([`cascade_center`]).
//! Near the camera, a texel is small, and far away shadows are coarse.

mod cascade;
mod center;
mod uniforms;

pub use cascade::{Cascade, CsmConfig, MAX_CASCADES};
pub use center::cascade_center;
pub use uniforms::{CsmCascadeUniform, CsmUniform};
