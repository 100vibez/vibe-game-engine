//! Characters are heard walking (REQ-AUDIO-025, REQ-AUDIO-026, ADR-0162): a character of the
//! character controller with [`Footsteps`] takes a step each stride that it walks on the
//! ground and lands on both feet after a fall, and each step sounds as the steps of the
//! surface of its ground.
//!
//! In each fixed step, after the physics of both dimensions, the engine reads what the
//! controller wrote in it (`CharacterState`). Each step that it takes is said by a
//! [`Footstep`], and, when its ground has a loaded surface with steps, goes to
//! [`StepVoices`], which the systems of sound start in that frame under the limit on voices.

mod gait;

use glam::{Vec2, Vec3};
use vibe_audio::synth::Step;
use vibe_audio::{step_seed, StepDraw, StepSound, StepVoices, SurfaceSounds};
use vibe_core::ecs::{Active, Entity, EventWriter, OptionalRes, Query, Res, ResMut, SystemOrder};
use vibe_core::{App, FixedTime, Phase, PhysicsSystems, Plugin, Transform};

use crate::asset_handles::SurfaceAssets;
use crate::assets::Assets;
pub use gait::Foot;
use gait::{Gait, Seen, Taken};

/// The stride of a character that does not say one, in metres.
pub const DEFAULT_STRIDE: f32 = 0.7;

/// Gives a character of the character controller footsteps, in 3D or in 2D: a step each time
/// it has walked its stride on the ground, the first after half a stride, and a landing on
/// both feet when it comes down after a fall.
///
/// ```
/// use vibe_engine::Footsteps;
///
/// let long_legs = Footsteps::with_stride(0.9);
/// assert_eq!(long_legs.stride, 0.9);
/// assert_eq!(Footsteps::default().stride, 0.7);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Footsteps {
    /// The distance walked along the ground from one step to the next, in metres. A stride
    /// shorter than 0.1 m counts as 0.1 m; one that is not a positive finite number gives no
    /// walking steps, only landings. A fixed step takes at most four walking steps: a
    /// character that moves further in one, as when it is placed somewhere else, drops the
    /// rest of the distance.
    pub stride: f32,
    gait: Option<Gait>,
}
vibe_core::component!(Footsteps);

impl Default for Footsteps {
    fn default() -> Self {
        Self::with_stride(DEFAULT_STRIDE)
    }
}

impl Footsteps {
    /// Footsteps with a stride of `stride` metres.
    #[must_use]
    pub fn with_stride(stride: f32) -> Self {
        Self { stride, gait: None }
    }
}

/// A step that a character took (REQ-AUDIO-025): in which fixed step, on which foot, how hard,
/// and what it drew from its seed. It is said whether or not its ground sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footstep {
    /// The character.
    pub character: Entity,
    /// The number of the fixed step in which it was taken, from 1.
    pub step: u64,
    /// Whether it is a foot of a landing.
    pub landing: bool,
    /// The foot.
    pub foot: Foot,
    /// Its force from the speed of the walk or of the fall, from 0.5 to 2.
    pub base_force: f32,
    /// The base force times the weight of the foot and the factor that it drew.
    pub force: f32,
    /// The seconds of silence at the start of its voice.
    pub delay: f32,
    /// The seconds from heel to toe.
    pub gap: f32,
    /// Its seed, from the character, the fixed step and its index in it.
    pub seed: u64,
}
vibe_core::event!(Footstep);

/// Gives footsteps to the characters that have [`Footsteps`], in 3D and, with the feature
/// `physics-2d`, in 2D. `DefaultPlugins` has it.
pub struct FootstepsPlugin;

impl Plugin for FootstepsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().insert_resource(Walks::default());
        if !app.world().contains_resource::<StepVoices>() {
            app.world_mut().insert_resource(StepVoices::default());
        }
        app.add_event::<Footstep>();
        let systems = (
            next_step,
            walk_3d,
            #[cfg(feature = "physics-2d")]
            walk_2d,
        );
        app.add_system_in(
            Phase::FixedStep,
            systems
                .chain()
                .after(PhysicsSystems::Dim3)
                .after(PhysicsSystems::Dim2),
        );
    }

    fn name(&self) -> &'static str {
        "FootstepsPlugin"
    }
}

/// The fixed steps so far.
#[derive(Default)]
struct Walks {
    step: u64,
}
vibe_core::resource!(Walks);

/// What the steps of a fixed step need besides the character: the fixed step, the surfaces
/// of the grounds, and where the steps and their voices go.
type Ground<'w, 's> = (
    Res<'w, Walks>,
    Res<'w, FixedTime>,
    Query<'w, 's, &'static SurfaceAssets>,
    OptionalRes<'w, Assets<SurfaceSounds>>,
    ResMut<'w, StepVoices>,
    EventWriter<'w, Footstep>,
);

fn next_step(mut walks: ResMut<Walks>) {
    walks.step += 1;
}

fn walk_3d(
    mut characters: Query<
        (
            Entity,
            &mut Footsteps,
            &vibe_physics::CharacterState,
            &Transform,
        ),
        Active,
    >,
    mut ground: Ground,
) {
    let length = ground.1.step().as_secs_f32();
    for (character, mut footsteps, state, place) in &mut characters {
        let speed = Vec2::new(state.velocity.x, state.velocity.z).length();
        let seen = seen(
            state.grounded && !state.sliding,
            speed,
            length,
            state.vertical_speed,
        );
        let point = place.position;
        take_steps(
            (character, &mut footsteps, seen),
            (state.ground, point),
            &mut ground,
        );
    }
}

#[cfg(feature = "physics-2d")]
fn walk_2d(
    mut characters: Query<
        (
            Entity,
            &mut Footsteps,
            &vibe_physics_2d::CharacterState,
            &Transform,
        ),
        Active,
    >,
    mut ground: Ground,
) {
    let length = ground.1.step().as_secs_f32();
    for (character, mut footsteps, state, place) in &mut characters {
        let speed = state.velocity.x.abs();
        let seen = seen(
            state.grounded && !state.sliding,
            speed,
            length,
            state.vertical_speed,
        );
        let point = Vec3::new(place.position.x, place.position.y, 0.0);
        take_steps(
            (character, &mut footsteps, seen),
            (state.ground, point),
            &mut ground,
        );
    }
}

/// What the feet need of a fixed step of `length` seconds.
fn seen(on_ground: bool, speed: f32, length: f32, vertical_speed: f32) -> Seen {
    Seen {
        on_ground,
        moved: speed * length,
        speed,
        vertical_speed,
    }
}

/// Takes the steps of a character in this fixed step, says each, and gives the voice of each
/// to the systems of sound when its ground sounds.
fn take_steps(
    (character, footsteps, seen): (Entity, &mut Footsteps, Seen),
    (on, point): (Option<Entity>, Vec3),
    (walks, _, surfaces, stores, voices, said): &mut Ground,
) {
    let stride = footsteps.stride;
    let gait = footsteps.gait.get_or_insert_with(|| Gait::new(stride));
    let taken = gait.advance(seen, stride);
    let mut first_delay = None;
    let steps = on
        .and_then(|ground| surfaces.get(ground))
        .and_then(|handles| stores.get()?.get(&handles.sounds()))
        .and_then(|sounds| sounds.steps.clone());
    for (index, taken) in (0_u32..).zip(taken) {
        let step = drawn(character, walks.step, index, taken, &mut first_delay);
        said.send(step);
        let Some(description) = steps.clone() else {
            continue;
        };
        voices.push(StepSound {
            description,
            step: Step {
                force: step.force,
                gap: step.gap,
                seed: StepDraw::of(step.seed).tuning,
            },
            delay: step.delay,
            point,
        });
    }
}

/// Step `index` of `character` in fixed step `step`, with what it draws from its seed. The
/// second foot of a landing comes after the first by what it draws.
fn drawn(
    character: Entity,
    step: u64,
    index: u32,
    taken: Taken,
    first_delay: &mut Option<f32>,
) -> Footstep {
    let seed = step_seed(step, character, index);
    let draw = StepDraw::of(seed);
    let delay = match (taken.landing, *first_delay) {
        (true, Some(first)) => first + draw.later,
        (true, None) => {
            *first_delay = Some(draw.delay);
            draw.delay
        }
        (false, _) => draw.delay,
    };
    Footstep {
        character,
        step,
        landing: taken.landing,
        foot: taken.foot,
        base_force: taken.base_force,
        force: taken.base_force * taken.foot.weight() * draw.factor,
        delay,
        gap: draw.gap,
        seed,
    }
}
