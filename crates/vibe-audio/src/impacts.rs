//! Hits on surfaces, played as voices that no entity has (REQ-AUDIO-014, ADR-0156).
//!
//! The engine finds the hits in the contacts of the physics and puts the voice of each side
//! of a hit into [`ImpactVoices`]. The systems of sound start them in that frame with the
//! sounds of the sources, under the same limit on voices, at the priority
//! [`IMPACT_PRIORITY`], and place each at the point of its contact.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::Vec3;
use rodio::{Player, SampleRate, Source};
use vibe_core::ecs::Entity;
use vibe_core::{GlobalTransform, Transform};

use crate::computed::{Computed, ComputedSource};
use crate::limit::{level_of, Rank};
use crate::output::{AudioOutput, Mixing, Playing, SEEDS};
use crate::synth::random::Random;
use crate::synth::ImpactVoice;
use crate::systems::{gains_of, Ear};
use crate::voice::{Controls, Playback, Voice};
use crate::volumes::AudioVolumes;
use crate::{AudioSource, Hit, ImpactDescription};

/// The priority of the voices of hits: below the default of a source, 0, so a hit takes only
/// a voice that is free or that another hit holds (REQ-AUDIO-014, criterion 9).
pub const IMPACT_PRIORITY: i32 = -1;

/// The part of a hit, from its start, whose largest sample is its strength.
const STRENGTH_SECONDS: f32 = 0.05;

/// The rate at which the strength is computed.
const STRENGTH_RATE: u32 = 48_000;

/// One voice of a hit: the surface, the hit on it, and where it is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactSound {
    /// What the surface sounds like when it is hit.
    pub description: ImpactDescription,
    /// How fast, how large, and its seed.
    pub hit: Hit,
    /// The point of the contact in the world.
    pub point: Vec3,
    /// The largest sample of the hit, from [`ImpactDescription::strength`].
    pub strength: f32,
}

impl ImpactSound {
    /// The voice of `hit` on `description` at `point`, with its strength.
    #[must_use]
    pub fn new(description: ImpactDescription, hit: Hit, point: Vec3) -> Self {
        Self {
            strength: description.strength(hit),
            description,
            hit,
            point,
        }
    }

    /// The level at which it is heard by `listener`: its strength times the gain of its place
    /// and of the volumes of the group `Effects`. The limit on voices ranks it by this level.
    #[must_use]
    pub fn level(&self, listener: Option<&GlobalTransform>, volumes: &AudioVolumes) -> f32 {
        let ear = listener.map(|listener| (listener.position(), listener.rotation()));
        level_of(self.gains(ear, volumes)) * self.strength
    }

    /// The gains of its channels, heard as a placed source with the defaults.
    pub(crate) fn gains(&self, ear: Option<Ear>, volumes: &AudioVolumes) -> (f32, f32) {
        let place = GlobalTransform::from(Transform::from_position(self.point));
        gains_of(&AudioSource::default(), Some(&place), ear, volumes)
    }
}

impl ImpactDescription {
    /// The strength of a hit at 48,000 samples a second. For solids the peak is estimated
    /// from the first 50 ms; water uses the peak of the complete splash.
    #[must_use]
    pub fn strength(&self, hit: Hit) -> f32 {
        let samples = if self.modes == crate::ModeShape::Water {
            STRENGTH_RATE as usize
        } else {
            (STRENGTH_SECONDS * STRENGTH_RATE as f32) as usize
        };
        let voice = ImpactVoice::new(self, hit, STRENGTH_RATE);
        voice
            .take(samples)
            .fold(0.0, |peak, sample| peak.max(sample.abs()))
    }
}

/// The seed of the voice of `entity` in a hit of `pair` whose first contact was in `step`:
/// made from the seed of the output and these alone, so that it does not depend on which
/// other sounds start (REQ-AUDIO-014, criterion 10).
#[must_use]
pub fn impact_seed(step: u64, pair: (Entity, Entity), entity: Entity) -> u64 {
    let mut mixer = Mixer(SEEDS);
    (step, pair, entity).hash(&mut mixer);
    mixer.finish()
}

/// Mixes what is hashed into a seed, eight bytes at a time, with the generator of the synth:
/// integer operations only, so the seed is the same on every machine and with every
/// compiler, which the hasher of the standard library does not promise.
pub(crate) struct Mixer(pub u64);

impl Hasher for Mixer {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = Random::new(self.0 ^ word).next_u64();
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// The voices of hits that the engine found in this frame, which the systems of sound start
/// in it. The systems take them in the order in which they were put.
#[derive(Default)]
pub struct ImpactVoices {
    queued: Vec<ImpactSound>,
}
vibe_core::resource!(ImpactVoices);

impl ImpactVoices {
    /// Puts a voice in the queue of this frame.
    pub fn push(&mut self, sound: ImpactSound) {
        self.queued.push(sound);
    }

    /// Takes the voices of the frame.
    pub(crate) fn take(&mut self) -> Vec<ImpactSound> {
        std::mem::take(&mut self.queued)
    }
}

/// Marks an entity whose hits the game voices itself: no pair that it is part of sounds, on
/// either side (REQ-AUDIO-014, criterion 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImpactsByGame;
vibe_core::component!(ImpactsByGame);

/// A hit as a computed sound: its seed is that of the hit.
struct Struck(ImpactDescription, Hit);

impl ComputedSource for Struck {
    type Samples = ImpactVoice;

    fn samples(&self, seed: u64, rate: u32) -> ImpactVoice {
        ImpactVoice::new(&self.0, Hit { seed, ..self.1 }, rate)
    }
}

/// A voice of a hit that plays.
pub(crate) struct ImpactPlaying {
    pub id: u64,
    pub sound: ImpactSound,
    pub playing: Playing,
}

impl AudioOutput {
    /// The hits whose voices play now.
    pub fn impacts(&self) -> impl Iterator<Item = &ImpactSound> {
        self.impacts.iter().map(|playing| &playing.sound)
    }

    /// A voice of `samples` in the mixer, placed in the world or not, paused or not, with its
    /// gains and its speed. `None` without an output.
    pub(crate) fn new_voice(
        &mut self,
        samples: Box<dyn Source + Send>,
        (spatial, paused): (bool, bool),
        (gains, speed): ((f32, f32), f32),
        rank: Rank,
    ) -> Option<Playing> {
        let mixing = self.mixing.as_ref()?;
        let controls = Arc::new(Controls::new(gains, speed));
        let voice = Voice::new(samples, spatial, controls.clone());
        // The voice goes into the queue of the player before the queue goes to the mixer:
        // the mixer reads the channels and the rate of the queue when it gets it.
        let (player, queue) = Player::new();
        controls.hold(paused);
        player.append(Playback::new(voice, mixing.rate()));
        mixing.mixer().add(queue);
        let started = self.started;
        self.started += 1;
        Some(Playing {
            player,
            paused,
            controls,
            rank,
            started,
            looped: false,
        })
    }

    /// The samples per second of the output, when it is open.
    pub(crate) fn rate(&self) -> Option<SampleRate> {
        self.mixing.as_ref().map(Mixing::rate)
    }

    /// Starts the voice of a hit, with the gains of its place. The limit on voices was checked.
    pub(crate) fn start_impact(&mut self, sound: ImpactSound, gains: (f32, f32)) {
        let Some(rate) = self.rate() else {
            return;
        };
        let samples = Computed::new(
            Struck(sound.description, sound.hit),
            sound.hit.seed,
            rate,
            false,
        );
        let rank = impact_rank(&sound, gains);
        let Some(playing) = self.new_voice(Box::new(samples), (true, false), (gains, 1.0), rank)
        else {
            return;
        };
        let id = playing.started;
        self.impacts.push(ImpactPlaying { id, sound, playing });
    }

    /// Fades out the voice of a hit, which gives its voice to another.
    pub(crate) fn impact_gives_way(&mut self, id: u64) {
        let Some(index) = self.impacts.iter().position(|impact| impact.id == id) else {
            return;
        };
        let impact = self.impacts.swap_remove(index);
        impact.playing.controls.fade_out();
        self.impacts_fading.push(impact.playing);
    }

    /// Forgets the voices of hits that ended, also those that faded out, and gives each other
    /// one its gains and its rank for this frame.
    pub(crate) fn play_impacts(&mut self, ear: Option<Ear>, volumes: &AudioVolumes) {
        self.impacts.retain(|impact| !impact.playing.player.empty());
        self.impacts_fading.retain(|voice| !voice.player.empty());
        for impact in &mut self.impacts {
            let gains = impact.sound.gains(ear, volumes);
            impact.playing.controls.set(gains);
            impact.playing.rank = impact_rank(&impact.sound, gains);
        }
    }
}

/// The rank of a voice of a hit heard with `gains`: its level counts its strength.
pub(crate) fn impact_rank(sound: &ImpactSound, gains: (f32, f32)) -> Rank {
    Rank {
        kept: false,
        priority: IMPACT_PRIORITY,
        level: level_of(gains) * sound.strength,
    }
}

/// Whether a voice with `gains` would be heard at all.
pub(crate) fn heard_at_all(gains: (f32, f32)) -> bool {
    gains.0 > 0.0 || gains.1 > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SurfaceSounds;

    /// The strength is within 1 dB of the peak of the whole hit, for the surfaces of the
    /// engine at the speeds, sizes and seeds of a game.
    #[test]
    fn req_audio_014_the_strength_is_the_peak_of_the_hit() {
        for name in ["wood", "stone", "metal", "glass"] {
            let path = format!(
                "{}/../../assets/surfaces/{name}.vsurface",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(&path).expect("the surface file");
            let surface = SurfaceSounds::parse(&text).expect("a surface");
            let impact = surface.impact.expect("an impact");
            for (speed, larger, seed) in
                [(0.5, 1.0, 1), (3.0, 0.25, 2), (15.0, 4.0, 3), (6.0, 2.0, 9)]
            {
                let hit = Hit {
                    speed,
                    size: impact.size * larger,
                    seed,
                };
                let peak = impact
                    .render(hit, STRENGTH_RATE)
                    .iter()
                    .fold(0.0_f32, |p, s| p.max(s.abs()));
                let strength = impact.strength(hit);
                assert!(
                    strength <= peak && strength >= peak * 0.891,
                    "{name} {speed} {larger}: {strength} of {peak}"
                );
            }
        }
    }
}
