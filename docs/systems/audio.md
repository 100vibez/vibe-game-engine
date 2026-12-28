# Audio

`vibe-audio` plays sounds and music from WAV and Ogg Vorbis files, and sounds that it computes from a `.vsound` file, once or in a loop, with a volume and a pitch, in groups that a game turns up and down, and placed in the world: quieter with distance and from their side. It is built on [rodio](https://github.com/RustAudio/rodio), which no public type of the engine names ([ADR-0027](../decisions/ADR-0027-sound.md)).

Rain and wind play continuously from numbers that a game sets. See [Rain and wind](#rain-and-wind).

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

## Sounds are assets

The file of a sound is an asset of the stores, as models, pictures and fonts are ([REQ-AUDIO-006](../requirements/audio/REQ-AUDIO-006.md)). The engine starts to load it in the frame in which a source names it; other threads read and decode it, and frames go on.

| Source | Store | What the store holds |
|---|---|---|
| Not streamed | `Assets<Sound>` | The samples of the whole file, decoded on a loading thread. Playing it, and playing it again, costs nothing; footsteps, doors and levers are such sounds |
| `streamed` | `Assets<StreamedSound>` | The bytes of the file, read whole into memory on a loading thread. A source decodes them while it plays; music and other long sounds should be streamed, as a decoded sound takes 4 bytes for each sample of each channel: a minute of stereo at 48 kHz is 23 MB |
| A `.vsound` file, streamed or not | `Assets<SoundDescription>` | The description of a sound that the engine computes while it plays ([below](#sounds-computed-from-a-description)), read and checked on a loading thread. The file is told by its ending |

- **The handle** of the sound of a source is in the component `AudioSourceAssets`, which the engine keeps beside `AudioSource`: `sound()` for a source that is not streamed, `stream()` for one that is, `description()` for a `.vsound` file.
- **One file, one asset.** Sources that name the same file share its data, and the file is read once. A file that one source streams and another does not is two assets, one in each store.
- **The state** is in the store, with the events `AssetLoaded` and `AssetFailed` and the marks `WaitingForAssets` and `FailedAssets`, as for every asset. A file that is missing or is not a sound fails once, with a line in the log, and is not read again.
- **Removal.** A sound that no source names is removed after `AssetRemovalWait`. `AssetHolds` keeps one loaded without a source, for example the sounds of the next level.
- **Packs.** `assets_of_scenes` finds the files that the `AudioSource` components of scenes name, `.vsound` files too, and a game with a pack reads its sounds from it.

**A source plays once its sound is loaded** ([REQ-AUDIO-007](../requirements/audio/REQ-AUDIO-007.md)). Until then a request to play, of `autoplay` or of `play`, waits, and `AudioOutput::is_waiting` says so; in the frame in which the sound is loaded, it starts from its beginning. `stop` ends the wait, and `pause` makes the sound start paused. A sound that fails is not played, nor is a source that names no file; the log says so once. So a sound starts some frames after its source appears. A game that needs it at once holds it before, or shows the level when no entity has `WaitingForAssets`:

```rust,ignore
fn hold_the_sounds_of_the_level(mut holds: ResMut<AssetHolds>, mut names: ResMut<AssetNames>) {
    let door: Handle<Sound> = holds.hold(&mut names, "sounds/door.wav");
    let music: Handle<StreamedSound> = holds.hold(&mut names, "music/level.ogg");
}
```

## The fields of `AudioSource`

| Field | Default | What it does |
|---|---|---|
| `sound` | | The file: a WAV or Ogg Vorbis file, or a `.vsound` file |
| `group` | `Effects` | `Effects` or `Music`, whose volume applies |
| `volume` | 1 | The factor on the amplitude: 0.5 is 6 dB quieter |
| `pitch` | 1 | The factor on the speed, which changes the pitch with it: 2 is an octave higher in half the time. At least 0.01 |
| `looped` | no | Whether the sound starts again at its end |
| `autoplay` | yes | Whether the sound starts when the component appears |
| `streamed` | no | Whether the file is decoded while it plays. A `.vsound` file ignores it |
| `spatial` | yes | Whether the sound is placed at its entity and heard from the listener |
| `rolloff` | `Inverse` | How the sound gets quieter with distance; see below |
| `min_distance` | 1 | The distance in metres up to which the sound is at full loudness |
| `max_distance` | 500 | The distance in metres from which the sound is not heard |
| `seed` | none | For a `.vsound` file: the seed of every play, so that each play is the same. Without it each play gets a new seed |
| `priority` | 0 | Which sounds keep their voices when more play than the output has ([below](#how-many-sounds-play-at-once)): a higher one keeps its voice. Negative values give way first |
| `despawned_when_ended` | no | Whether the engine despawns the entity, with every entity under it, after a full active update following the end of a play ([below](#when-a-sound-has-ended)) |

`AudioSource::new` and the methods `in_group`, `with_volume`, `with_pitch`, `looping`, `streaming`, `not_spatial`, `without_autoplay`, `with_distances`, `with_rolloff`, `with_seed`, `with_priority` and `despawning_when_ended` build a source.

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

### When a sound has ended

`AudioOutput::ended` says how the last play of the sound of an entity ended, as a `SoundEnd` ([REQ-AUDIO-013](../requirements/audio/REQ-AUDIO-013.md), [ADR-0152](../decisions/ADR-0152-how-a-sound-ended.md)):

| `SoundEnd` | The play |
|---|---|
| `Finished` | played to the end of its samples, also at no volume |
| `NoOutput` | found no sound output, so nothing played |
| `Failed` | named a file that could not be loaded or decoded, or no file |
| `Refused` | did not start: the output had no voice for it |
| `Displaced` | gave its voice to another sound, fading out if audible |
| `LoopRanOut` | was looped, and its samples ran out |
| `Stopped` | was stopped by the game, while it played, was paused or waited to be loaded |

The engine sees the end in the frame in which the sound has run out, after the systems of the game. The end stays until the next `play`, or until the source is removed or replaced. A pause, a loop that starts again and a sound that waits to be loaded have not ended. `None` is a sound that plays, is paused, waits or never played.

With `despawned_when_ended`, the game has one full active Update to read the outcome before the engine removes the entity. A `play` in that frame keeps it.

Turning off the source or a parent suspends playback without ending it. A suspended voice still counts toward the limit. If another sound takes its place, the result is `Displaced`. Removal waits until the source returns and the game has had a full Update to read the result. A replay requested while off cancels the old removal on return.

Each play takes the setting that the source has when it starts. A temporary effect then needs no timer of its own:

```rust,no_run
use vibe_engine::prelude::*;

fn jump(mut commands: Commands) {
    commands.spawn(AudioSource::new("sounds/jump.vsound").despawning_when_ended());
}

struct Intro;
component!(Intro);

fn after_the_intro(output: Res<AudioOutput>, intro: Query<Entity, With<Intro>>) {
    for entity in &intro {
        if output.ended(entity) == Some(SoundEnd::Finished) {
            // The intro played to its end: start the level.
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

A source that is `spatial` is heard from the place of its entity by the entity with the `AudioListener`, from the world transforms of the frame ([REQ-AUDIO-003](../requirements/audio/REQ-AUDIO-003.md)). The defaults are those of OpenAL and the Web Audio API (ADR-0027).

**Distance.** Up to `min_distance` the sound is at full loudness. From `max_distance` on it is silent. In between:

| Rolloff | Gain | Like |
|---|---|---|
| `Inverse` (default) | `min_distance / distance`: half the amplitude, 6 dB less, each time the distance doubles | Sound in the open |
| `Linear` | A straight line from 1 to 0 | Sounds stay present far away |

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

**The buffer of the device.** The device thread asks the engine for a buffer of samples at a time, and the driver keeps more audio queued: about three buffers on the Linux machine measured. So a sound is heard some buffers after the frame that starts it. `AudioSettings::device_buffer` chooses the size ([REQ-AUDIO-008](../requirements/audio/REQ-AUDIO-008.md), [ADR-0122](../decisions/ADR-0122-the-buffer-of-the-sound-device.md)):

| `DeviceBuffer` | What it does |
|---|---|
| `Frames(n)` | `n` frames. The default is `DEFAULT_DEVICE_BUFFER`: 512 on Linux and macOS, 1024 on Windows and other systems |
| `System` | The size that the system chooses for the device |

A size that the device does not take gives the size that the system chooses, and the log says so once. A game whose sound has gaps on a slow machine asks for more frames:

```rust
use vibe_engine::audio::{AudioSettings, DeviceBuffer};

let settings = AudioSettings {
    device_buffer: DeviceBuffer::Frames(1024),
    ..AudioSettings::default()
};
```

Measured on Linux (PipeWire 1.6 through its ALSA plugin, 48 kHz), idle and with the machine loaded by a build and busy threads, with `latency_of_each_device_buffer` in `crates/vibe-audio/tests/latency.rs`:

| Buffer | From the request to the first pull, median | From the device thread to the device | From the request to the sound | Gaps under load |
|---|---|---|---|---|
| 256 | 2.5 ms | 16 ms | 18 ms | 2 in 8 runs |
| **512, the default** | 4.4 ms | 32 ms | **36 ms**, about two frames at 60 frames a second | none |
| 1024 | 13 ms | 64 ms | 77 ms | 1 in 8 runs |
| 2048, what the engine asked for before | 29 ms | 128 ms | 157 ms | none |

Measured on one Mac (Apple M5, macOS 27.3, built-in speakers at 44.1 kHz, issue #954). There were two runs idle, and two loaded by 8 busy threads and a release build of the workspace that ran through each whole run. The table gives the range across both conditions ([ADR-0122](../decisions/ADR-0122-the-buffer-of-the-sound-device.md) lists the idle and loaded results separately).

| Buffer | First pull off the asking thread, median | Call to device, computed by cpal | Request to sound, estimate | Gaps |
|---|---|---|---|---|
| 128 | 0.9-1.7 ms | 5.3 ms | 6-7 ms | none |
| 256 | 2.3-3.1 ms | 8.2 ms | 10-11 ms | none |
| **512, the default** | 5.7-6.5 ms | 14.0 ms | **20 ms** | none |
| 1024 | 11.5-14.3 ms | 25.6 ms | 37-40 ms | none |
| 2048 | 32.5-35.7 ms | 48.8 ms | 81-85 ms | none |

These figures have limits:
- "Request to sound" adds the medians of two measurements made in different streams, so it is an estimate.
- "Call to device" is computed by cpal from the buffer's duration and the latency and safety offset that CoreAudio reports. It is not a measured queue.
- "Gaps" are the calls whose time of play comes more than 1 ms late.
- The test plays silence. Nothing is measured at the speakers, and the work of mixing the engine's sounds is not in these runs.

The default stays 512 frames on macOS, the size the system chooses there. Windows is not measured yet (#1373, which waits for a Windows machine), so its default follows what its system does.

The test is ignored by default, as it needs a sound device. `cargo test -p vibe-audio --test latency -- --ignored --nocapture` runs it, and `VIBE_AUDIO_LOAD=8` adds eight busy threads. It fails when its measurement is not valid: for example, when a first pull is made on the asking thread, or the device thread is hardly called.

## How many sounds play at once

The output plays at most `AudioSettings::max_voices` sounds at once, paused ones too; the default is `DEFAULT_MAX_VOICES`, 32 ([REQ-AUDIO-012](../requirements/audio/REQ-AUDIO-012.md)). Each sound costs the thread of the sound device time for each second that it plays, and a device thread that misses its buffer is a gap in all the sound, so a burst of pick-ups or a pile of boxes that falls must not start a voice for each.

When a sound is to start and every voice is taken, the sound that plays and is weakest gives way:

1. **The lowest `priority`** of its source. A sound that must stay, such as the hum of a machine that the player stands at, gets a priority above 0; sounds that may go first, such as distant debris, get one below.
2. **Then the quietest as heard**: its `volume`, times the volume of its group and the master, times the gain of its distance to the listener, as in the frame before. The side does not count.
3. **Then the oldest.**

**Music never gives way**: a sound of the group `Music` keeps its voice, and takes the voice of an effect when it starts. When every voice holds music, no other sound starts.

**A new sound that would be the weakest does not start**: it does not take a voice from a louder sound to be dropped soon after, and its entity neither plays nor waits (`AudioOutput::is_playing` and `is_waiting` are false). Of a burst that is larger than the free voices, the loudest start, and sounds that start in one frame never take each other's voices. A new sound of the same rank as the weakest that plays takes its voice, as the older gives way.

**A sound that gives way fades out** in a straight line over 5 ms, so that it ends without a click, and is then gone: a looped sound does not come back when a voice is free, and `play` starts it again. During the fade it is not counted in `AudioOutput::voices`. A paused sound that gives way stops at once, as it is silent.

```rust
use vibe_engine::audio::{AudioSettings, AudioSource};

// More voices for a game with many sounds at once, on machines that can afford them.
let settings = AudioSettings {
    max_voices: 48,
    ..AudioSettings::default()
};
// The engine of the player's car never gives way to an effect of priority 0.
let engine = AudioSource::new("sounds/engine.ogg").looping().with_priority(10);
```

**The default** is measured with `processor_time_of_a_voice_on_the_device_thread` in `crates/vibe-audio/src/cost.rs`: 32 voices of each kind, looped, mixed in buffers of 512 frames at 48 kHz through the whole path of a sound (the voice with its gains, the player of the library and the mixer), less the time of the mixer alone. Intel Core i7-9700K, Linux, release build, the lowest and the highest of three runs, with the machine idle and with another build running:

| Kind | µs per voice and second of sound | 32 voices: share of one core | 32 voices: time of each buffer of 10.7 ms |
|---|---|---|---|
| WAV file | 1,710 to 1,930 | 5.5 to 6.2 % | 0.58 to 0.66 ms |
| `.vsound`, the pick-up | 2,070 to 2,600 | 6.6 to 8.3 % | 0.71 to 0.89 ms |
| `.vsound`, the jump | 2,930 to 3,760 | 9.4 to 12 % | 1.0 to 1.3 ms |
| Hit on wood, from its start, again and again | 2,580 to 3,540 | 8.2 to 11 % | 0.88 to 1.2 ms |
| Hit on metal, its first 2 s, again and again | 6,360 to 7,610 | 20 to 24 % | 2.2 to 2.6 ms |
| Step on gravel, at a walk of 1.4 m/s | 1,960 to 2,650 | 6.3 to 8.5 % | 0.67 to 0.90 ms |
| Step on snow, at a walk of 1.4 m/s | 1,960 to 1,970 | 6.3 % | 0.67 ms |
| Step on grass, at a walk of 1.4 m/s | 1,950 to 2,340 | 6.2 to 7.5 % | 0.66 to 0.80 ms |
| Step on wood, at a walk of 1.4 m/s | 1,960 to 2,230 | 6.3 to 7.1 % | 0.67 to 0.76 ms |

The steps were measured on 21 December 2026, three runs with other work on the machine.

**A step is computed on the game thread**, whole, when its voice starts, so the device thread only plays its samples, as it plays a file ([ADR-0162](../decisions/ADR-0162-footsteps-computed-on-the-game-thread.md)). Computing one step of about 0.35 s takes 0.79 to 0.93 ms on snow, 0.80 to 1.05 ms on gravel, 1.55 ms on wood and 1.63 to 1.85 ms on grass, measured with `processor_time_of_computing_a_step_on_the_game_thread` in the same file. A step that the limit does not admit is not computed. Characters that walk in step take their steps in the same frame, and each admitted step is computed in it: twenty such characters on grass can cost one frame 33 to 37 ms. A game with many characters in step sets fewer voices, which bounds that work.

**Rain and wind.** On the same processor model (Intel Core i7-9700K, Linux, release), the following figures are from one run on 21 December 2026. Each row uses the median of five mixes of 32 continuous voices, less the median for the empty mixer. The last column gives the mean cost per buffer in that measurement.

| Setting | µs per voice and second of sound | 32 voices: share of one core | 32 voices: time per 512 frames at 48 kHz |
|---|---|---|---|
| Rain, 70 drops/s | 8,432 | 27.0 % | 2.88 ms |
| Rain, 300 drops/s | 8,846 | 28.3 % | 3.02 ms |
| Rain, 1,000 drops/s | 10,075 | 32.2 % | 3.44 ms |
| Rain, 2,200 drops/s | 12,832 | 41.1 % | 4.38 ms |
| Rain, 5,000 drops/s | 16,860 | 54.0 % | 5.75 ms |
| Rain, 10,000 drops/s | 25,085 | 80.3 % | 8.56 ms |
| Wind, 5 m/s, gustiness 0 | 18,834 | 60.3 % | 6.43 ms |
| Wind, 5 m/s, gustiness 1 | 25,252 | 80.8 % | 8.62 ms |
| Wind, 20 m/s, gustiness 0 | 18,225 | 58.3 % | 6.22 ms |
| Wind, 20 m/s, gustiness 1 | 21,960 | 70.3 % | 7.50 ms |

All ten settings fit the 10.7 ms buffer on average. At 10,000 drops per second, 32 rain voices took 8.56 ms. The highest wind figure was 8.62 ms at 5 m/s with full gusts. These are means on one machine. The peak cost of an individual buffer was not measured. At about 80 % of the available time, a slower processor or a scheduling delay can cause an underrun. By comparison, the file and hit averages above would still fit at three times the measured cost. A single rain voice already makes all the drops in a shower.

A game for fast machines sets more voices; one whose sound has gaps on a slow machine sets fewer, or a larger buffer. `cargo test -p vibe-audio --release --lib cost -- --ignored --nocapture --test-threads 1` measures it again.

For the continuous water and fire models ([ADR-0163](../decisions/ADR-0163-water-and-fire.md)), one release measurement on the Intel Core i7-9700K, Linux, using the same offline mixer and 512-frame buffers:

| Kind | µs per voice and second of sound | 32 voices: share of one core | 32 voices: mean time per 10.7 ms buffer |
|---|---:|---:|---:|
| Water impact, from its start, repeated | 7,502 | 24.0 % | 2.56 ms |
| Drips, 10/s | 4,306 | 13.8 % | 1.47 ms |
| Stream, full flow | 29,707 | 95.1 % | 10.14 ms |
| Pour, full flow and fill | 26,957 | 86.3 % | 9.20 ms |
| Fire, full size | 14,922 | 47.8 % | 5.09 ms |

These are mean costs after subtracting the empty mixer, based on the median of five runs of two seconds of sound. Peak buffer time was not measured. Thirty-two full streams use 95% of the buffer time on average, and thirty-two full pours use 86%. These loads risk device underruns or gaps in sound. A game with many water emitters can use a smaller voice limit. The calculation of a splash's strength at contact is outside this device-thread measurement.

## The systems

The systems of the plugin run in the phase `Derive`, after `propagate_transforms` has computed the world transforms of the frame, in the group `AudioSystems`. The systems of the assets run before that group, so a sound that becomes loaded in a frame plays in that frame. The plugin reads no file: `AssetPlugin`, also in `DefaultPlugins`, loads the sounds.

| System | What it does |
|---|---|
| `start_sources` | Opens the output for the first source, and does what the game asked of each source: play, stop, pause, resume. A request to play waits for the sound |
| `despawn_ended` | Despawns the entities whose play ended in an earlier frame and asked for it |
| `forget_sourceless` | Stops and forgets the sounds of the entities that lost their source, so that they hold no voice when new sounds start |
| `update_weather` | Publishes the latest settings for rain and wind and fades out removed sounds |
| `update_placed` | Publishes the controls, placement and removals of continuous water and fire |
| `start_waiting` | Starts each sound that waits and whose sound is now in its store, from its beginning, within the limit on voices: the sounds that give way fade out |
| `play_voices` | Notes how the sounds that ran out ended, forgets them and the sounds that lost their source or have faded out, and gives every other one its gains, speed and rank for this frame |

`start_waiting` also starts the voices of the hits that the engine released in the frame ([When things collide](#when-things-collide)), after the sources. New rain, wind, continuous water and fire voices follow the hits. They all compete for the same slots in one decision. Any of them can open the output.

## Sounds computed from a description

A `SoundDescription` describes a sound that the engine computes instead of reading it from a file: one voice, a wave at a pitch that can slide, jump and wave, through an envelope and a low-pass filter. Each play draws a small variation from a seed, so a repeated act does not sound the same ([REQ-AUDIO-009](../requirements/audio/REQ-AUDIO-009.md), [ADR-0118](../decisions/ADR-0118-sounds-computed-from-a-description.md)).

**A `.vsound` file** is a description written in TOML, one voice per file, with the fields of the table below; a field that is left out takes its default ([REQ-AUDIO-011](../requirements/audio/REQ-AUDIO-011.md)). The engine ships two in `assets/sounds/`, `jump.vsound` and `pickup.vsound`:

```toml
# A jump: a square wave that rises fast and gets thinner.
wave = "square"
pitch = 220.0        # Hz at the start
slide = 2.5          # octaves per second
duty_slide = -0.6
cutoff = 6000.0
volume = 0.45

[envelope]
attack = 0.002
decay = 0.04
sustain = 0.7
hold = 0.12
release = 0.08

[vary]               # up and down, drawn for each play
pitch = 1.5          # semitones
slide = 0.15
length = 0.1
```

An `AudioSource` names it as it names a file, and plays it the same way: the group, `AudioVolumes`, the place in the world, `volume`, `pitch` (a factor on the speed, as for a file), `looped`, play, stop, pause and resume. `streamed` is ignored. A file that is not TOML, names a field that a description does not have, or gives a value of the wrong kind fails once, with its line in the log.

```rust,no_run
use vibe_engine::prelude::*;

fn spawn_hero(world: &mut World) {
    // Each jump sounds a little different; `play` starts the next one.
    world.spawn(AudioSource::new("sounds/jump.vsound").without_autoplay());
}
```

- **Computed while it plays.** The engine computes the samples on the thread of the sound device, at the rate of the output, as the mixer pulls them: nothing is computed ahead, and a play costs memory only for the state of its voice.
- **A seed for each play.** Each play draws its seed from a generator of the output that is seeded once, the same in every run. Sounds that start in one frame draw in the order of their entities. So a run of the same input in the same order gives the same sounds again. `AudioSource::seed` fixes the seed of a source: each of its plays is then the same.
- **A loop** starts again at its end with the next seed that its own seed draws, so each round differs and a fixed seed repeats the same rounds.
- **Read again.** In the editor's Play, a `.vsound` file that is saved is read again within about a second; the next play uses it, and a play that sounds keeps the description that it started with.

**Rendering without a device.** `render` gives the samples of a description and a seed, for tests, tools and pictures of the waveform:

```rust
use vibe_engine::audio::{Envelope, SoundDescription, Variation, Wave};

// A jump: a square wave that rises fast and gets thinner, a little different each time.
let jump = SoundDescription {
    wave: Wave::Square,
    pitch: 220.0,
    slide: 2.5,
    duty_slide: -0.6,
    cutoff: Some(6000.0),
    envelope: Envelope { attack: 0.002, decay: 0.04, sustain: 0.7, hold: 0.12, release: 0.08 },
    vary: Variation { pitch: 1.5, slide: 0.15, length: 0.1, cutoff: 0.0 },
    volume: 0.45,
    ..SoundDescription::default()
};
// Mono samples at 48 kHz for the seed 1: the same on every machine.
let samples: Vec<f32> = jump.render(1, 48_000);
```

| Field | Default | What it does |
|---|---|---|
| `wave` | `Square` | `Square`, `Triangle`, `Saw`, `Sine`, or `Noise`: a new random value at each period of the pitch, so its colour follows the pitch |
| `duty`, `duty_slide` | 0.5, 0 | The share of the period that a square is high, from 0.05 to 0.95, and its change per second |
| `pitch` | 440 | Hz at the start |
| `slide` | 0 | Octaves per second |
| `jump`, `jump_time` | 1, 0 | A factor on the pitch from `jump_time` seconds on: 1.5 is a fifth up |
| `vibrato` | none | `depth` in semitones and `rate` in Hz |
| `envelope` | 0.005, 0.05, 0.6, 0.1, 0.05 | `attack`, `decay` (seconds), `sustain` (a level from 0 to 1), `hold` and `release` (seconds). The sound lasts their sum |
| `cutoff` | none | The cutoff of a resonant low-pass filter in Hz |
| `cutoff_slide` | 0 | Octaves per second |
| `resonance` | 0 | From 0 to 0.95: how much the filter rings at its cutoff. At 0.9 a tone there comes out 5 times louder |
| `repeat` | none | Every so many seconds the pitch, its slide, the jump and the duty start again |
| `volume` | 0.5 | The factor on the amplitude, at most 1 |
| `vary` | none | The most that a play differs, up and down: `pitch` in semitones, `slide` and `length` (of the hold) as shares, `cutoff` in octaves |

- **No clicks.** Attack, decay and release take at least 1 ms, the level is 0 at the first and the last sample, and the edges of the square and the saw are smoothed (band-limited), so that a high note does not fold back into low tones.
- **The same everywhere.** The voice uses only arithmetic that IEEE 754 defines to the bit, with its own sine and power of two, not those of the system's math library: a description, a seed and a rate give the same samples on every machine.
- **Values out of range** are kept in range: a pitch from 1 Hz to 0.45 times the rate, a duty from 0.05 to 0.95. A value that is not a finite number is taken as its default.
- **Cost.** A voice costs about 0.5 to 2.4 ms of the processor for each second of sound, measured in the study (ADR-0118); `processor_time_of_computed_voices` in `crates/vibe-audio/tests/computed_sounds.rs` measures it again.

**The parts.** The module `vibe_audio::synth` has the voice, `ComputedVoice`, and the parts that it and models of other sounds (an impact, rain, wind, fire) are built from, each one sample at a time:

| Type | What it does |
|---|---|
| `ComputedVoice` | The samples of a description and a seed, one after the other |
| `Noise` | Noise of a `NoiseColour`: `White`, `Pink` (the same power in every octave) or `Brown` (6 dB less each octave up), from a seed |
| `Filter` | A resonant filter of two poles whose cutoff can move at any sample: `FilterMode::LowPass`, `HighPass` or `BandPass` |
| `EnvelopeLevels` | The level of an `Envelope` at each sample |
| `Mix` | The sum of a few sounds, each from its own sample and with its own gain |

## Sounds made by the game

A sound that must follow the game from sample to sample, such as the engine of a car, is a function of the game ([REQ-AUDIO-031](../requirements/audio/REQ-AUDIO-031.md)). `Sound::made_by` takes a function that starts a play. It gets the frames that the output takes in a second and gives a function that the engine calls for each frame, until that gives `None`:

```rust,ignore
let turns = Arc::new(AtomicU32::new(950)); // the game writes it, the sound reads it
let of_the_game = turns.clone();
let engine = Sound::made_by(move |rate| {
    let turns = turns.clone();
    let mut at = 0.0;
    move || {
        at = (at + turns.load(Ordering::Relaxed) as f32 / 15.0 / rate as f32) % 1.0;
        Some([(1.0 - at).powi(8) * 0.3; 2])
    }
});
let handle = holds.hold::<Sound>(&mut names, "made/engine");
sounds.insert_with_id(handle.id(), engine);
commands.spawn(AudioSource::new("made/engine").not_spatial());
```

Volume, pitch, place, pause and the limit on voices work as for a file. The function runs on the thread of the sound device, so it must not lock, allocate or read a file: a late buffer is a gap in every sound.

## Sounds of surfaces: hits

A surface of the world, such as wood, metal, stone or glass, describes in a file `.vsurface` what a hit on it sounds like. The engine computes each hit from that description, the speed of the hit, the size of the object and a seed, so that no two hits sound the same and a harder one is louder and brighter ([REQ-AUDIO-010](../requirements/audio/REQ-AUDIO-010.md), [ADR-0124](../decisions/ADR-0124-sounds-of-the-world-made-by-models.md)). The engine plays them when things collide ([When things collide](#when-things-collide)). `ImpactDescription::render` gives the samples of a hit, and `synth::ImpactVoice` gives them one at a time.

```rust
use vibe_engine::audio::{Hit, SurfaceSounds};

let text = "[impact]\nmodes = 'plate'\nfundamental = 210.0\nsize = 0.4\n";
let wood = SurfaceSounds::parse(text).expect("a surface");
let impact = wood.impact.expect("an impact");
// A crate lid of 40 cm hit at 3 m/s: mono samples at 48 kHz, the same on every machine.
let hit = Hit { speed: 3.0, size: 0.4, seed: 7 };
let samples: Vec<f32> = impact.render(hit, 48_000);
```

**The model.** A hit is a sum of damped sinusoids, one for each mode of the object (modal synthesis, after van den Doel, Kry and Pai, "FoleyAutomatic", SIGGRAPH 2001), each a two-pole resonator driven by the force of the contact, over a short burst of noise of the contact itself:

- **The force** is half a sine as long as the contact. By the contact law of Hertz the contact is shorter at a higher speed (speed to the power −0.2) and longer for a larger object, so a harder hit excites higher modes. The level grows as the speed to the power 0.85, the click as the power 1.5. A hit faster than 15 m/s sounds as one of 15 m/s.
- **The modes** are those of a shape (`modes`) at a `fundamental` for a reference `size`. An object of another size moves all of them: twice as large is an octave lower. A mode at `f` Hz decays at `damping + π f internal_friction` per second, so the high modes of wood die fast and those of metal and glass ring.
- **Each hit is different.** The seed draws the point struck, which changes how strongly each mode sounds (a plate struck near its edge loses its lowest mode), a tuning of the whole hit within `detune`, and each mode moved by up to 0.2 %.
- **Cost.** A mode that the contact hardly excites is not computed. The modes are kept in groups of eight sorted by their decay, and a group stops when its slowest mode is 100 dB down, which also ends the hit.

| Shape (`modes`) | Its modes | For |
|---|---|---|
| `plate` (default) | A rectangular plate held at its edges, `m² + n² s / a²` for `aspect` `a` and `stiffness_ratio` `s` | Boards, panels, lids, floors |
| `bar` | A bar free at both ends: 1, 2.76, 5.40, 8.93 … times the fundamental | Beams, pipes, rails, sticks |
| `shell` | The bending modes of a cylindrical shell, `n (n² − 1) / √(n² + 1)`, and two of its bottom | Bottles, glasses, cans |
| `random` | `count` modes at places drawn from the description, from the fundamental to `top`, more of them higher up | Rocks, bricks, lumps |

**The file.** TOML, one table `[impact]`; every field has a default, so a file names only what it changes. A field that a surface does not have, or a value of the wrong kind, fails with its line. A value out of its range is kept within it.

| Field of `[impact]` | Default | What it does |
|---|---|---|
| `modes` | `plate` | The shape of the modes: `plate`, `bar`, `shell`, `random` |
| `fundamental` | 200 | The lowest mode in Hz, for an object of `size` |
| `size` | 0.4 | Metres: the size at which `fundamental` and `contact` hold |
| `count` | 32 | How many modes, 1 to 128, before their twins |
| `top` | 16000 | The highest mode in Hz at the reference size |
| `aspect`, `stiffness_ratio` | 1.4, 1 | A plate's length over its width, and its stiffness across against along (wood is stiffer along its grain) |
| `damping` | 20 | The decay of every mode per second |
| `internal_friction` | 0.005 | The loss factor of the material: about 0.0001 to 0.0006 for steel, 0.0006 to 0.002 for glass, 0.005 to 0.02 for stone and concrete, 0.008 to 0.03 for wood |
| `rolloff` | 1.5 | How much weaker each octave of modes is, in dB |
| `twins` | 0 | A twin a little above each mode, at most this share above it, which beats with it |
| `contact` | 0.0003 | Seconds of contact at 2 m/s and the reference size |
| `detune` | 0.15 | How much a hit may be out of tune, up and down, in semitones |
| `volume` | 1 | The factor on the amplitude, at most 1 |
| `[impact.click]` | `level` 0.3, `frequency` 3000, `length` 0.003 | The burst of noise of the contact: its level against the ringing at 2 m/s, the middle of its band in Hz, and the seconds until it is 60 dB down. It gets higher and shorter with the speed |
| `[impact.body]` | none; `frequency` 110, `damping` 50, `level` 0.5 | One low resonance under the modes that does not depend on the point struck: the air in a crate, the floor under a stone |

```toml
# A pine board of 40 x 25 cm, the side or the lid of a crate.
[impact]
modes = "plate"
fundamental = 210.0
size = 0.4
aspect = 1.6
stiffness_ratio = 0.35
damping = 30.0
internal_friction = 0.015
contact = 0.00045

[impact.click]
level = 0.4
frequency = 2200.0

[impact.body]
frequency = 118.0
damping = 45.0
level = 0.9
```

**Four surfaces are shipped** in `assets/surfaces/`: `wood.vsurface` (a board of a crate), `metal.vsurface` (a steel sheet held at its edges), `stone.vsurface` (a block of about 40 cm on the ground) and `glass.vsurface` (a bottle). A game copies them and tunes them by ear. At 2 m/s and their reference size they peak at about −25 to −32 dBFS, and the hardest hit, 15 m/s, stays below −1 dBFS for sizes from a quarter to four times the reference.

**An asset.** A `Surface` on an entity names the file against the asset root; the engine loads it into `Assets<SurfaceSounds>`, with the handle in `SurfaceAssets`, the marks `WaitingForAssets` and `FailedAssets`, holds and packs as for every asset. Many entities share one file.

```json
"components": { "Surface": { "file": "surfaces/wood.vsurface" } }
```

**Cost**, measured with `processor_time_of_an_impact` in `crates/vibe-audio/tests/impacts.rs` on one development machine (Intel Core i7-9700K, Linux, load average about 6), release build; 64 hits of each surface at 2 m/s, each struck at another point. "Made" is the time to compute the modes of one hit, which the engine does on the thread of the game when the contact is reported.

| Surface | Modes computed | Length | µs per second of sound | In its first 0.1 s | Made |
|---|---|---|---|---|---|
| Wood | 32 | 0.29 s | 1,220 | 1,890 | 9.7 µs |
| Metal | 167 | 2.81 s | 3,810 | 8,400 | 23 µs |
| Stone | 49 | 0.19 s | 1,580 | 2,270 | 8.2 µs |
| Glass | 12 | 1.30 s | 880 | 1,130 | 1.7 µs |

A mode costs about 1 ns a sample: one core computes the start of about 120 hits of metal, or 500 of wood, at once. `cargo test -p vibe-audio --release --test impacts -- --ignored --nocapture --test-threads 1` measures it again and writes every surface at three forces and two sizes to `target/impacts/`; `python3 tools/sound-study/compare_impacts.py` then puts the prototype of the study beside them on a page to listen to, `target/impacts/index.html`.

## When things collide

With `DefaultPlugins`, a collider that asks for impact events (`with_impact_events`, REQ-PHYS-032) and has a `Surface` is heard when it hits something, in 3D and, with the feature `physics-2d`, in 2D ([REQ-AUDIO-014](../requirements/audio/REQ-AUDIO-014.md), [ADR-0156](../decisions/ADR-0156-impacts-heard-from-the-contacts-of-the-physics.md)). No code of the game is needed:

```rust,no_run
use vibe_engine::physics::{Collider, RigidBodyType};
use vibe_engine::prelude::*;

fn spawn_crate(world: &mut World) {
    world.spawn((
        Transform::from_xyz(0.0, 2.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.2, 0.2, 0.2).with_impact_events(0.5),
        Surface::new("surfaces/wood.vsurface"),
    ));
}
```

- **One hit per pair.** The contacts of two entities within 30 ms of simulated time are one hit, played once as the loudest of them when the 30 ms are over: one step after the first contact at steps of 1/60 s, three at 1/120 s. The window is counted in steps of the physics, so a hit is the same at any frame rate.
- **A voice for each side** whose `Surface` file is loaded; a side without one is silent. A pair in which either entity has `ImpactsByGame` is silent on both sides: the game plays its own sound for it.
- **Speed and size.** The speed is the impulse of the contact through the masses of the dynamic bodies, kept to at most 15 m/s (`Hit::FASTEST`). A body that moves sounds at the largest extent of its collider, with its scale; a static collider, such as a floor, at the reference size of its surface. Sizes stay between a quarter and four times the reference.
- **Place.** The voice is placed at the point of the contact, with the default rolloff and distances, in the group `Effects`; a 2D point (x, y) is at (x, y, 0).
- **Quiet hits and the limit.** A hit more than 40 dB below the loudest hit released in the same step, as the listener hears them at the release, is dropped. The voices of hits count in `max_voices` at the priority `IMPACT_PRIORITY` (−1), below every source of the default priority, ranked by their level: the peak of the hit times the gain with which it is heard. They never take the voice of a source of the default priority; of themselves, the quietest gives way first.
- **What a game can read.** The event `ImpactHit` says what was released in a step: the pair, the steps, the point, the speed and each voice. `AudioOutput::impacts` gives the hits whose voices play.

## Footsteps

A character of the controller that has `Footsteps` takes a step each time it has walked its stride on the ground, and lands on both feet after a fall ([REQ-AUDIO-025](../requirements/audio/REQ-AUDIO-025.md)). When the `Surface` of its ground has a `[steps]` table, each step is heard on that surface ([REQ-AUDIO-024](../requirements/audio/REQ-AUDIO-024.md), [REQ-AUDIO-026](../requirements/audio/REQ-AUDIO-026.md), [ADR-0162](../decisions/ADR-0162-footsteps-computed-on-the-game-thread.md)). `DefaultPlugins` has `FootstepsPlugin`; no other code of the game is needed:

```rust,no_run
use vibe_engine::physics::{CharacterController, CharacterMotion, Collider, RigidBodyType};
use vibe_engine::prelude::*;
use vibe_engine::Footsteps;

fn spawn_walker(world: &mut World) {
    world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(0.6, 0.3),
        CharacterController::default(),
        CharacterMotion::default(),
        // A stride of 0.7 m, the default; a child or a giant sets another.
        Footsteps::with_stride(0.7),
    ));
}
```

- **The stride.** A stride shorter than 0.1 m counts as 0.1 m, and at most four walking steps come in one fixed step. Only the distance that the character moved on the ground in each fixed step counts: walking into a wall, standing, sliding down a slope that is too steep and the air give no step. The first step comes after half a stride, and the feet alternate. The force of a step follows the speed, from 0.5 at 0.7 m/s to 2 at 2.8 m/s and above.
- **A landing** after a fall of at least about 5 cm (a downward speed of 1 m/s) is two steps in one fixed step, the second foot 30 to 60 ms after the first, with a force from the speed of the fall. The next walk starts again half a stride on.
- **Each step is different.** Its seed comes from the character, the fixed step and its index in the fixed step, so frames of any length give the same steps. It draws a delay of up to 12 ms, a factor of the force of 0.85 to 1.1 and the gap between heel and toe.
- **The event `Footstep`** says each step, sounded or not: the character, the fixed step, the foot, whether it lands, the forces, the delay, the gap and the seed. A game that plays its own steps reads it, without a `[steps]` table on its surfaces.
- **The sound.** A step is computed whole when its voice starts and played from the place of the character, in the group `Effects`, with the default rolloff and distances. The voices of steps count in `max_voices` at the priority `STEP_PRIORITY` (−1), below every source of the default priority, ranked by their level. `AudioOutput::steps` gives the steps whose voices play.
- **In 2D**, with the feature `physics-2d`, the speed is along x, and the step is heard at (x, y, 0).

The shipped surfaces `gravel`, `snow`, `grass` and `wood` in `assets/surfaces/` have steps. The model of a `[steps]` table is `grains` (many small collisions under the foot, for gravel, snow or sand), `grass` (a thud of the soil, a swish of blades and a few dry stems) or `board` (the modes of a floor board under the heel and the toe, a scuff, and sometimes a creak); the doc comments of `synth::StepsDescription` give the fields. `StepsDescription::render` gives the samples of a step.

## Rain and wind

Add `RainSound` or `WindSound` to an entity to start one stereo voice each. Neither needs a file, a transform or a listener. Both use the Effects group ([ADR-0158](../decisions/ADR-0158-rain-and-wind-voices.md)).

```rust,no_run
# use vibe_engine::prelude::*;
# fn weather(mut commands: Commands) {
commands.spawn((
    RainSound { drops_per_second: 300.0, ..Default::default() },
    WindSound { speed: 5.0, gustiness: 0.4, ..Default::default() },
));
# }
```

Change the fields in a game system while the sounds play.

- `RainSound.drops_per_second` runs from 0 to 10,000. Try 70 for scattered drops and 2,200 for a downpour. The drops tick, patter on leaves and make bubbles. A low rumble joins the bed of distant rain above 500 drops a second.
- `WindSound.speed` is in metres per second. The base strength grows in a straight line from silence at 0 to full strength at 20. The whistle rises with the wind, and leaves rustle in stronger gusts. Set `gustiness` from 0 for steady wind to 1 for the largest swings.

The fields start at zero. Values outside their ranges use the nearest end. A nonfinite value leaves that field at its last valid setting. At the start of each mix buffer a voice takes the latest settings together and glides to them in about 42 ms. An offline render call is one buffer. Live voices count blocks of the requested size, or the platform default for a system setting. A device can group the samples differently.

Each voice counts toward [the limit](#how-many-sounds-play-at-once) even at zero strength. Set `priority` on either component to keep a sound ahead of quieter or less important effects. The default is 0. Remove a component to free its slot immediately and fade the sound over 5 ms. If a sound was refused or gave way, remove and add its component to try again. A new play gets a new seed.

## Water and fire

A `.vsurface` file with `[impact]` and `modes = "water"` makes a splash at the contact. Set `size` to the reference size in metres and `volume` to its gain. A static pool uses the size of the collider that strikes it; the other side keeps its own impact. The splash shares the same contact window and sound limit as solid impacts. Its strength is estimated from the first 50 ms at 48 kHz. A TOML water surface rejects solid fields with the offending line. Direct JSON deserialization accepts those fields but ignores them when sounding water.

A game can add one of these components at an entity to play a placed sound:

```rust
use vibe_engine::audio::{DripSound, FireSound, PourSound, StreamSound};
let drips = DripSound { drops_per_second: 2.0 };
let stream = StreamSound { flow: 0.5 };
let pour = PourSound { flow: 1.0, fill: 0.25 };
let fire = FireSound { size: 0.7 };
```

The drip rate ranges from 0 to 10 drops per second. Flow, fill and size range from zero to one. Write new values during play; the sound takes them together at a buffer boundary and glides to them. Fill is controlled by the game. It changes the pitch of the air resonance in a vessel; flow controls the noise and bubble rate. Each kind uses one voice, including at zero, with the default priority and distances of a spatial Effects sound. Removing the component fades the voice. Remove and add it again to restart after refusal or displacement ([ADR-0163](../decisions/ADR-0163-water-and-fire.md), REQ-AUDIO-027, REQ-AUDIO-028 and REQ-AUDIO-029).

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

- `AudioOutput::is_playing` and `AudioOutput::ended` report on `AudioSource`. They cannot tell a game whether rain or wind was refused or displaced. If the output cannot open, the request is consumed. A weather component does not retry automatically.
- Only WAV and Ogg Vorbis files are read: no MP3, FLAC or Opus.
- No music of notes in patterns (issue #939). One `.vsound` file is one voice: no arpeggio, no high-pass or band-pass filter in a description, and no layers of voices in one file. The editor does not edit or play `.vsound` files (issue #943).
- A streamed sound is read whole into memory, not in parts from the disk.
- No effects: no reverb, no filter by distance, no Doppler, no cone, no occlusion, no head-related transfer function. A sound straight to one side is silent in the other ear.
- Two groups only.
- A sound that gave way to another does not come back when a voice is free, and a sound that `stop` ends, or whose entity is despawned, is cut without a fade.
- A game does not set the priority, group, volume or distances of the hits of the physics or of the steps, apart from the volume of `Effects`.
- A step that plays when its ground or its character is suspended is not held: it plays to its end, and no new step starts while the character is suspended.
- The editor does not offer the sound components in its Inspector, and does not edit or play `.vsurface` files (issue #983).
- No sound on the web.
