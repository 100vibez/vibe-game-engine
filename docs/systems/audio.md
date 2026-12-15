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

## Sounds are assets

The file of a sound is an asset of the stores, as models, pictures and fonts are ([REQ-AUDIO-006](../requirements/audio/REQ-AUDIO-006.md)). The engine starts to load it in the frame in which a source names it; other threads read and decode it, and frames go on.

| Source | Store | What the store holds |
|---|---|---|
| Not streamed | `Assets<Sound>` | The samples of the whole file, decoded on a loading thread. Playing it, and playing it again, costs nothing; footsteps, doors and levers are such sounds |
| `streamed` | `Assets<StreamedSound>` | The bytes of the file, read whole into memory on a loading thread. A source decodes them while it plays; music and other long sounds should be streamed, as a decoded sound takes 4 bytes for each sample of each channel: a minute of stereo at 48 kHz is 23 MB |

- **The handle** of the sound of a source is in the component `AudioSourceAssets`, which the engine keeps beside `AudioSource`: `sound()` for a source that is not streamed, `stream()` for one that is.
- **One file, one asset.** Sources that name the same file share its data, and the file is read once. A file that one source streams and another does not is two assets, one in each store.
- **The state** is in the store, with the events `AssetLoaded` and `AssetFailed` and the marks `WaitingForAssets` and `FailedAssets`, as for every asset. A file that is missing or is not a sound fails once, with a line in the log, and is not read again.
- **Removal.** A sound that no source names is removed after `AssetRemovalWait`. `AssetHolds` keeps one loaded without a source, for example the sounds of the next level.
- **Packs.** `assets_of_scenes` finds the files that the `AudioSource` components of scenes name, and a game with a pack reads its sounds from it.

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

**The buffer of the device.** The device thread asks the engine for a buffer of samples at a time, and the driver keeps about three buffers queued, so a sound is heard some buffers after the frame that starts it. `AudioSettings::device_buffer` chooses the size ([REQ-AUDIO-008](../requirements/audio/REQ-AUDIO-008.md), [ADR-0122](../decisions/ADR-0122-the-buffer-of-the-sound-device.md)):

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

macOS and Windows are not measured yet (issue #954): their defaults follow what their systems do. The test is ignored by default, as it needs a sound device; `cargo test -p vibe-audio --test latency -- --ignored --nocapture` runs it, and `VIBE_AUDIO_LOAD=8` adds eight busy threads.

The systems of the plugin run in the phase `Derive`, after `propagate_transforms` has computed the world transforms of the frame, in the group `AudioSystems`. The systems of the assets run before that group, so a sound that becomes loaded in a frame plays in that frame. The plugin reads no file: `AssetPlugin`, also in `DefaultPlugins`, loads the sounds.

| System | What it does |
|---|---|
| `start_sources` | Opens the output for the first source, and does what the game asked of each source: play, stop, pause, resume. A request to play waits for the sound |
| `start_waiting` | Starts each sound that waits and whose sound is now in its store, from its beginning |
| `play_voices` | Forgets the sounds that ended or lost their source, and gives every other one its gains and speed for this frame |

## Sounds computed from a description

A `SoundDescription` describes a sound that the engine computes instead of reading it from a file: one voice, a wave at a pitch that can slide, jump and wave, through an envelope and a low-pass filter. Each play draws a small variation from a seed, so a repeated act does not sound the same ([REQ-AUDIO-009](../requirements/audio/REQ-AUDIO-009.md), [ADR-0118](../decisions/ADR-0118-sounds-computed-from-a-description.md)). It is not played by an `AudioSource` yet (issue #938): today `render` gives its samples, for tests, tools and pictures of the waveform.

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
- A computed sound is not played yet: no `.vsound` file and no `AudioSource` that names one (issue #938), and no music of notes in patterns (issue #939). One description is one voice: no arpeggio, no high-pass or band-pass filter in a description, and no layers of voices in one description.
- A streamed sound is read whole into memory, not in parts from the disk.
- No effects: no reverb, no filter by distance, no Doppler, no cone, no occlusion, no head-related transfer function. A sound straight to one side is silent in the other ear.
- Two groups only, and no limit on the number of sounds that play.
- No sounds of the world made by models from what happens in the game (hits that follow the force of a contact, footsteps, rain, wind): a proposed design, with the families that stay recordings, is in [ADR-0124](../decisions/ADR-0124-sounds-of-the-world-made-by-models.md).
- The editor does not offer the sound components in its Inspector.
- No sound on the web.
