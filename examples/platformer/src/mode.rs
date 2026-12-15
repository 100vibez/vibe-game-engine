//! What the game is doing: the title screen, the level, the pause, or the end after the flag.
//!
//! While the game is paused, the physics stands still (`PhysicsConfig::paused`), the lists of
//! frames of the sprites stand still, and the systems of the game do nothing, so the picture
//! stays as it was. On the title screen there is no character, and the camera drifts over
//! the level.

use vibe_engine::prelude::*;
use vibe_physics_2d as physics;

use crate::player::Player;
use crate::sound::MusicPlaying;

/// What the game is doing. The game starts on the title screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The title screen: the level behind it, without the character.
    #[default]
    Title,
    /// The level is played.
    Playing,
    /// The pause menu is shown over the level, which stands still.
    Paused,
    /// The character reached the flag: a fanfare and a message, then the title screen.
    Cleared,
}
resource!(Mode);

/// The time of a run through the level, which goes on only while it is played, and the
/// time since the flag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Round {
    /// Seconds played since the start.
    pub played: f32,
    /// Seconds since the flag.
    pub since_flag: f32,
}
resource!(Round);

/// How long the message after the flag is shown before the title screen comes back, in
/// seconds.
pub const CLEARED_SECONDS: f32 = 4.0;

/// Takes the character and the music away, and sets the time to zero: before the level
/// starts again, and before the title screen.
pub(crate) fn leave_level(commands: &mut Commands, (players, music): &Leaving<'_, '_>) {
    for entity in players.iter().chain(music.iter()) {
        commands.despawn(entity);
    }
    commands.insert_resource(Round::default());
}

/// The entities that a change of the mode takes away.
pub type Leaving<'w, 's> = (
    Query<'w, 's, Entity, With<Player>>,
    Query<'w, 's, Entity, With<MusicPlaying>>,
);

/// Stops the physics and the sprites while the game is paused, and on the title screen.
pub(crate) fn hold_still(
    mode: Res<Mode>,
    mut config: ResMut<physics::PhysicsConfig>,
    mut animations: Query<&mut SpriteAnimation>,
) {
    let still = matches!(*mode, Mode::Title | Mode::Paused);
    if config.paused != still {
        config.paused = still;
    }
    let paused = *mode == Mode::Paused;
    for mut animation in &mut animations {
        if animation.paused != paused {
            animation.paused = paused;
        }
    }
}

/// Counts the time played, and goes back to the title screen a while after the flag.
pub(crate) fn count_time(
    time: Res<Time>,
    (mut mode, mut round): (ResMut<Mode>, ResMut<Round>),
    mut commands: Commands,
    leaving: Leaving<'_, '_>,
) {
    match *mode {
        Mode::Playing => round.played += time.delta_secs(),
        Mode::Cleared => round.since_flag += time.delta_secs(),
        Mode::Title | Mode::Paused => {}
    }
    if *mode == Mode::Cleared && round.since_flag >= CLEARED_SECONDS {
        leave_level(&mut commands, &leaving);
        *mode = Mode::Title;
    }
}
