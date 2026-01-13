//! Cascaded Shadow Maps (CSM) for directional lights.
//!
//! CSM divides the camera frustum into multiple cascades, each with its own
//! shadow map. This provides high-quality shadows near the camera while still
//! covering large distances with acceptable quality.
//!
//! # Overview
//!
//! - **4 cascades** by default, covering near (0-10m) to far (100-500m)
//! - **Practical split scheme** blending logarithmic and linear splits
//! - **Cascade blending** for smooth transitions between cascades
//! - **8K atlas** or 4x2K separate textures
//!
//! # Usage
//!
//! ```ignore
//! // Configure cascades
//! let config = CsmConfig::default();
//!
//! // Calculate cascade matrices each frame
//! let splits = CascadeSplits::calculate(&config, camera);
//! splits.calculate_light_matrices(camera_view, camera_proj, camera_near, camera_far, light_dir);
//!
//! // Render shadow passes
//! for (i, cascade) in splits.cascades.iter().enumerate() {
//!     render_shadow_pass(cascade.view_proj, atlas_viewport(i));
//! }
//! ```

mod cascade;
mod uniforms;

pub use cascade::{CascadeData, CascadeSplits, CsmConfig, DEFAULT_CASCADE_DISTANCES, MAX_CASCADES};
pub use uniforms::{CsmParams, CsmUniform};

/// Default shadow map resolution per cascade.
pub const DEFAULT_CASCADE_RESOLUTION: u32 = 2048;

/// Default atlas size (4x cascade resolution for 2x2 layout).
pub const DEFAULT_CSM_ATLAS_SIZE: u32 = 4096;
