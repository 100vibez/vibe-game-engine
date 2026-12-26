//! The components of the demo, which its scenes name.
//!
//! Each is registered with `Game::register_component` under the name of its type, so a scene
//! writes `"Door": { "speed": 2.0 }`. A field that a scene leaves out takes its default; a
//! field marked as kept by the game is not in the scene, and the systems of the demo write
//! it.

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::scene::EntityRef;

/// The player: a character that walks and jumps with the actions of the demo, looks through
/// the camera under it, and picks things up.
///
/// The entity also needs what a character needs: `RigidBody` `KinematicPositionBased`, a
/// capsule `Collider` and a `CharacterController`. Its child with a `Camera` is the view,
/// which the mouse turns; the capsule itself does not turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde", default)]
pub struct Player {
    /// The speed of walking, in metres per second. Default 4.
    pub walk_speed: f32,
    /// How far from the eye the player reaches to pick a thing up, in metres. Default 2.5.
    pub reach: f32,
    /// The speed, in metres per second, with which a carried thing is thrown. Default 8.
    pub throw_speed: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            walk_speed: 4.0,
            reach: 2.5,
            throw_speed: 8.0,
        }
    }
}

/// What the player does and holds, kept by the systems of the demo. It is not in a scene:
/// the demo gives it to each entity with a [`Player`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerState {
    /// The camera under the player, through which it looks.
    pub view: Option<Entity>,
    /// How far the view is turned to the left from -Z, in radians.
    pub yaw: f32,
    /// How far the view is turned up from the horizon, in radians.
    pub pitch: f32,
    /// The thing that the player carries.
    pub carrying: Option<Entity>,
    /// The player asked to pick up or to drop, in this frame; the next fixed step does it.
    pub wants_use: bool,
    /// The player asked to throw, in this frame; the next fixed step does it.
    pub wants_throw: bool,
}

/// A dynamic body that the player picks up, carries in front of the view, drops and throws.
///
/// The entity also needs `RigidBody` `Dynamic` and a `Collider`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde", default)]
pub struct Pickup {
    /// How far in front of the eye the body is held, in metres. Default 1.6.
    pub hold_distance: f32,
}

impl Default for Pickup {
    fn default() -> Self {
        Self { hold_distance: 1.6 }
    }
}

/// A plate on the ground, pressed while a body or the player is on it. It opens its door.
///
/// The entity also needs a `Collider` with a `Box` shape: the top of the box is what is
/// pressed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct PressurePlate {
    /// The door that the plate opens. A door with several plates opens while all are
    /// pressed.
    pub door: EntityRef,
    /// Whether something is on the plate. Kept by the game.
    #[serde(skip)]
    pub pressed: bool,
}

/// A door slides open when every plate that names it is pressed and its
/// [`PoweredDoor`], if present, has power. A door with neither stays closed.
///
/// The entity also needs `RigidBody` `KinematicPositionBased` and a `Collider`, so that it
/// pushes what is in its way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde", default)]
pub struct Door {
    /// Where the open door is, from where it is closed, in metres. Default 3.05 down, into
    /// the ground.
    pub open_offset: Vec3,
    /// The speed of the door, in metres per second. Default 2.
    pub speed: f32,
    /// Where the door is closed: where it was when the game first saw it. Kept by the game.
    #[serde(skip)]
    pub closed_at: Option<Vec3>,
    /// How far the door is open, from 0 (closed) to 1 (open). Kept by the game.
    #[serde(skip)]
    pub open: f32,
}

impl Default for Door {
    fn default() -> Self {
        Self {
            open_offset: Vec3::new(0.0, -3.05, 0.0),
            speed: 2.0,
            closed_at: None,
            open: 0.0,
        }
    }
}

/// A place that ends the level: when the player enters its collider, the game changes to the
/// next scene.
///
/// The entity also needs a `Collider` that is a sensor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct LevelExit {
    /// The next scene, an asset: its identity, or its path in the project, such as
    /// `Content/Scenes/Room.vscene`.
    pub scene: String,
}

vibe_engine::component!(Player);
vibe_engine::component!(PlayerState);
vibe_engine::component!(Pickup);
vibe_engine::component!(PressurePlate);
vibe_engine::component!(Door);
vibe_engine::component!(LevelExit);

/// A switch with a collider within reach of the player's Use ray.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct Lever {
    /// Once used, this lever stays on until the scene is loaded again.
    #[serde(skip)]
    pub powered: bool,
}

/// The powered branch of a lamp. Keep its fixture outside this branch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct PoweredLight {
    /// The switch that powers this lamp.
    pub lever: EntityRef,
    /// Seconds after the switch is used before the lamp lights.
    pub delay: f32,
    /// Whether the delay has elapsed in this run of the level.
    #[serde(skip)]
    pub lit: bool,
}

/// A door with this component needs power as well as any pressure plates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct PoweredDoor {
    /// The switch that powers this door.
    pub lever: EntityRef,
}

vibe_engine::component!(Lever);
vibe_engine::component!(PoweredLight);
vibe_engine::component!(PoweredDoor);

/// The final switch of the Tower, used once within reach.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
pub struct LastSwitch {
    #[serde(skip)]
    pub(crate) pressed: bool,
    #[serde(skip)]
    pub(crate) sent: bool,
}
vibe_engine::component!(LastSwitch);
