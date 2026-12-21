//! The voices of the steps of characters on surfaces (REQ-AUDIO-026, ADR-0162): the engine
//! puts each step that it takes on a surface with steps in [`StepVoices`], and the systems of
//! sound start it in the same frame, within the limit on voices, as a computed sound placed
//! at the character.

use std::hash::Hash;

use glam::Vec3;
use vibe_core::ecs::Entity;
use vibe_core::{GlobalTransform, Transform};

use crate::computed::{Computed, ComputedSource};
use crate::impacts::Mixer;
use crate::limit::{level_of, Rank};
use crate::output::{AudioOutput, Playing, SEEDS};
use crate::synth::random::Random;
use crate::synth::{Step, StepsDescription};
use crate::systems::{gains_of, Ear};
use crate::volumes::AudioVolumes;
use crate::AudioSource;

/// The priority of the voices of steps: below the default of a source, 0, so a step takes
/// only a voice that is free or that a step or a hit holds (REQ-AUDIO-026, criterion 7).
pub const STEP_PRIORITY: i32 = -1;

/// One step to be heard: the steps of its ground, the step on them, the silence before it
/// and where it is heard.
#[derive(Clone, Debug, PartialEq)]
pub struct StepSound {
    /// The steps of the surface of the ground.
    pub description: StepsDescription,
    /// The force, the gap from heel to toe and the seed of the step.
    pub step: Step,
    /// The seconds of silence at the start of the voice, before the step.
    pub delay: f32,
    /// Where the step is heard: the character's position after its fixed step.
    pub point: Vec3,
}

impl StepSound {
    /// The gains of its channels, heard as a placed source with the defaults, in the group
    /// `Effects`.
    pub(crate) fn gains(&self, ear: Option<Ear>, volumes: &AudioVolumes) -> (f32, f32) {
        let place = GlobalTransform::from(Transform::from_position(self.point));
        gains_of(&AudioSource::default(), Some(&place), ear, volumes)
    }
}

/// The seed of step `index` of `character` in fixed step `step`: made from the seed of the
/// output and these alone, so that it does not depend on the frames or on which other sounds
/// start (REQ-AUDIO-025, criterion 8).
#[must_use]
pub fn step_seed(step: u64, character: Entity, index: u32) -> u64 {
    use std::hash::Hasher;
    let mut mixer = Mixer(SEEDS);
    ("step", step, character, index).hash(&mut mixer);
    mixer.finish()
}

/// What a step draws from its seed (REQ-AUDIO-025, criteria 6 and 7): the values that vary
/// from one step to the next, the same on every machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepDraw {
    /// The seconds from the first sample of its voice to its sound: 0 to 0.012.
    pub delay: f32,
    /// The factor of its force: 0.85 to 1.1.
    pub factor: f32,
    /// The seconds from heel to toe: 0.085 to 0.125.
    pub gap: f32,
    /// The seconds by which the second foot of a landing comes after the first: 0.03 to 0.06.
    pub later: f32,
    /// The seed of its sound, which tunes its resonances (REQ-AUDIO-024).
    pub tuning: u64,
}

impl StepDraw {
    /// The values that the step of `seed` draws.
    ///
    /// ```
    /// use vibe_audio::StepDraw;
    ///
    /// let drawn = StepDraw::of(7);
    /// assert!((0.0..=0.012).contains(&drawn.delay));
    /// assert_eq!(drawn, StepDraw::of(7));
    /// ```
    #[must_use]
    pub fn of(seed: u64) -> Self {
        let mut random = Random::new(seed);
        let mut between = |low: f32, high: f32| {
            let unit = f32::midpoint(random.signed(), 1.0);
            low + (high - low) * unit
        };
        let delay = between(0.0, 0.012);
        let factor = between(0.85, 1.1);
        let gap = between(0.085, 0.125);
        let later = between(0.03, 0.06);
        Self {
            delay,
            factor,
            gap,
            later,
            tuning: random.next_u64(),
        }
    }
}

/// The steps that the engine took in this frame, which the systems of sound start in it. The
/// systems take them in the order in which they were put, after the voices of hits.
#[derive(Default)]
pub struct StepVoices {
    queued: Vec<StepSound>,
}
vibe_core::resource!(StepVoices);

impl StepVoices {
    /// Puts a step in the queue of this frame.
    pub fn push(&mut self, sound: StepSound) {
        self.queued.push(sound);
    }

    /// Takes the steps of the frame.
    pub(crate) fn take(&mut self) -> Vec<StepSound> {
        std::mem::take(&mut self.queued)
    }
}

/// A step as a computed sound: the silence of its delay, then its samples, computed whole
/// when the voice starts.
struct Stepped(StepSound);

impl ComputedSource for Stepped {
    type Samples = std::vec::IntoIter<f32>;

    fn samples(&self, _: u64, rate: u32) -> Self::Samples {
        let silent = (self.0.delay.clamp(0.0, 1.0) * rate as f32).round() as usize;
        let step = self.0.description.render(self.0.step, rate);
        let mut samples = vec![0.0; silent];
        samples.extend(step);
        samples.into_iter()
    }
}

/// A voice of a step that plays.
pub(crate) struct StepPlaying {
    pub id: u64,
    pub sound: StepSound,
    pub playing: Playing,
}

impl AudioOutput {
    /// The steps whose voices play now.
    pub fn steps(&self) -> impl Iterator<Item = &StepSound> {
        self.steps.iter().map(|playing| &playing.sound)
    }

    /// Starts the voice of a step, with the gains of its place: its samples are computed now.
    /// The limit on voices was checked.
    pub(crate) fn start_step(&mut self, sound: StepSound, gains: (f32, f32)) {
        let Some(rate) = self.rate() else {
            return;
        };
        let seed = sound.step.seed;
        let samples = Computed::new(Stepped(sound.clone()), seed, rate, false);
        let rank = step_rank(&sound, gains);
        let Some(playing) = self.new_voice(Box::new(samples), (true, false), (gains, 1.0), rank)
        else {
            return;
        };
        let id = playing.started;
        self.steps.push(StepPlaying { id, sound, playing });
    }

    /// Fades out the voice of a step, which gives its voice to another.
    pub(crate) fn step_gives_way(&mut self, id: u64) {
        let Some(index) = self.steps.iter().position(|step| step.id == id) else {
            return;
        };
        let step = self.steps.swap_remove(index);
        step.playing.controls.fade_out();
        self.impacts_fading.push(step.playing);
    }

    /// Forgets the voices of steps that ended, and gives each other one its gains and its
    /// rank for this frame.
    pub(crate) fn play_steps(&mut self, ear: Option<Ear>, volumes: &AudioVolumes) {
        self.steps.retain(|step| !step.playing.player.empty());
        for step in &mut self.steps {
            let gains = step.sound.gains(ear, volumes);
            step.playing.controls.set(gains);
            step.playing.rank = step_rank(&step.sound, gains);
        }
    }
}

/// The rank of a voice of a step heard with `gains`: its level counts its force.
pub(crate) fn step_rank(sound: &StepSound, gains: (f32, f32)) -> Rank {
    Rank {
        kept: false,
        priority: STEP_PRIORITY,
        level: level_of(gains) * sound.step.force,
    }
}
