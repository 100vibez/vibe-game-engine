//! The sounds and the music, made by `make_sounds.py`.
//!
//! An effect is an entity with an [`AudioSource`] that the game spawns when something happens,
//! and despawns when the sound is over ([`end_effects`]). The music is one entity that loops
//! the piece of the [`Mode`]: the title, or the level; it is quieter while the game is paused.
//! Every file is held from the start, so that the first jump is heard at once.

use vibe_engine::prelude::*;

use crate::mode::Mode;

/// Something that makes a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// The character leaves the ground upwards.
    Jump,
    /// It comes down on the ground.
    Land,
    /// A footfall: every other one while it runs.
    Step,
    /// It drops through the planks.
    Drop,
    /// It fell into a gap, and starts again.
    Fall,
    /// It reached the flag.
    Flag,
    /// The focus of a menu moved to another button.
    MenuMove,
    /// A button of a menu was pressed.
    MenuSelect,
    /// The game stops, and the pause menu comes.
    Pause,
}

impl Effect {
    /// Every effect.
    pub const ALL: [Self; 9] = [
        Self::Jump,
        Self::Land,
        Self::Step,
        Self::Drop,
        Self::Fall,
        Self::Flag,
        Self::MenuMove,
        Self::MenuSelect,
        Self::Pause,
    ];

    /// The file, against the asset root.
    #[must_use]
    pub fn file(self) -> &'static str {
        match self {
            Self::Jump => "sounds/jump.wav",
            Self::Land => "sounds/land.wav",
            Self::Step => "sounds/step.wav",
            Self::Drop => "sounds/drop.wav",
            Self::Fall => "sounds/fall.wav",
            Self::Flag => "sounds/flag.wav",
            Self::MenuMove => "sounds/menu_move.wav",
            Self::MenuSelect => "sounds/menu_select.wav",
            Self::Pause => "sounds/pause.wav",
        }
    }
}

/// A piece of music, played in a loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Music {
    /// On the title screen.
    Title,
    /// In the level, also while it is paused.
    Level,
}

impl Music {
    /// The file, against the asset root.
    #[must_use]
    pub fn file(self) -> &'static str {
        match self {
            Self::Title => "music/title.ogg",
            Self::Level => "music/level.ogg",
        }
    }

    /// The music of a mode. None after the flag, while the fanfare plays.
    #[must_use]
    pub fn of(mode: Mode) -> Option<Self> {
        match mode {
            Mode::Title => Some(Self::Title),
            Mode::Playing | Mode::Paused => Some(Self::Level),
            Mode::Cleared => None,
        }
    }
}

/// How loud the music is while the game is paused: 9 dB lower.
pub const PAUSED_VOLUME: f32 = 0.35;

/// How long an effect is kept, in seconds: longer than the longest, the fanfare.
const EFFECT_SECONDS: f32 = 2.0;

/// An entity of an effect, with the seconds that it is kept.
#[derive(Debug)]
pub struct Playing {
    /// What makes the sound.
    pub effect: Effect,
    left: f32,
}
component!(Playing);

/// The entity of the music.
#[derive(Debug)]
pub struct MusicPlaying(pub Music);
component!(MusicPlaying);

/// Plays an effect: spawns its source, which is not placed in the world.
pub fn play(commands: &mut Commands, effect: Effect) {
    commands.spawn((
        Playing {
            effect,
            left: EFFECT_SECONDS,
        },
        AudioSource::new(effect.file()).not_spatial(),
    ));
}

/// Despawns the effects whose sound is over.
pub(crate) fn end_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut Playing)>,
) {
    for (entity, mut playing) in &mut effects {
        playing.left -= time.delta_secs();
        if playing.left <= 0.0 {
            commands.despawn(entity);
        }
    }
}

/// Plays the music of the mode, from its start when it changes, and lower while paused.
pub(crate) fn play_music(
    mut commands: Commands,
    mode: Res<Mode>,
    mut music: Query<(Entity, &MusicPlaying, &mut AudioSource)>,
) {
    let wanted = Music::of(*mode);
    let mut playing = None;
    for (entity, piece, mut source) in &mut music {
        if Some(piece.0) != wanted {
            commands.despawn(entity);
            continue;
        }
        playing = Some(piece.0);
        let volume = if *mode == Mode::Paused {
            PAUSED_VOLUME
        } else {
            1.0
        };
        if source.volume != volume {
            source.volume = volume;
        }
    }
    if let (Some(piece), None) = (wanted, playing) {
        let source = AudioSource::new(piece.file())
            .in_group(AudioGroup::Music)
            .looping()
            .streaming()
            .not_spatial();
        commands.spawn((MusicPlaying(piece), source));
    }
}

/// Holds every sound, so that each is loaded before it is first played.
pub(crate) fn hold_sounds(mut holds: ResMut<AssetHolds>, mut names: ResMut<AssetNames>) {
    for effect in Effect::ALL {
        let _: Handle<Sound> = holds.hold(&mut names, effect.file());
    }
    for music in [Music::Title, Music::Level] {
        let _: Handle<StreamedSound> = holds.hold(&mut names, music.file());
    }
}
