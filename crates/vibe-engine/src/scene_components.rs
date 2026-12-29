//! The component types that a scene of a game can have.

use vibe_audio::{AudioListener, AudioSource, Surface};
use vibe_physics::{
    Ccd, CharacterController, Collider, CollisionGroups, Damping, ExternalForce, GravityScale,
    LockedAxes, RigidBodyType, Velocity,
};
use vibe_scene::{ComponentRegistry, ComponentType, FieldKind};

use crate::camera_lens::CameraLens;
use crate::parallax::Parallax;
use crate::sprite_animation::SpriteAnimation;
use crate::tile_layer::TileLayer;

#[cfg(feature = "physics-2d")]
mod physics_2d;
#[cfg(feature = "physics-2d")]
pub use physics_2d::register_physics_2d;

/// The registry that a [`Game`](crate::Game) spawns its scenes with: the built-in components
/// of the scene crate, the physics components, the sound components, the menus, what sprites play,
/// the layers of tile maps and the layers that follow the camera.
///
/// | Name in a scene | Type |
/// |---|---|
/// | `RigidBody` | [`RigidBodyType`] |
/// | `Collider` | [`Collider`]; a field that is left out takes its default |
/// | `CharacterController` | [`CharacterController`]; a field that is left out takes its default |
/// | `Menu` | [`Menu`](crate::ui::Menu); a field that is left out takes its default |
/// | `SpriteAnimation` | [`SpriteAnimation`]; a field that is left out takes its default |
/// | `TileLayer` | [`TileLayer`]; a field that is left out takes its default |
/// | `CameraLens` | [`CameraLens`]; a field that is left out takes its default |
/// | `Parallax` | [`Parallax`]; a field that is left out takes its default |
/// | `AudioSource` | [`AudioSource`]; a field that is left out takes its default |
/// | `AudioListener` | [`AudioListener`], written `{}` |
/// | `Surface` | [`Surface`], the `.vsurface` file of what an entity is made of |
/// | `Velocity` | [`Velocity`]; a field that is left out takes its default |
/// | `GravityScale` | [`GravityScale`], written as a number |
/// | `Damping` | [`Damping`]; a field that is left out takes its default |
/// | `LockedAxes` | [`LockedAxes`]; a field that is left out takes its default |
/// | `Ccd` | [`Ccd`], `"Disabled"` or `"Enabled"` |
/// | `CollisionGroups` | [`CollisionGroups`]; a field that is left out takes its default |
/// | `ExternalForce` | [`ExternalForce`]; a field that is left out takes its default |
///
/// The components of the physics in 2D are not in it: a 2D game adds them with
/// `Game::register_physics_2d`, with the feature `physics-2d`.
///
/// `ExternalImpulse` is not in a scene: it is applied in one step and then cleared, and a
/// body that starts moving has a `Velocity` (REQ-SCENE-043).
///
/// A `Collider` adds the box of its shape to the box of its entity, when the boxes of a
/// world are computed ([`EntityBoxes`](vibe_scene::EntityBoxes)).
///
/// A program that spawns scenes without `Game` inserts this registry into its world as a
/// resource, or the spawner knows only the built-in components.
#[must_use]
pub fn component_registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    crate::render::ExcludeFromLampShadow::register(&mut registry);
    crate::render::GlowOfLamp::register(&mut registry);
    registry.register::<RigidBodyType>("RigidBody");
    registry.register_with_defaults::<Collider>("Collider");
    registry.describe(impacts(
        ComponentType::of::<Collider>("Collider")
            .field("local_position", vibe_scene::FieldKind::Vector)
            .field("local_rotation_degrees", vibe_scene::FieldKind::Vector)
            .field("shape.ModelTriMesh.model", FieldKind::asset(&MODELS))
            .field("shape.ModelConvexHull.model", FieldKind::asset(&MODELS))
            .unit("local_position", "m")
            .unit("local_rotation_degrees", "°"),
    ));
    registry.register_with_defaults::<CharacterController>("CharacterController");
    registry.register::<crate::ui::Menu>("Menu");
    let menu = ComponentType::of::<crate::ui::Menu>("Menu");
    registry.describe(menu.field("look.text.font", FieldKind::asset(&["ttf", "otf"])));
    registry.register_with_defaults::<SpriteAnimation>("SpriteAnimation");
    let animation = ComponentType::of::<SpriteAnimation>("SpriteAnimation");
    registry.describe(animation.field("sheet", FieldKind::asset(&["vsheet"])));
    registry.register_with_defaults::<TileLayer>("TileLayer");
    let layer = ComponentType::of::<TileLayer>("TileLayer")
        .field("map", FieldKind::asset(&["vtiles"]))
        .field("sheet", FieldKind::asset(&["vsheet"]))
        .field("color", FieldKind::Colour);
    registry.describe(layer);
    registry.register_with_defaults::<crate::Terrain>("Terrain");
    registry.register_with_defaults::<Parallax>("Parallax");
    registry.register_with_defaults::<CameraLens>("CameraLens");
    let lens = ComponentType::of::<CameraLens>("CameraLens")
        .field("focus_on", FieldKind::Entity)
        .unit("focus_distance", "m")
        .unit("aperture", "f/")
        .unit("pull_seconds", "s");
    registry.describe(lens);
    registry.extent::<Collider>(crate::world_boxes::extent_of_collider);
    registry.register_with_defaults::<AudioSource>("AudioSource");
    let source = ComponentType::of::<AudioSource>("AudioSource");
    registry.describe(source.field("sound", FieldKind::asset(&SOUNDS)));
    registry.register_with_defaults::<AudioListener>("AudioListener");
    registry.register_with_defaults::<Surface>("Surface");
    let surface = ComponentType::of::<Surface>("Surface");
    registry.describe(surface.field("file", FieldKind::asset(&["vsurface"])));
    register_body_settings(&mut registry);
    registry
}

/// The endings of the models that a field can name.
const MODELS: [&str; 2] = ["glb", "gltf"];

/// The endings of the sounds that the engine plays.
const SOUNDS: [&str; 3] = ["ogg", "wav", "vsound"];

/// The unit of the threshold of the impacts of a collider (REQ-PHYS-032), in 3D and 2D.
pub(crate) fn impacts(collider: ComponentType) -> ComponentType {
    collider.unit("impact_threshold", "N·s")
}

/// The physics components that set how a body moves and what it touches (REQ-SCENE-043).
fn register_body_settings(registry: &mut ComponentRegistry) {
    registry.register_with_defaults::<Velocity>("Velocity");
    registry.register::<GravityScale>("GravityScale");
    registry.register_with_defaults::<Damping>("Damping");
    registry.register_with_defaults::<LockedAxes>("LockedAxes");
    registry.register::<Ccd>("Ccd");
    registry.register_with_defaults::<CollisionGroups>("CollisionGroups");
    registry.register_with_defaults::<ExternalForce>("ExternalForce");
}
