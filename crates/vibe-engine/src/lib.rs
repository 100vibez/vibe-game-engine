// Allow dead code during engine development - some code is reserved for upcoming features
#![allow(dead_code)]

//! Vibe Game Engine - Umbrella crate.
//!
//! This is the main entry point for the Vibe game engine. It re-exports all
//! engine modules for convenient access.
//!
//! # Quick Start
//!
//! Build a scene and hand it to [`Game`], which opens the window and draws it:
//!
//! ```rust,no_run
//! use vibe_engine::prelude::*;
//!
//! fn main() {
//!     let mut scene = SceneDocument::new("My Scene");
//!
//!     scene
//!         .spawn_camera()
//!         .position(0.0, 2.0, 4.0)
//!         .looking_at(Vec3::ZERO)
//!         .build();
//!
//!     scene
//!         .spawn_cube()
//!         .position(0.0, 1.0, 0.0)
//!         .color(Color::RED)
//!         .build();
//!
//!     Game::new().title("My Game").scene_document(scene).run();
//! }
//! ```
//!
//! # Module Structure
//!
//! - [`prelude`] - Common imports for most games
//! - [`math`] - Math types (Vec3, Quat, Color, etc.)
//! - [`advanced`] - Low-level access for power users

// Math types under vibe namespace
pub mod math;

// Convenience module
mod convenience;
pub use convenience::DefaultPlugins;

// Render system using render graph pipeline
pub mod render;

// Re-export commonly used render types
pub use render::{setup_renderer, DebugOverlay, FlyCameraPlugin, FlyCameraSettings, RenderState};

// Game builder for scene-driven development
mod game;
pub use game::{Game, InitialScene, SceneSource};

// Re-export all engine modules
pub use vibe_assets as assets;
pub use vibe_audio as audio;
pub use vibe_core as core;
pub use vibe_input as input;
pub use vibe_physics as physics;
pub use vibe_renderer as renderer;
pub use vibe_scene as scene;

/// Prelude module for convenient imports.
///
/// Import everything you need with a single line:
/// ```rust,ignore
/// use vibe_engine::prelude::*;
/// ```
pub mod prelude {
    // ===== MATH =====
    // Vibe-wrapped math types
    pub use crate::math::{Color, Mat4, Quat, Vec2, Vec3, Vec4};

    // ===== CORE =====
    pub use crate::core::{
        App, Children, CorePlugin, GlobalTransform, Name, Parent, Plugin, Time, Transform,
        WindowConfig,
    };

    // ===== RENDERER (High-level) =====
    pub use crate::renderer::{
        Camera, Material, Mesh, MeshHandle, MeshSource, PrimitiveType, Projection, RenderPlugin,
        RenderWorld, Renderable, TextureHandle,
    };

    // ===== RENDER SETTINGS =====
    pub use crate::render::{FlyCameraPlugin, FlyCameraSettings, RenderPipelineConfigResource};
    pub use crate::renderer::settings::{
        AntiAliasingMode, QualityLevel, QualityPreset, RenderSettings, ShadowSettings, Tonemapping,
        VsyncMode,
    };
    pub use crate::renderer::RenderPipelineConfig;

    // ===== LIGHTING =====
    pub use crate::renderer::{AmbientLight, DirectionalLight, PointLight, SpotLight};

    // ===== INPUT =====
    pub use crate::input::{InputActions, KeyCode, Keyboard, Mouse, MouseButton, Touches};

    // ===== PHYSICS =====
    pub use crate::physics::{
        Collider, ColliderShape, Damping, ExternalForce, ExternalImpulse, GravityScale,
        PhysicsConfig, PhysicsPlugin, RigidBodyType, Velocity,
    };

    // ===== SCENE (High-level) =====
    pub use crate::scene::{
        ComponentRegistry, EntityBuilder, EntityData, SceneBuilderExt, SceneDocument, SceneSpawner,
    };
    // Scene builder types (for EntityBuilder API)
    pub use crate::scene::{
        ColliderShape as SceneColliderShape, RigidBodyType as SceneRigidBodyType,
    };

    // ===== ASSETS =====
    pub use crate::assets::{Handle, LoadState};

    // ===== AUDIO =====
    pub use crate::audio::AudioEngine;

    // ===== CONVENIENCE =====
    pub use crate::DefaultPlugins;

    // ===== GAME BUILDER =====
    pub use crate::{Game, SceneSource};

    // ===== ECS (Limited subset) =====
    // Only essential ECS types - no full bevy_ecs::prelude::*
    pub use bevy_ecs::prelude::{
        Commands, Component, Entity, IntoSystemConfigs, Query, Res, ResMut, Resource, With,
        Without, World,
    };
}

/// Advanced module for power users needing low-level access.
///
/// **Warning**: Types in this module may expose internal implementation
/// details and are subject to change between minor versions.
///
/// # Example
///
/// ```rust,ignore
/// use vibe_engine::advanced::ecs::*;
/// use vibe_engine::advanced::RenderContext;
/// ```
pub mod advanced {
    //! Low-level access for advanced use cases.

    /// Direct access to the wgpu render context.
    pub use crate::renderer::RenderContext;

    /// Direct access to the physics world.
    pub use crate::physics::PhysicsWorld;

    /// Full ECS access for complex systems.
    pub mod ecs {
        pub use bevy_ecs::prelude::*;
    }

    /// Full math library access.
    pub mod math {
        pub use glam::*;
    }

    /// Serialization traits for custom components.
    pub mod serde {
        pub use ::serde::{Deserialize, Serialize};
    }

    /// UUID type for entity identification.
    pub use uuid::Uuid;

    /// Render pipelines for custom rendering.
    pub use crate::renderer::{TexturedPipeline, UnlitPipeline, Vertex};

    /// Low-level mesh types.
    pub use crate::renderer::{GpuMesh, MeshData};

    /// Camera uniform for shader binding.
    pub use crate::renderer::CameraUniform;

    /// Detailed render settings for fine-grained control.
    pub mod render_settings {
        pub use crate::renderer::csm::CsmConfig;
        pub use crate::renderer::settings::*;
        pub use crate::renderer::ssr::SsrSettings;
    }
}

/// Version information for the entire engine.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles the code samples of the rendering guide in `docs/rendering/`.
#[cfg(doctest)]
mod rendering_guide {
    #[doc = include_str!("../../../docs/rendering/overview.md")]
    mod overview {}
    #[doc = include_str!("../../../docs/rendering/basics.md")]
    mod basics {}
    #[doc = include_str!("../../../docs/rendering/pbr-pipeline.md")]
    mod pbr_pipeline {}
    #[doc = include_str!("../../../docs/rendering/materials.md")]
    mod materials {}
    #[doc = include_str!("../../../docs/rendering/shadows.md")]
    mod shadows {}
    #[doc = include_str!("../../../docs/rendering/ibl.md")]
    mod ibl {}
    #[doc = include_str!("../../../docs/rendering/post-processing.md")]
    mod post_processing {}
}

/// Compiles the code samples of the other pages of the book that have Rust samples.
#[cfg(doctest)]
mod book {
    #[doc = include_str!("../../../docs/architecture/overview.md")]
    mod architecture_overview {}
    #[doc = include_str!("../../../docs/architecture/ecs.md")]
    mod architecture_ecs {}
    #[doc = include_str!("../../../docs/architecture/scene-format.md")]
    mod architecture_scene_format {}
    #[doc = include_str!("../../../docs/architecture/scene-driven-games.md")]
    mod architecture_scene_driven_games {}
    #[doc = include_str!("../../../docs/getting-started/quick-start.md")]
    mod getting_started_quick_start {}
    #[doc = include_str!("../../../docs/systems/physics.md")]
    mod systems_physics {}
    #[doc = include_str!("../../../docs/systems/ui.md")]
    mod systems_ui {}
    #[doc = include_str!("../../../docs/reference/api.md")]
    mod reference_api {}
}
