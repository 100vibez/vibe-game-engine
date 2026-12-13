# Audio

`vibe-audio` plays sounds and music from WAV and Ogg Vorbis files, once or in a loop, with a volume and a pitch, in groups that a game turns up and down, and placed in the world: quieter with distance and from their side. It is built on [rodio](https://github.com/RustAudio/rodio), which no public type of the engine names ([ADR-0027](../decisions/ADR-0027-sound.md)).

This page describes what the crate does today. What is missing is listed in [Not working yet](#not-working-yet).

## Playing a sound

`AudioPlugin` is part of `DefaultPlugins`, so `Game` and any app that adds `DefaultPlugins` already have it. A game puts an `AudioSource` on an entity that makes a sound, and an `AudioListener` on the camera:

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins);
    let world = app.world_mut();

    // The camera hears.
    world.spawn((
        Camera::default(),
        AudioListener::default(),
        Transform::from_xyz(0.0, 1.7, 5.0),
    ));

    // A machine hums, 3 m to the left of the camera.
    world.spawn((
        AudioSource::new("sounds/hum.ogg").looping(),
        Transform::from_xyz(-3.0, 1.0, 5.0),
    ));

    // The music of the menu is not placed in the world, and is read while it plays.
    world.spawn(
        AudioSource::new("music/menu.ogg")
            .in_group(AudioGroup::Music)
            .looping()
            .streaming()
            .not_spatial(),
    );

    app.run();
}
```

A file is named by its path against the asset root, and read through the `AssetReader` of the world, as every other asset: from the disk or from the asset pack. Its format is told by its content, not by its name ([REQ-AUDIO-001](../requirements/audio/REQ-AUDIO-001.md)).

A sound that is not streamed is decoded whole when its source appears, so playing it again costs nothing; footsteps, doors and levers are such sounds. A streamed sound keeps the bytes of its file in memory and is decoded while it plays; music and other long sounds should be streamed, or the frame in which their source appears is long.

## The fields of `AudioSource`

| Field | Default | What it does |
|---|---|---|
| `sound` | | The file, a WAV or Ogg Vorbis file |
| `group` | `Effects` | `Effects` or `Music`, whose volume applies |
| `volume` | 1 | The factor on the amplitude: 0.5 is 6 dB quieter |
| `pitch` | 1 | The factor on the speed, which changes the pitch with it: 2 is an octave higher in half the time. At least 0.01 |
| `looped` | no | Whether the sound starts again at its end |
| `autoplay` | yes | Whether the sound starts when the component appears |
| `streamed` | no | Whether the file is decoded while it plays |
| `spatial` | yes | Whether the sound is placed at its entity and heard from the listener |
| `rolloff` | `Inverse` | How the sound gets quieter with distance; see below |
| `min_distance` | 1 | The distance in metres up to which the sound is at full loudness |
| `max_distance` | 500 | The distance in metres from which the sound is not heard |

`AudioSource::new` and the methods `in_group`, `with_volume`, `with_pitch`, `looping`, `streaming`, `not_spatial`, `without_autoplay`, `with_distances` and `with_rolloff` build a source.

**Starting and stopping.** A game calls `play`, `stop`, `pause` or `resume` on the component, and the engine does it in the same frame, after the systems of the game. `play` on a sound that plays starts it again from its beginning. A source whose entity is despawned, or that loses its `AudioSource`, stops. `AudioOutput::is_playing` says whether the sound of an entity plays.

```rust,no_run
use vibe_engine::prelude::*;

struct Door;
component!(Door);

fn open_doors(keys: Res<Keyboard>, mut doors: Query<&mut AudioSource, With<Door>>) {
    if keys.just_pressed(KeyCode::E) {
        for mut sound in &mut doors {
            sound.play();
        }
    }
}
```

**Changes while it plays.** A change of `volume`, `pitch`, `group` or of the place of the entity reaches a sound that plays in the same frame. A gain moves to its new value within about 5 ms, so a moving sound gives no clicks ([REQ-AUDIO-002](../requirements/audio/REQ-AUDIO-002.md)).

## Volumes of the groups

The resource `AudioVolumes` has a factor for all sounds (`master`) and one for each group (`music`, `effects`). The factor of a sound is the master, times its group, times its own volume. A settings menu writes them:

```rust,no_run
use vibe_engine::prelude::*;

fn mute_music(mut volumes: ResMut<AudioVolumes>) {
    volumes.music = 0.0;
}
```

## Sound in the world

A source that is `spatial` is heard from the place of its entity by the entity with the `AudioListener`, from the world transforms of the frame ([REQ-AUDIO-003](../requirements/audio/REQ-AUDIO-003.md)). The defaults are those of Unity, Godot, OpenAL and the Web Audio API; ADR-0027 compares them.

**Distance.** Up to `min_distance` the sound is at full loudness. From `max_distance` on it is silent. In between:

| Rolloff | Gain | Like |
|---|---|---|
| `Inverse` (default) | `min_distance / distance`: half the amplitude, 6 dB less, each time the distance doubles | Sound in the open. Unity's Logarithmic, Godot's inverse distance |
| `Linear` | A straight line from 1 to 0 | Unreal's default. Sounds stay present far away |

With the defaults a sound is 6 dB quieter at 2 m, 20 dB at 10 m and 40 dB at 100 m. A sound that must be heard far away gets a larger `min_distance`.

**Side.** The listener looks along its -Z axis, as a camera, and has its right along +X. The side of a sound is the sine of its horizontal angle: all right straight to the right, in the middle ahead, behind, above and below. The pan law keeps the power: in the middle both channels have the gain of the distance, and all to one side that side has 1.41 times it and the other none.

A stereo file that is placed is mixed to one channel, as it is one point. A source that is not spatial is played as its file is, in both channels.

**No listener.** Without an `AudioListener`, sounds placed in the world are silent, and the log says so once. With more than one, one of them hears, and the log says so once. A spatial source without a place of its own is heard as if it were at the listener.

## The output

The output is opened when the first `AudioSource` appears, so an app without sound never opens the sound device. The resource `AudioSettings`, inserted before that, chooses it:

| `AudioOutputKind` | What it does |
|---|---|
| `Device` (default) | The default sound device of the system |
| `Offline { sample_rate }` | A stereo mixer that no device reads. `AudioOutput::render` gives its next frames. The tests of the crate use it to measure what is heard |
| `Off` | Nothing is played |

**Without a sound device**, as in CI, the engine runs, plays nothing, and the log says once: "No sound is played: there is no sound output" ([REQ-AUDIO-005](../requirements/audio/REQ-AUDIO-005.md)). `AudioOutput::status` is then `None`.

The two systems of the plugin run in the phase `Derive`, after `propagate_transforms` has computed the world transforms of the frame:

| System | What it does |
|---|---|
| `start_sources` | Opens the output for the first source, reads the files of new sources, and does what the game asked of each source: play, stop, pause, resume |
| `play_voices` | Forgets the sounds that ended or lost their source, and gives every other one its gains and speed for this frame |

## From a scene file

A scene gives an entity `AudioSource` and `AudioListener` entries. A field that is left out takes its default ([REQ-AUDIO-004](../requirements/audio/REQ-AUDIO-004.md)):

```json
"components": {
    "AudioSource": { "sound": "sounds/hum.ogg", "looped": true, "min_distance": 2.0 }
}
```

```json
"components": { "AudioListener": {} }
```

## Not working yet

- Only WAV and Ogg Vorbis files are read: no MP3, FLAC or Opus.
- Sounds are not in the asset stores: they have no handle and no load state, are read in the frame and not on the loading threads, and stay in memory until the app ends.
- No effects: no reverb, no filter by distance, no Doppler, no cone, no occlusion, no head-related transfer function. A sound straight to one side is silent in the other ear.
- Two groups only, and no limit on the number of sounds that play.
- The editor does not offer the sound components in its Inspector.
- No sound on the web.
