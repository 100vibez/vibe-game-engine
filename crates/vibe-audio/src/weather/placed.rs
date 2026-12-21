//! Placed continuous emitters reuse the weather voice lifecycle.
use super::{Key, Kind, Rank};
use crate::limit::level_of;
use crate::systems::gains_of;
use crate::{AudioListener, AudioOutput, AudioSource, AudioVolumes};
use vibe_core::ecs::{Active, Entity, Inactive, Query, RemovedComponents, Res, ResMut, With};
use vibe_core::GlobalTransform;

/// Drips into water, from zero to ten drops per second. Remove and add again to restart.
#[derive(Clone, Copy, Debug, Default)]
pub struct DripSound {
    /// Drops per second. Nonfinite writes keep the previous target.
    pub drops_per_second: f32,
}
vibe_core::component!(DripSound);

/// A running stream at the entity. Remove and add again to restart.
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamSound {
    /// Flow, from zero to one.
    pub flow: f32,
}
vibe_core::component!(StreamSound);

/// Water pouring into a vessel at the entity. Remove and add again to restart.
#[derive(Clone, Copy, Debug, Default)]
pub struct PourSound {
    /// Flow, from zero to one.
    pub flow: f32,
    /// Fraction full, from zero to one, independently of flow.
    pub fill: f32,
}
vibe_core::component!(PourSound);

/// A fire at the entity. Remove and add again to restart.
#[derive(Clone, Copy, Debug, Default)]
pub struct FireSound {
    /// Relative size, from zero to one.
    pub size: f32,
}
vibe_core::component!(FireSound);

type Emitters<'w, 's, T> = Query<
    'w,
    's,
    (
        Entity,
        &'static T,
        Option<&'static GlobalTransform>,
        Option<&'static Inactive>,
    ),
>;

type Removed<'w, 's> = (
    RemovedComponents<'w, 's, DripSound>,
    RemovedComponents<'w, 's, StreamSound>,
    RemovedComponents<'w, 's, PourSound>,
    RemovedComponents<'w, 's, FireSound>,
);

pub(crate) fn update_placed(
    mut output: ResMut<AudioOutput>,
    volumes: Res<AudioVolumes>,
    listeners: Query<&GlobalTransform, (With<AudioListener>, Active)>,
    (drips, streams, pours, fires): (
        Emitters<DripSound>,
        Emitters<StreamSound>,
        Emitters<PourSound>,
        Emitters<FireSound>,
    ),
    (mut drops, mut streams_gone, mut pours_gone, mut fires_gone): Removed,
) {
    let removed = drops
        .read()
        .map(|e| (e, Kind::Drip))
        .chain(streams_gone.read().map(|e| (e, Kind::Stream)))
        .chain(pours_gone.read().map(|e| (e, Kind::Pour)))
        .chain(fires_gone.read().map(|e| (e, Kind::Fire)));
    for key in removed {
        output.release_weather(key);
        output.weather.entries.remove(&key);
    }
    let ear = listeners
        .iter()
        .next()
        .map(|t| (t.position(), t.rotation()));
    let mut set = |key: Key, values, place, inactive: Option<&Inactive>| {
        let gains = gains_of(&AudioSource::default(), place, ear, &volumes);
        let rank = Rank {
            kept: false,
            priority: 0,
            level: level_of(gains),
        };
        output
            .weather
            .set(key, values, rank, inactive.is_none(), gains);
    };
    for (e, sound, place, inactive) in &drips {
        set(
            (e, Kind::Drip),
            [sound.drops_per_second, 0.0],
            place,
            inactive,
        );
    }
    for (e, sound, place, inactive) in &streams {
        set((e, Kind::Stream), [sound.flow, 0.0], place, inactive);
    }
    for (e, sound, place, inactive) in &pours {
        set((e, Kind::Pour), [sound.flow, sound.fill], place, inactive);
    }
    for (e, sound, place, inactive) in &fires {
        set((e, Kind::Fire), [sound.size, 0.0], place, inactive);
    }
}
