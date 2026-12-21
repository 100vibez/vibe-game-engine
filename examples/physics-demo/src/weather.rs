//! Rain and wind, each stepped through four settings with two keys (REQ-AUDIO-030, 4).

use vibe_engine::prelude::*;

/// The rain settings, in drops per second, that X and Z step through.
pub(crate) const RAIN: [f32; 4] = [0.0, 70.0, 300.0, 2_200.0];
/// The wind settings, in metres per second, that V and C step through.
pub(crate) const WIND: [f32; 4] = [0.0, 5.0, 10.0, 20.0];

/// The selected position of each control, as an index into [`RAIN`] and [`WIND`].
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Weather {
    pub(crate) rain: usize,
    pub(crate) wind: usize,
}

impl Weather {
    /// The selected rain rate, in drops per second.
    pub(crate) fn rain(self) -> f32 {
        RAIN[self.rain]
    }

    /// The selected wind speed, in metres per second.
    pub(crate) fn wind(self) -> f32 {
        WIND[self.wind]
    }
}

/// Moves `at` one position up, one down, or not at all when both or neither key was pressed;
/// an end stays where it is.
fn step(at: usize, up: bool, down: bool, last: usize) -> usize {
    match (up, down) {
        (true, false) => (at + 1).min(last),
        (false, true) => at.saturating_sub(1),
        _ => at,
    }
}

/// X and Z step the rain, V and C the wind, once per press; the sounds follow at once.
pub(crate) fn weather_control_system(
    keyboard: Res<Keyboard>,
    mut weather: ResMut<Weather>,
    mut rain: Query<&mut RainSound>,
    mut wind: Query<&mut WindSound>,
) {
    let pressed = |key| keyboard.just_pressed(key);
    let next = Weather {
        rain: step(
            weather.rain,
            pressed(KeyCode::X),
            pressed(KeyCode::Z),
            RAIN.len() - 1,
        ),
        wind: step(
            weather.wind,
            pressed(KeyCode::V),
            pressed(KeyCode::C),
            WIND.len() - 1,
        ),
    };
    if next == *weather {
        return;
    }
    *weather = next;
    for mut sound in &mut rain {
        sound.drops_per_second = next.rain();
    }
    for mut sound in &mut wind {
        sound.speed = next.wind();
        sound.gustiness = 0.0;
    }
    log::info!("Rain: {} drops/s, wind: {} m/s", next.rain(), next.wind());
}
