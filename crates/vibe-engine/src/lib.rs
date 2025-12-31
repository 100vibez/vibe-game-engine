//! Vibe Game Engine - Umbrella crate.
//!
//! This is the main entry point for the Vibe game engine. It re-exports all
//! engine modules for convenient access.
//!
//! # Example
//!
//! ```rust,no_run
//! use vibe_engine::prelude::*;
//!
//! fn main() {
//!     let mut app = App::new();
//!     app.add_plugin(CorePlugin)
//!         .insert_resource(WindowConfig::default());
//!     app.run();
//! }
//! ```

// Re-export all engine modules
pub use vibe_assets as assets;
pub use vibe_audio as audio;
pub use vibe_core as core;
pub use vibe_input as input;
pub use vibe_physics as physics;
pub use vibe_renderer as renderer;
pub use vibe_scene as scene;

/// Prelude module for convenient imports.
pub mod prelude {
    // Core engine types
    pub use crate::core::{
        App,
        // Components
        Children,
        ChildrenIds,
        CorePlugin,
        EntityId,
        GlobalTransform,
        Name,
        Parent,
        ParentId,
        Plugin,
        Time,
        Transform,
        WindowConfig,
        WindowHandle,
    };

    // Renderer types
    pub use crate::renderer::{
        Camera, CameraUniform, GpuMesh, Material, Mesh, MeshData, MeshSource, ModelUniform,
        PrimitiveType, Projection, RenderContext, RenderError, RenderPlugin, Renderer,
        TexturedPipeline, UnlitPipeline, Vertex,
    };

    // Input types
    pub use crate::input::{
        ActionBindings, InputActions, InputBinding, KeyCode, Keyboard, Mouse, MouseButton, Touch,
        TouchPhase, Touches,
    };

    // Asset types
    pub use crate::assets::{
        AssetId, AssetMeta, AssetPath, AssetType, Assets, GltfError, GltfLoader, GltfMaterial,
        GltfMesh, GltfPrimitive, GltfScene, GltfTexture, Handle, HandleUntyped, LoadState, Texture,
        TextureError, TextureFormat, TextureLoader,
    };

    // Scene types
    pub use crate::scene::{ComponentData, EntityData, SceneDocument, SceneError, SceneSpawner};

    // Audio types
    pub use crate::audio::AudioEngine;

    // Physics types
    pub use crate::physics::{
        Collider, ColliderShape, Damping, ExternalForce, ExternalImpulse, GravityScale,
        PhysicsConfig, PhysicsPlugin, PhysicsWorld, RayHit, RigidBodyType, Velocity,
    };

    // Re-export bevy_ecs prelude for convenience
    pub use bevy_ecs::prelude::*;

    // Re-export common types
    pub use serde::{Deserialize, Serialize};
    pub use uuid::Uuid;
}

/// Version information for the entire engine.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
