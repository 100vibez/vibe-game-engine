//! Screen-Space Reflections (SSR) for real-time reflections.
//!
//! SSR uses hierarchical-Z (HiZ) ray marching to trace reflections in screen space,
//! providing real-time reflections for metallic and glossy surfaces.
//!
//! # Features
//!
//! - **HiZ ray marching**: Efficient hierarchical traversal using the depth pyramid
//! - **TAA integration**: Temporal jittering for smooth, stable reflections
//! - **IBL fallback**: Seamless blending with environment reflections for ray misses
//! - **Half-resolution**: Optional half-res tracing for better performance
//!
//! # Usage
//!
//! ```ignore
//! // Create SSR pipeline (requires HiZ pyramid)
//! let ssr_settings = SsrSettings::default();
//! let ssr = SsrPipeline::new(&device, width, height, &ssr_settings);
//!
//! // Each frame: trace reflections
//! ssr.trace(&mut encoder, &device, &queue, &hiz, &gbuffer);
//!
//! // Resolve with IBL fallback
//! ssr.resolve(&mut encoder, &ibl_textures);
//! ```

mod gathered;
mod mirror;
mod pipeline;
mod resolve;
mod scene_mips;
mod settings;
mod surroundings;
mod uniforms;

pub(crate) use gathered::{Brought, Gathered};
pub(crate) use mirror::no_water;
pub use mirror::Mirror;
pub use pipeline::SsrPipeline;
pub use resolve::{SsrResolveParams, SsrResolvePipeline};
pub(crate) use scene_mips::SceneMips;
pub use settings::SsrSettings;
pub(crate) use surroundings::Surroundings;
pub use uniforms::{SsrCameraParams, SsrParams};

/// Default maximum ray distance in world units.
pub const DEFAULT_SSR_MAX_DISTANCE: f32 = 100.0;

/// Default ray thickness for hit detection.
pub const DEFAULT_SSR_THICKNESS: f32 = 0.1;

/// Default maximum ray march steps.
pub const DEFAULT_SSR_MAX_STEPS: u32 = 64;

/// Default number of binary search refinement steps.
pub const DEFAULT_SSR_REFINEMENT_STEPS: u32 = 8;

/// Workgroup size for SSR compute shaders.
pub const SSR_WORKGROUP_SIZE: u32 = 8;
