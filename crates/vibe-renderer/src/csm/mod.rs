//! Cascaded shadow maps for the sun.
//!
//! Several shadow maps of the same size cover areas of growing size around the camera.
//! Near the camera, a texel is small, and far away shadows are coarse.

mod cascade;
mod uniforms;

pub(crate) use cascade::{cascade_center, reach_scale};
pub use cascade::{Cascade, CsmConfig, MAX_CASCADES, MAX_EDGE_TAPS};
pub use uniforms::{CsmCascadeUniform, CsmUniform};
