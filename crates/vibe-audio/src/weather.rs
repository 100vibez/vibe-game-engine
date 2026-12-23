//! A voice for each source of rain or wind. Keep refused entries until removal.
use crate::limit::Rank;
use crate::output::{Holder, Playing};
use crate::{AudioGroup, AudioOutput, AudioVolumes, SoundWaits};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use vibe_core::ecs::{Entity, Inactive, Query, RemovedComponents, Res, ResMut};
pub(crate) mod placed;
mod samples;
pub use placed::{DripSound, FireSound, PourSound, StreamSound};
use samples::Samples;

/// Continuous stereo rain in Effects. Remove the component to fade it out.
/// Remove and add it again to ask for a new voice after refusal or displacement.
#[derive(Clone, Copy, Debug, Default)]
pub struct RainSound {
    /// Drops per second, limited to 0 through 10,000. Nonfinite writes are ignored.
    pub drops_per_second: f32,
    /// Higher priorities keep their voice first.
    pub priority: i32,
}
vibe_core::component!(RainSound);

/// Continuous stereo wind in Effects. Remove it to fade out, or remove and add
/// it again to ask for a new voice after refusal or displacement.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindSound {
    /// Metres per second. Full strength at 20. Nonfinite writes are ignored.
    pub speed: f32,
    /// From zero (steady) to one. Nonfinite writes are ignored.
    pub gustiness: f32,
    /// Higher priorities keep their voice first.
    pub priority: i32,
}
vibe_core::component!(WindSound);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Rain,
    Wind,
    Drip,
    Stream,
    Pour,
    Fire,
}

impl Kind {
    fn maximum(self) -> f32 {
        match self {
            Self::Rain => 10000.0,
            Self::Wind => 20.0,
            Self::Drip => 10.0,
            Self::Stream | Self::Pour | Self::Fire => 1.0,
        }
    }

    fn placed(self) -> bool {
        !matches!(self, Self::Rain | Self::Wind)
    }
}
pub(crate) type Key = (Entity, Kind);

#[derive(Default)]
pub(crate) struct Weather {
    entries: BTreeMap<Key, Entry>,
    seed: u64,
    pub(crate) buffer: Arc<AtomicU64>,
    pub(crate) frames: u32,
}

struct Entry {
    values: [f32; 2],
    gains: (f32, f32),
    request: Option<Rank>,
    active: bool,
    voice: Option<Live>,
}

struct Live {
    target: Arc<AtomicU64>,
    playing: Playing,
}

fn pack([a, b]: [f32; 2]) -> u64 {
    u64::from(a.to_bits()) | (u64::from(b.to_bits()) << 32)
}

impl Weather {
    pub(crate) fn held(&self) -> impl Iterator<Item = (Holder, &Playing)> {
        self.entries.iter().filter_map(|(&key, entry)| {
            Some((Holder::Weather(key), &entry.voice.as_ref()?.playing))
        })
    }

    pub(crate) fn requests(&mut self) -> Vec<(Key, Rank)> {
        self.entries
            .iter_mut()
            .filter(|(_, e)| e.active)
            .filter_map(|(&key, e)| Some((key, e.request.take()?)))
            .collect()
    }

    pub(crate) fn suspend(&self, entity: Entity) {
        for kind in [
            Kind::Rain,
            Kind::Wind,
            Kind::Drip,
            Kind::Stream,
            Kind::Pour,
            Kind::Fire,
        ] {
            if let Some(live) = self
                .entries
                .get(&(entity, kind))
                .and_then(|e| e.voice.as_ref())
            {
                live.playing.controls.hold(true);
            }
        }
    }

    fn set(&mut self, key: Key, values: [f32; 2], rank: Rank, active: bool, gains: (f32, f32)) {
        let entry = self.entries.entry(key).or_insert_with(|| Entry {
            values: [0.; 2],
            gains,
            request: Some(rank),
            active,
            voice: None,
        });
        entry.active = active;
        entry.gains = gains;
        if entry.request.is_some() {
            entry.request = Some(rank);
        }
        let max = key.1.maximum();
        for ((last, value), bound) in entry.values.iter_mut().zip(values).zip([max, 1.]) {
            if value.is_finite() {
                *last = value.clamp(0., bound);
            }
        }
        if let Some(live) = &mut entry.voice {
            live.target.store(pack(entry.values), Ordering::Relaxed);
            live.playing.rank = rank;
            live.playing.controls.set(gains);
            live.playing.controls.hold(!active);
        }
    }
}

impl AudioOutput {
    pub(crate) fn release_weather(&mut self, key: Key) {
        let Some(live) = self
            .weather
            .entries
            .get_mut(&key)
            .and_then(|e| e.voice.take())
        else {
            return;
        };
        if live.playing.controls.held() {
            live.playing.player.stop();
            return;
        }
        // A nonfinite first value cannot be published by a game.
        live.target.store(pack([f32::NAN, 0.]), Ordering::Relaxed);
        self.fading.push((key.0, live.playing));
    }

    pub(crate) fn start_weather(&mut self, key: Key, rank: Rank) {
        let Some(rate) = self.rate() else {
            return;
        };
        let Some(entry) = self.weather.entries.get(&key) else {
            return;
        };
        self.weather.seed = self.weather.seed.wrapping_add(1);
        let target = Arc::new(AtomicU64::new(pack(entry.values)));
        let samples = Samples::new(
            key.1,
            rate,
            self.weather.seed,
            target.clone(),
            &self.weather,
        );
        let gains = entry.gains;
        if let Some(playing) = self.new_voice(
            Box::new(samples),
            (key.1.placed(), false),
            (gains, 1.),
            rank,
        ) {
            if let Some(entry) = self.weather.entries.get_mut(&key) {
                entry.voice = Some(Live { target, playing });
            }
        }
    }
}

pub(crate) fn update_weather(
    mut output: ResMut<AudioOutput>,
    volumes: Res<AudioVolumes>,
    rain: Query<(Entity, &RainSound, Option<&Inactive>, Option<&SoundWaits>)>,
    wind: Query<(Entity, &WindSound, Option<&Inactive>, Option<&SoundWaits>)>,
    mut dry: RemovedComponents<RainSound>,
    mut calm: RemovedComponents<WindSound>,
) {
    let removed = dry
        .read()
        .map(|e| (e, Kind::Rain))
        .chain(calm.read().map(|e| (e, Kind::Wind)));
    for key in removed {
        output.release_weather(key);
        output.weather.entries.remove(&key);
    }
    let level = volumes.of(AudioGroup::Effects);
    let rank = |priority| Rank {
        priority,
        level,
        kept: false,
    };
    for (entity, sound, inactive, waits) in &rain {
        output.weather.set(
            (entity, Kind::Rain),
            [sound.drops_per_second, 0.],
            rank(sound.priority),
            inactive.is_none() && waits.is_none(),
            (level, level),
        );
    }
    for (entity, sound, inactive, waits) in &wind {
        output.weather.set(
            (entity, Kind::Wind),
            [sound.speed, sound.gustiness],
            rank(sound.priority),
            inactive.is_none() && waits.is_none(),
            (level, level),
        );
    }
}

#[cfg(test)]
impl AudioOutput {
    pub(crate) fn measure_weather(&mut self, key: Key, values: [f32; 2]) {
        let rank = Rank {
            kept: false,
            priority: 0,
            level: 1.,
        };
        self.weather.set(key, values, rank, true, (1.0, 1.0));
        self.start_weather(key, rank);
    }
}

#[cfg(test)]
mod tests;
