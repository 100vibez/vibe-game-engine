//! Image-Based Lighting (IBL) management module.
//!
//! This module provides the [`IblManager`] which coordinates the generation
//! and management of IBL textures for physically-based rendering:
//!
//! - **BRDF LUT**: Pre-computed lookup table for the split-sum approximation
//! - **Irradiance Map**: Diffuse lighting contribution from the environment
//! - **Prefilter Map**: Specular reflections with roughness-based mip levels
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::ibl::IblManager;
//!
//! // Create the IBL manager (generates all textures)
//! let ibl_manager = IblManager::new(&device, &queue);
//!
//! // Use the bind group in your PBR render pass
//! render_pass.set_bind_group(5, ibl_manager.bind_group(), &[]);
//! ```

mod manager;

pub use manager::IblManager;
