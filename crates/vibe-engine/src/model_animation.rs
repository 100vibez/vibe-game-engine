//! Models that play the clips of their file or of another one (REQ-SCENE-059,
//! `docs/decisions/ADR-0220-figures-are-posed-on-the-cpu-and-the-skin-is-moved-once.md`).
//!
//! [`ModelAnimation`] is the component. [`advance_clips`] moves its clips on in each fixed step,
//! and [`pose_models`] writes the [`ModelPose`] beside it for the picture of the frame.

mod assets;
mod play;
mod pose;
mod systems;

use std::sync::Arc;

use glam::Mat4;
use serde::{Deserialize, Serialize};

pub use assets::ModelAnimationAssets;
use play::Playing;
pub(crate) use systems::{advance_clips, pose_models, ClipBindings};

/// Moves the parts of the model that the [`Mesh`](vibe_renderer::Mesh) of its entity shows, with
/// one clip or with a mix of several.
///
/// A clip moves nodes of the model, and each mesh goes with its node. The clips are those of
/// the file of the model, or of [`file`](Self::file), whose nodes are found by their names.
///
/// When [`clips`](Self::clips) changes, the pose goes over from the old mix to the new one in
/// [`change_seconds`](Self::change_seconds). A clip that is new in the list starts at its first
/// pose, and one that is in it already goes on. The first mix of a model is there at once.
///
/// The time moves in the fixed steps of the simulation and stands still while the
/// [`WorldClock`](vibe_core::WorldClock) is paused. A change that a game makes is seen by the
/// next step. The picture shows the pose between the last two steps, at the same moment as what
/// physics moves.
///
/// The pose is only for the eyes. A collider made from the model, its box and every rule of the
/// physics keep the model at rest, so that a match has the same result whatever is drawn.
///
/// ```
/// use vibe_engine::prelude::*;
///
/// fn spawn_figure(mut commands: Commands) {
///     commands.spawn((
///         Transform::default(),
///         Mesh::asset("models/figure.glb"),
///         ModelAnimation::new("stand"),
///     ));
/// }
///
/// fn choose_clip(mut figures: Query<(&Velocity, &mut ModelAnimation)>) {
///     for (velocity, mut animation) in &mut figures {
///         let speed = Vec3::from(velocity.linear).length();
///         if speed < 0.1 {
///             animation.play("stand");
///         } else {
///             // The clip was made for 1.4 metres a second.
///             animation.play("walk").speed = speed / 1.4;
///         }
///     }
/// }
/// ```
///
/// In a scene file, a field that is left out has its default:
///
/// ```json
/// "ModelAnimation": { "clips": [{ "name": "walk" }], "change_seconds": 0.3 }
/// ```
///
/// Where the clips are is not written into a scene file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelAnimation {
    /// The model file with the clips, as its path against the asset root. Empty: the file of
    /// the model that is shown.
    pub file: String,
    /// What plays. Without a clip the model goes back to its place at rest.
    pub clips: Vec<PlayedClip>,
    /// How long it takes to go over from one clip to another, in seconds. A smaller change of
    /// the weights takes its part of it. Default: 0.2.
    pub change_seconds: f32,
    #[serde(skip)]
    playing: Playing,
}
vibe_core::component!(ModelAnimation);

/// A clip in the mix of a [`ModelAnimation`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayedClip {
    /// The name of the clip in its file. In a list, only the first clip with a name counts.
    pub name: String,
    /// The factor on the speed: with 2 the clip takes half its time. With 0, a number below it
    /// or one that is not finite, the clip stands still. Default: 1.
    pub speed: f32,
    /// The part of the clip in the mix, against the sum of the weights of all. A clip with the
    /// weight 0 is not seen and its time goes on, so clips that are listed together stay in
    /// step with each other. Default: 1.
    pub weight: f32,
    /// Whether the clip starts again after its last pose. Otherwise the last pose stays.
    /// Default: yes.
    pub looped: bool,
}

impl Default for PlayedClip {
    fn default() -> Self {
        Self {
            name: String::new(),
            speed: 1.0,
            weight: 1.0,
            looped: true,
        }
    }
}

impl PlayedClip {
    /// A clip that plays again and again.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Sets the part of the clip in the mix.
    #[must_use]
    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the factor on the speed.
    #[must_use]
    pub fn with_speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// The same, but the clip plays once.
    #[must_use]
    pub fn once(mut self) -> Self {
        self.looped = false;
        self
    }
}

impl Default for ModelAnimation {
    fn default() -> Self {
        Self {
            file: String::new(),
            clips: Vec::new(),
            change_seconds: 0.2,
            playing: Playing::default(),
        }
    }
}

impl ModelAnimation {
    /// Plays a clip of the model again and again.
    #[must_use]
    pub fn new(clip: impl Into<String>) -> Self {
        Self::of([PlayedClip::new(clip)])
    }

    /// Plays a mix of clips.
    #[must_use]
    pub fn of(clips: impl IntoIterator<Item = PlayedClip>) -> Self {
        Self {
            clips: clips.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Takes the clips from another model file.
    #[must_use]
    pub fn from_file(mut self, file: impl Into<String>) -> Self {
        self.file = file.into();
        self
    }

    /// Sets how long it takes to go over from one clip to another.
    #[must_use]
    pub fn with_change_seconds(mut self, seconds: f32) -> Self {
        self.change_seconds = seconds;
        self
    }

    /// Plays one clip again and again in place of what plays now, and gives it, so that a game
    /// can set its speed. A clip that plays already goes on, so a system can call this in every
    /// frame.
    pub fn play(&mut self, name: &str) -> &mut PlayedClip {
        let clip = self.only(name);
        clip.looped = true;
        clip.weight = 1.0;
        clip
    }

    /// Plays one clip once in place of what plays now, from its first pose, also when it plays
    /// already.
    pub fn play_once(&mut self, name: &str) -> &mut PlayedClip {
        self.playing.restart(name);
        let clip = self.only(name);
        clip.looped = false;
        clip.weight = 1.0;
        clip
    }

    /// Whether a clip that plays once has come to its last pose.
    #[must_use]
    pub fn has_ended(&self, name: &str) -> bool {
        self.playing.has_ended(name)
    }

    /// The clip `name` as the only one of the list, with the speed that it had there.
    fn only(&mut self, name: &str) -> &mut PlayedClip {
        let known = self.clips.iter().position(|clip| clip.name == name);
        if let Some(known) = known {
            self.clips.swap(0, known);
        } else {
            self.clips.insert(0, PlayedClip::new(name));
        }
        self.clips.truncate(1);
        &mut self.clips[0]
    }
}

/// Where the nodes of a model are in the picture of this frame. The engine writes it for an
/// entity with a [`ModelAnimation`], and a game only reads it.
///
/// A model without one is drawn at rest.
#[derive(Clone, Debug)]
pub struct ModelPose(Arc<[Mat4]>);
vibe_core::component!(ModelPose);

impl ModelPose {
    pub(crate) fn new(places: Vec<Mat4>) -> Self {
        Self(places.into())
    }

    /// The place of each node relative to the origin of the model, in the order of
    /// [`Model::nodes`](vibe_assets::Model::nodes).
    #[must_use]
    pub fn places(&self) -> &[Mat4] {
        &self.0
    }

    /// Whether both are the same pose, which was not made again.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
