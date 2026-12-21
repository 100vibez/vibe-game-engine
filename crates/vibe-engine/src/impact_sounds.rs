//! Things that collide are heard (REQ-AUDIO-014, ADR-0156): the contacts that the physics
//! reports with force (`ContactImpact`) become hits on the surfaces of the two entities.
//!
//! In each fixed step, after the physics of both dimensions, the engine adds the contacts of
//! the step to the window of their pair, and releases the hits whose window closes in it. The
//! voices of a released hit go to [`ImpactVoices`], which the systems of sound start in that
//! frame under the limit on voices, and an [`ImpactHit`] says what was released.

mod hits;

use glam::Vec3;
use vibe_audio::{
    impact_seed, AudioListener, AudioVolumes, Hit, ImpactSound, ImpactVoices, ImpactsByGame,
    SurfaceSounds,
};
use vibe_core::ecs::{
    Entity, EventReader, EventWriter, OptionalRes, Query, Res, ResMut, SystemOrder, With,
};
use vibe_core::{App, FixedTime, GlobalTransform, Phase, PhysicsSystems, Plugin};

use crate::asset_handles::SurfaceAssets;
use crate::assets::Assets;
use hits::{later_steps, Contact, Pair, Windows};

/// A hit that the engine released for a pair of entities that collided: the voices that it
/// gives to the systems of sound in this frame (REQ-AUDIO-014). A hit far quieter than the
/// loudest of its step is not released.
#[derive(Clone, Debug, PartialEq)]
pub struct ImpactHit {
    /// The two entities, the lower first.
    pub pair: (Entity, Entity),
    /// The fixed step of its first contact, counted from 1 since the app started.
    pub first_step: u64,
    /// The fixed step in which its window closed and it was released.
    pub step: u64,
    /// How many contacts of the pair its window held.
    pub contacts: u32,
    /// The point of its loudest contact.
    pub point: Vec3,
    /// Its speed in m/s: the impulse of the loudest contact through the masses that move.
    pub speed: f32,
    /// The voice of each entity with a surface, the lower entity's first.
    pub voices: Vec<ImpactHitVoice>,
}
vibe_core::event!(ImpactHit);

/// One voice of an [`ImpactHit`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactHitVoice {
    /// The entity whose surface sounds.
    pub entity: Entity,
    /// Its surface, its hit with its size and seed, the point and the strength.
    pub sound: ImpactSound,
    /// The level at which the listener hears it when it is released.
    pub level: f32,
}

impl ImpactHit {
    /// Its level: the largest level of its voices.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.voices
            .iter()
            .fold(0.0_f32, |top, voice| top.max(voice.level))
    }
}

/// Plays the hits of the contacts of the physics, in 3D and, with the feature `physics-2d`,
/// in 2D. `DefaultPlugins` has it.
pub struct ImpactSoundsPlugin;

impl Plugin for ImpactSoundsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().insert_resource(Impacts::default());
        if !app.world().contains_resource::<ImpactVoices>() {
            app.world_mut().insert_resource(ImpactVoices::default());
        }
        app.add_event::<ImpactHit>()
            .add_event::<vibe_physics::ContactImpact>();
        #[cfg(feature = "physics-2d")]
        app.add_event::<vibe_physics_2d::ContactImpact>();
        let systems = (
            next_step,
            hear_3d,
            #[cfg(feature = "physics-2d")]
            hear_2d,
            release_hits,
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
        "ImpactSoundsPlugin"
    }
}

/// The steps so far, and the open windows of the pairs.
#[derive(Default)]
struct Impacts {
    step: u64,
    windows: Windows,
}
vibe_core::resource!(Impacts);

/// A contact as the physics of either dimension reports it.
struct Reported {
    pair: Pair,
    point: Vec3,
    impulse: f32,
}

/// What moves a collider, as a hit needs it: whether it moves, one over its mass when it is
/// dynamic, and its size.
type Body = (bool, f32, f32);

/// Where the listener is.
type Listeners<'w, 's> = Query<'w, 's, &'static GlobalTransform, With<AudioListener>>;

/// What the voices of a contact read: the surfaces of the entities and the listener.
type Sides<'w, 's> = (
    Query<
        'w,
        's,
        (
            Option<&'static SurfaceAssets>,
            Option<&'static ImpactsByGame>,
        ),
    >,
    OptionalRes<'w, Assets<SurfaceSounds>>,
    Listeners<'w, 's>,
    OptionalRes<'w, AudioVolumes>,
);

fn next_step(mut impacts: ResMut<Impacts>) {
    impacts.step += 1;
}

fn hear_3d(
    mut impacts: ResMut<Impacts>,
    mut reports: EventReader<vibe_physics::ContactImpact>,
    physics: OptionalRes<vibe_physics::PhysicsWorld>,
    fixed: Res<FixedTime>,
    sides: Sides,
) {
    let body = |entity| {
        let body = physics.get()?.collider_body(entity)?;
        Some((body.moves, body.inverse_mass, body.size))
    };
    let later = later_steps(fixed.step());
    for report in reports.read() {
        let reported = Reported {
            pair: pair_of(report.entity_a, report.entity_b),
            point: report.point,
            impulse: report.impulse,
        };
        hear(&mut impacts, later, reported, &body, &sides);
    }
}

#[cfg(feature = "physics-2d")]
fn hear_2d(
    mut impacts: ResMut<Impacts>,
    mut reports: EventReader<vibe_physics_2d::ContactImpact>,
    physics: OptionalRes<vibe_physics_2d::PhysicsWorld>,
    fixed: Res<FixedTime>,
    sides: Sides,
) {
    let body = |entity| {
        let body = physics.get()?.collider_body(entity)?;
        Some((body.moves, body.inverse_mass, body.size))
    };
    let later = later_steps(fixed.step());
    for report in reports.read() {
        let reported = Reported {
            pair: pair_of(report.entity_a, report.entity_b),
            point: report.point.extend(0.0),
            impulse: report.impulse,
        };
        hear(&mut impacts, later, reported, &body, &sides);
    }
}

/// The two entities of a contact, the lower first.
fn pair_of(a: Entity, b: Entity) -> Pair {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Adds a contact to the window of its pair, with the voice of each side that sounds. A pair
/// with an entity that the game voices, and a contact without a voice, are not heard.
fn hear(
    impacts: &mut Impacts,
    later: u64,
    reported: Reported,
    body: &dyn Fn(Entity) -> Option<Body>,
    (surfaces, stores, listeners, volumes): &Sides,
) {
    let (a, b) = reported.pair;
    let marked = |entity| surfaces.get(entity).is_some_and(|(_, mark)| mark.is_some());
    if marked(a) || marked(b) {
        return;
    }
    let bodies = [a, b].map(|entity| body(entity).unwrap_or((false, 0.0, 0.0)));
    // The range of REQ-AUDIO-010: a faster hit sounds as the fastest.
    let speed = (reported.impulse * (bodies[0].1 + bodies[1].1)).clamp(0.0, Hit::FASTEST);
    let step = impacts.step;
    let first_step = impacts.windows.first_step(reported.pair).unwrap_or(step);
    let listener = listeners.iter().next();
    let default_volumes = AudioVolumes::default();
    let volumes = volumes.get().unwrap_or(&default_volumes);
    let mut voices = Vec::new();
    for (entity, (moves, _, size), other_size) in
        [(a, bodies[0], bodies[1].2), (b, bodies[1], bodies[0].2)]
    {
        let Some(description) = surface_of(entity, surfaces, stores.get()) else {
            continue;
        };
        let reference = if description.size.is_finite() {
            description.size.clamp(0.01, 100.0)
        } else {
            vibe_audio::ImpactDescription::default().size
        };
        let size = if moves {
            size
        } else if description.modes == vibe_audio::ModeShape::Water {
            other_size
        } else {
            reference
        };
        let hit = Hit {
            speed,
            size: size.clamp(reference / 4.0, reference * 4.0),
            seed: impact_seed(first_step, reported.pair, entity),
        };
        let sound = ImpactSound::new(description, hit, reported.point);
        voices.push((entity, sound, sound.level(listener, volumes)));
    }
    if voices.is_empty() {
        return;
    }
    let contact = Contact {
        point: reported.point,
        speed,
        voices,
    };
    impacts.windows.add(reported.pair, step, later, contact);
}

/// What the loaded surface of an entity sounds like when it is hit, if it has one.
fn surface_of(
    entity: Entity,
    surfaces: &Query<(Option<&SurfaceAssets>, Option<&ImpactsByGame>)>,
    stores: Option<&Assets<SurfaceSounds>>,
) -> Option<vibe_audio::ImpactDescription> {
    let (handles, _) = surfaces.get(entity)?;
    let sounds = stores?.get(&handles?.sounds())?;
    sounds.impact
}

/// Gives the voices of the hits whose window closes in this step to the systems of sound, in
/// the order of their pairs, and says what was released.
fn release_hits(
    mut impacts: ResMut<Impacts>,
    mut voices: ResMut<ImpactVoices>,
    mut released: EventWriter<ImpactHit>,
    (listeners, volumes): (Listeners, OptionalRes<AudioVolumes>),
) {
    let step = impacts.step;
    let listener = listeners.iter().next();
    let default_volumes = AudioVolumes::default();
    let volumes = volumes.get().unwrap_or(&default_volumes);
    // The levels of the winners as the listener hears them now, for the cutoff of the step.
    let heard_now = |sound: &ImpactSound| sound.level(listener, volumes);
    for hit in impacts.windows.release(step, heard_now) {
        let mut said = Vec::with_capacity(hit.winner.voices.len());
        for (entity, sound, level) in hit.winner.voices {
            voices.push(sound);
            said.push(ImpactHitVoice {
                entity,
                sound,
                level,
            });
        }
        released.send(ImpactHit {
            pair: hit.pair,
            first_step: hit.first_step,
            step,
            contacts: hit.contacts,
            point: hit.winner.point,
            speed: hit.winner.speed,
            voices: said,
        });
    }
}
