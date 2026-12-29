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
//! - [`render`] - Draws the scenes of the engine with the renderer's render graph
//! - [`ui`] - Menus of a game: buttons and labels on the screen
//! - [`editor_channel`] - The channel between the editor and a game that it plays
//! - [`advanced`] - Low-level access for power users

// Math types under vibe namespace
pub mod math;

// Convenience module
mod asset_handles;
mod asset_holds;
mod asset_identities;
mod asset_loader;
mod asset_loading;
mod asset_marks;
mod asset_pack;
mod asset_queue;
mod asset_reload;
mod asset_stores;
mod asset_uses;
mod convenience;
mod first_scene;
mod footsteps;
mod game_fonts;
pub use convenience::DefaultPlugins;
mod model_colliders;

// Render system using render graph pipeline
pub mod render;

// Menus of a game (ADR-0029)
pub mod ui;

// Re-export commonly used render types
pub use render::{setup_renderer, DebugOverlay, FlyCameraPlugin, FlyCameraSettings, RenderState};

// The channel to the editor, for a game that it plays in its Viewport (ADR-0103)
pub mod editor_channel;
pub use editor_channel::EDITOR_CHANNEL;

// Shaders read from the sources in development (ADR-0115, option 7.4)
pub use vibe_renderer::shader_files::SHADER_SOURCES;

// Game builder for scene-driven development
mod frame_trace;
mod game;
mod impact_sounds;
pub use frame_trace::{FrameRecord, FrameTrace, TraceEvent};
pub use game::write_render_choices;
pub use game::{
    read_render_choices, rendering_file, BuildPacksError, Game, InitialSceneError,
    ProjectPacksReport, SceneSource, BUILD_PACKS, RENDERING_FILE, REPORT_SHOWN, SHOWN_LINE,
    START_SCENE, WRITE_COMPONENT_TYPES,
};
pub use open_worlds::Staged;
pub use open_worlds::{
    CellState, LayerState, LoadPoint, WorldLoadSettings, WorldRequest, WorldState, Worlds,
};
pub use scenes::{SceneRequest, SceneState, Scenes};

mod camera_lens;
mod open_worlds;
mod packed_scenes;
mod parallax;
mod scene_assets;
mod scene_components;
mod scene_pack;
mod scene_settings;
mod scenes;
mod sprite_animation;
mod terrain;
#[cfg(feature = "physics-2d")]
mod tile_colliders;
mod tile_layer;
mod world_boxes;
pub use camera_lens::CameraLens;
pub use footsteps::{Foot, Footstep, Footsteps, FootstepsPlugin, DEFAULT_STRIDE};
pub use impact_sounds::{ImpactHit, ImpactHitVoice, ImpactSoundsPlugin};
pub use model_colliders::cook_model_collider;
pub use parallax::Parallax;
pub use scene_assets::{assets_of_scenes, NamedBy, SceneAssets, SceneAssetsError};
pub use scene_components::component_registry;
#[cfg(feature = "physics-2d")]
pub use scene_components::register_physics_2d;
pub use scene_pack::{
    build_scene_pack, build_scene_pack_files, BuiltSceneReport, BuiltWorldReport, LargestUnit,
    PackedSceneError, PackedWorld, PartUnits, ScenePack, ScenePackError, ScenePackReport,
    ScenePackSettings, UnitEntity, UnitJoin, UnitPart, UnitRoot, SCENE_STAMP_NAME,
};
pub use sprite_animation::{SpriteAnimation, SpriteAnimationEnded};
pub use terrain::{Terrain, TerrainPlugin};
#[cfg(feature = "physics-2d")]
pub use tile_colliders::{TileColliders, TileCollidersPlugin};
pub use tile_layer::TileLayer;
pub use world_boxes::model_boxes;

// Re-export all engine modules
pub use vibe_assets as assets;
pub use vibe_audio as audio;
pub use vibe_core as core;
pub use vibe_core::ecs;
pub use vibe_core::{component, event, resource, system_group};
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
        App, Children, CorePlugin, FixedTime, GlobalTransform, Name, Parent, Phase, Plugin, Time,
        Transform, WindowConfig, WindowTheme, WorldClock,
    };

    // ===== RENDERER (High-level) =====
    pub use crate::camera_lens::CameraLens;
    pub use crate::renderer::{
        Camera, CameraView, Material, Mesh, MeshSource, PrimitiveType, Projection, Ray,
    };

    // ===== TEXT =====
    pub use crate::renderer::{
        ScreenPlace, TextAlign, TextFacing, TextInWorld, TextLight, TextLook, TextOnScreen,
        TextUnits,
    };

    // ===== SPRITES =====
    pub use crate::assets::Sheet;
    pub use crate::assets::{Tile, TileGrid};
    pub use crate::parallax::Parallax;
    pub use crate::renderer::{PictureRect, PixelArtView, Sprite, SpriteFacing};
    pub use crate::sprite_animation::{SpriteAnimation, SpriteAnimationEnded};
    pub use crate::tile_layer::TileLayer;

    // ===== MENUS =====
    pub use crate::ui::{BoxLook, Menu, MenuLook, MenuPressed, MenuState, MenuUnits};
    pub use crate::ui::{MenuCommand, MenuControls, MenuFocusMoved};

    // ===== RENDER SETTINGS =====
    pub use crate::render::{FlyCameraPlugin, FlyCameraSettings, RenderConfigResource};
    pub use crate::renderer::{AntiAliasingMode, FixedView, RenderConfig, Smoothing, Tonemapping};

    // ===== LIGHTING =====
    pub use crate::render::{ExcludeFromLampShadow, GlowOfLamp};
    pub use crate::renderer::{AmbientLight, DirectionalLight, PointLight, SpotLight};

    // ===== INPUT =====
    pub use crate::input::{
        CursorGrab, InputActions, InputPlayer, InputRecorder, InputRecording, KeyCode, Keyboard,
        Mouse, MouseButton, Touches,
    };

    // ===== PHYSICS =====
    pub use crate::physics::{
        CharacterController, CharacterMotion, CharacterState, Collider, ColliderShape, Damping,
        ExternalForce, ExternalImpulse, GravityScale, PhysicsConfig, PhysicsPlugin, RigidBodyType,
        Velocity,
    };

    // ===== SCENE (High-level) =====
    pub use crate::scene::{
        ComponentRegistry, EntityBuilder, EntityData, EntityIdMap, InScene, SceneBuilderExt,
        SceneDocument, SceneHandle, SceneSpawner,
    };
    // Scene builder types (for EntityBuilder API)
    pub use crate::scene::{
        ColliderShape as SceneColliderShape, RigidBodyType as SceneRigidBodyType,
    };

    // ===== ASSETS =====
    pub use crate::asset_handles::{
        AssetPlugin, AudioSourceAssets, ColliderAssets, MaterialAssets, MenuAssets, MeshAssets,
        SkyboxAssets, SpriteAnimationAssets, SpriteAssets, SurfaceAssets, TextInWorldAssets,
        TextOnScreenAssets, TileLayerAssets,
    };
    pub use crate::asset_holds::{AssetHolds, HeldAsset};
    pub use crate::asset_loading::{AssetFailed, AssetLoaded};
    pub use crate::asset_marks::{FailedAssets, WaitingForAssets};
    pub use crate::asset_queue::{AssetBudget, AssetQueue};
    pub use crate::asset_uses::AssetRemovalWait;
    pub use crate::assets::{
        AssetNames, AssetReader, AssetRoot, Assets, EncodedImage, Handle, LoadState,
    };
    pub use crate::model_colliders::ModelColliders;
    pub use vibe_text::FontFile;

    // ===== AUDIO =====
    pub use crate::audio::{
        AudioGroup, AudioListener, AudioOutput, AudioPlugin, AudioSettings, AudioSource,
        AudioVolumes, DripSound, FireSound, PourSound, RainSound, Sound, SoundEnd, StreamSound,
        StreamedSound, Surface, SurfaceSounds, WindSound,
    };

    // ===== CONVENIENCE =====
    pub use crate::DefaultPlugins;

    // ===== GAME BUILDER =====
    pub use crate::{
        CellState, LayerState, LoadPoint, WorldLoadSettings, WorldRequest, WorldState, Worlds,
    };
    pub use crate::{Game, SceneRequest, SceneSource, SceneState, Scenes, Staged};

    // ===== ECS =====
    // The names that most games need. The whole list is `vibe_engine::ecs`.
    pub use vibe_core::ecs::{
        component, event, resource, system_group, Commands, Component, Entity, OptionalRes, Query,
        Res, ResMut, Resource, SystemOrder, With, Without, World,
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
/// use vibe_engine::advanced::RenderContext;
/// ```
pub mod advanced {
    //! Low-level access for advanced use cases.

    /// Direct access to the wgpu render context.
    pub use crate::renderer::RenderContext;

    /// Direct access to the physics world.
    pub use crate::physics::PhysicsWorld;

    /// Full math library access.
    pub mod math {
        pub use glam::*;
    }

    /// The serialization library, for the components of a game (REQ-SCENE-042).
    ///
    /// A game that depends on `vibe-engine` alone derives `Serialize` and `Deserialize` for
    /// its components with this path, and needs no `serde` of its own:
    ///
    /// ```
    /// use vibe_engine::advanced::serde::{Deserialize, Serialize};
    /// use vibe_engine::ecs::component;
    /// use vibe_engine::Game;
    ///
    /// #[derive(Serialize, Deserialize)]
    /// #[serde(crate = "vibe_engine::advanced::serde")]
    /// struct Health {
    ///     current: u32,
    /// }
    /// component!(Health);
    ///
    /// let game = Game::new().register_component::<Health>("Health");
    /// ```
    pub use ::serde;

    /// UUID type for entity identification.
    pub use uuid::Uuid;

    /// Render pipelines for custom rendering.
    pub use crate::renderer::{UnlitPipeline, Vertex};

    /// Low-level mesh types.
    pub use crate::renderer::{GpuMesh, MeshData};

    /// Camera uniform for shader binding.
    pub use crate::renderer::CameraUniform;

    /// Detailed render settings for fine-grained control.
    pub mod render_settings {
        pub use crate::renderer::csm::CsmConfig;
        pub use crate::renderer::ssr::SsrSettings;
        pub use crate::renderer::{DebugSettings, DebugVisualization};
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
    #[doc = include_str!("../../../docs/rendering/sprites.md")]
    mod sprites {}
    #[doc = include_str!("../../../docs/rendering/sheets.md")]
    mod sheets {}
    #[doc = include_str!("../../../docs/rendering/tile-maps.md")]
    mod tile_maps {}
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
    #[doc = include_str!("../../../docs/architecture/app-and-frame-loop.md")]
    mod architecture_app_and_frame_loop {}
    #[doc = include_str!("../../../docs/architecture/ecs.md")]
    mod architecture_ecs {}
    #[doc = include_str!("../../../docs/scenes/scene-format.md")]
    mod scenes_scene_format {}
    #[doc = include_str!("../../../docs/scenes/scene-driven-games.md")]
    mod scenes_scene_driven_games {}
    #[doc = include_str!("../../../docs/getting-started/quick-start.md")]
    mod getting_started_quick_start {}
    #[doc = include_str!("../../../docs/getting-started/a-small-2d-game.md")]
    mod getting_started_a_small_2d_game {}
    #[doc = include_str!("../../../docs/systems/audio.md")]
    mod systems_audio {}
    #[doc = include_str!("../../../docs/systems/input.md")]
    mod systems_input {}
    #[doc = include_str!("../../../docs/systems/physics.md")]
    mod systems_physics {}
    #[doc = include_str!("../../../docs/systems/roads.md")]
    mod systems_roads {}
    #[doc = include_str!("../../../docs/systems/text.md")]
    mod systems_text {}
    #[doc = include_str!("../../../docs/systems/ui.md")]
    mod systems_ui {}
    #[doc = include_str!("../../../docs/reference/api.md")]
    mod reference_api {}
}

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
