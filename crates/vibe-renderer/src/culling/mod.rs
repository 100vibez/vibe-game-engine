//! Tests of bounds against the view of a camera.
//!
//! [`Frustum`] holds the six planes of a view-projection matrix, and tests spheres and boxes
//! against them on the CPU. The renderer uses it to skip objects outside the view of the camera
//! and of each shadow map.

mod frustum;

pub use frustum::{Frustum, FrustumPlane, FrustumPlaneIndex};
