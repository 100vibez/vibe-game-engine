//! Rendering infrastructure for vibe-engine using the render graph.
//!
//! This module provides the main rendering integration between vibe-engine's ECS
//! and vibe-renderer's render graph pipeline.

mod asset_paths;
mod camera_controls;
mod camera_view;
mod capture;
mod config;
mod copies;
mod display_scale;
mod editor_lens;
mod extraction;
mod lamp_body;
mod lamp_shadow;
pub use lamp_body::{GlowOfLamp, Why};
pub use lamp_shadow::ExcludeFromLampShadow;
#[cfg(feature = "encoder-block-compression")]
mod gpu_encoder;
mod headless;
mod mesh_cache;
mod mesh_parts;
mod model;
mod overlay;
mod scene_renderer;
mod setup;
mod sprites;
mod state;
#[cfg(test)]
pub(crate) mod test_gpu;
mod text;
mod texture_settings;
mod texture_upload;
mod textures;
mod tiles;

pub use camera_controls::{FlyCameraPlugin, FlyCameraSettings};
pub(crate) use camera_view::picture_view;
pub use camera_view::CameraViewPlugin;
pub use capture::RenderCaptureRequest;
pub use config::RenderConfigResource;
pub use display_scale::{DisplayScale, ScreenSize};
pub(crate) use extraction::world_transform as drawn_matrix;
#[cfg(feature = "encoder-block-compression")]
pub use gpu_encoder::GpuTextureEncoder;
pub use headless::HeadlessRenderer;
pub use overlay::DebugOverlay;
pub use scene_renderer::{GlowingEntity, SceneRenderer};
pub use setup::setup_renderer;
pub(crate) use setup::GraphicsFailure;
pub use state::counts::{PREPARE_FRAME, READ_WORLD};
pub use state::RenderState;
pub(crate) use text::{describe as describe_text, family_of as family_of_font};
pub use texture_settings::{FineNormals, TextureCompression, TextureSettings};
