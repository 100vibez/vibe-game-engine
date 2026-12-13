# ADR-0027: Sound is played with rodio, and the engine computes how loud and from which side a sound is heard

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-AUDIO-001 to REQ-AUDIO-005. Issue #574, line G10 of `devlog/roadmap/demo-game.md`. The addition at the end serves REQ-AUDIO-006 and REQ-AUDIO-007 (issue #578) |

## Context

`vibe-audio` held an empty type and played nothing. The demo game needs footsteps, doors, levers, the hum of the power, and music in the menu. So the engine has to read Ogg Vorbis and WAV files, stream music, mix many sounds, change volume and pitch, let a game turn music and effects down on their own, and place sounds in the world: quieter with distance, and from the left or the right.

The engine has to run without a sound device, in CI and on machines without output, and the tests have to check what is heard without one. Every crate that is added has to pass `deny.toml`, which allows MIT, Apache-2.0, the BSD licences, ISC, Zlib and a few others, and not MPL-2.0.

## Options considered

### Which library

Measured on 2026-12-13. "New crates" are the crates that the library adds to the `Cargo.lock` of `develop`, with `cargo tree` in the workspace or in a scratch project, for all targets.

| | **rodio 0.23** | kira 0.12 | oddio 0.7 | firewheel 0.15 | Own mixer on cpal |
|---|---|---|---|---|---|
| What it is | Playback of the RustAudio project, on cpal: decoders, a mixer, a player per sound. Bevy's own audio is built on it | A library for game audio: mixer tracks, tweens, clocks, spatial tracks | A mixer with spatial sound; no decoders, no device | A graph of audio nodes, for games | Our code on cpal, lewton and hound |
| Sound in 3D | A spatial player that computes gains from two ear positions. No rolloff, no distances to set | Spatial tracks: loudness between a min and a max distance on an easing curve, linear by default, not 1/d. One track for each sound in the world | Inverse distance, Doppler, delay of the sound | A spatial node | Ours |
| Streaming | A decoder reads the file while it plays, on the device thread | A thread for each streamed sound decodes ahead | None | Yes | Ours |
| A change while it plays | Volume, speed and pause every 5 ms, through locks on the device thread | Tweens, smooth, on the device thread, without locks | Smooth | Smooth | Ours |
| Licences | All allowed, with its Symphonia decoders off (MPL-2.0) and lewton and hound on | `triple_buffer`, which it always needs, is MPL-2.0, and so are its Symphonia decoders: `cargo deny check` fails | Allowed | `triple_buffer` and Symphonia are MPL-2.0 | Allowed |
| Platforms | macOS, Windows, Linux (ALSA) through cpal; the web through cpal's feature `wasm-bindgen` | The same; no streaming on the web | Brings no device | cpal or RtAudio | cpal |
| Tests without a device | Its mixer can be read by the program, sample by sample, without a device | A mock backend; the mixed samples can be read only through a backend of our own | All of it is pure | Unknown | Ours |
| New crates | 14 | 20, with a second `glam` (0.34) | 15 to 16, before the code that joins it to cpal | 38 with its default features, with a second `bevy_ecs` | 13 |
| Last release | 2026-10 | 2026-10 | 2023-10 | 2026-11 | |

Kira is the closest fit in what it does, and fails the licence check without an exception for `triple_buffer` in `deny.toml`. Oddio has had no release for three years. Firewheel is young and large. Our own mixer is the most code to write and keep for the least gain. Rodio passes the check, is the most used, and its mixer can be read in tests.

### Who computes the loudness and the side

1. **The library.** Rodio's spatial player knows no rolloff and no distances. Kira's spatial tracks know no 1/d curve.
2. **The engine, in pure functions.** The loudness and the side are numbers from positions and settings. They are the same with any library, are tested without a device, and follow what shipped engines do.

### Which defaults

| | Unity `AudioSource` | Godot 4 `AudioStreamPlayer3D` | Unreal attenuation settings | Web Audio `PannerNode` |
|---|---|---|---|---|
| Curve by default | Logarithmic: 1/distance | `ATTENUATION_INVERSE_DISTANCE`: `unit_size / distance` | Linear | `inverse`: `ref / (ref + rolloff × (d − ref))` |
| Full loudness up to | Min Distance, 1 in a new source | `unit_size`, 10; nearer it grows up to `max_db`, +3 dB | Inner Radius | `refDistance`, 1 |
| Silent from | Max Distance, 500 in a new source. In the logarithmic mode it is ignored and the sound keeps getting quieter | `max_distance`, 0 for none; when set, the sound also fades linearly to it | Inner Radius plus Falloff Distance | Never; `maxDistance` (10,000) ends the attenuation |
| Side | Its spatializer | `sqrt((1 ± cos)/2)` of the horizontal angle, `panning_strength` 1 | Its spatializer | `equalpower` |
| Starts by itself | Play On Awake: yes | `autoplay`: no | | |

Unity's "Logarithmic" is a 1/d curve: Unity's forum says so, and it matches the inverse distance of Godot, OpenAL and the Web Audio API. Unity's manual pages list no default values; 1 and 500 are what its Inspector shows for a new source. Unreal's pages give no defaults for the radii.

Sources: [Unity, Audio Source](https://docs.unity.com/en-us/engine/6000.7/manual/audio/reference/class-audio-source/source-reference), [Unity, maxDistance](https://docs.unity.com/en-us/engine/6000.0/script-reference/unityengine/audiosource/maxdistance), [Unity forum, the logarithmic fall-off](https://discussions.unity.com/t/mathmatical-formula-for-unitys-logarithmic-fall-off-503740/503740), [Godot, AudioStreamPlayer3D](https://docs.godotengine.org/en/stable/classes/class_audiostreamplayer3d.html), [Godot, `audio_stream_player_3d.cpp`](https://github.com/godotengine/godot/blob/master/scene/3d/audio_stream_player_3d.cpp), [Unreal, Sound Attenuation](https://dev.epicgames.com/documentation/en-us/unreal-engine/sound-attenuation-in-unreal-engine), [Web Audio API, PannerNode](https://www.w3.org/TR/webaudio/#PannerNode).

## Decision

1. **rodio 0.23** plays the sounds, with its default features off and `playback`, `lewton` (Ogg Vorbis) and `hound` (WAV) on. Its types stay inside `vibe-audio`: no public signature names them, so it can be replaced inside the crate, by kira for example if `deny.toml` allows `triple_buffer` one day.
2. **The engine computes the loudness and the side** of each sound in every frame, in pure functions (`distance_gain`, `pan_of`, `heard`, `channel_gains`), and writes two gains and a speed for each sound. A source of our own on the device thread reads them and moves to them within about 5 ms, so a sound that moves gives no clicks. The speed is read at the start of each span of 512 frames, so a pitch is right from the first sample.
3. **Defaults.**
   - The curve is `Inverse`, `min_distance / distance`, as Unity, Godot, OpenAL and the Web Audio API. `Linear` is the other choice, as Unreal's default.
   - `min_distance` is 1 m, as Unity and the Web Audio API. Godot's 10 makes sounds louder; a game that wants it sets it.
   - `max_distance` is 500 m, as Unity, and from there the sound is silent, as Godot's `max_distance`. The inverse curve is at 1/500 there (−54 dB), so the cut is not heard, and a sound out of range costs nothing to compute.
   - The side is that of the horizontal angle, as Godot. The pan law keeps the power, with 1 on each side in the middle, so a sound ahead is as loud as one that is not placed.
   - A source starts by itself (`autoplay`), as Unity's Play On Awake, because a scene file has no code to start it. It is placed in the world (`spatial`), because it sits on an entity; music sets `spatial` off. A stereo file that is placed is mixed to one channel, as it is one point.
4. **Groups.** Two groups, `Music` and `Effects`, and a master volume, in the resource `AudioVolumes`. The factor of a sound is the master times its group times its own volume.
5. **The world.** `AudioSource` and `AudioListener` are components, read from scenes by the registry of the engine. `AudioPlugin` is in `DefaultPlugins`. Its two systems run in the phase `Derive`, after the world transforms of the frame: the gains are values computed from the transforms. `Collect` is left to the copy for the renderer (REQ-CORE-010). Without a listener, sounds placed in the world are silent, as in Unity, and the log says so once.
6. **The output.** It is opened when the first `AudioSource` appears, so an app without sound never opens the device. `AudioSettings` chooses the device (the default), an offline mixer that the program reads, or none. Without a device the engine runs, plays nothing, and says so once in the log.
7. **The files** are read through the `AssetReader` and the `AssetRoot` of the world, so a sound comes from the same folder or pack as every other asset. A sound that is not streamed is decoded whole when its source appears, so that playing it costs nothing. A streamed sound keeps the bytes of its file in memory and is decoded while it plays. *Changed by the addition of issue #578 below: the files are read and decoded on the loading threads, into the asset stores.*

## Consequences

- 14 crates are added to `Cargo.lock`: `rodio`, `cpal` with its crates for each system (`alsa`, `alsa-sys`, `coreaudio-rs`, `mach2`, `objc2-audio-toolbox`, `objc2-avf-audio`, `objc2-core-audio`, `objc2-core-audio-types`), `dasp_sample`, `lewton`, `ogg` and `hound`. A build on Linux needs the ALSA headers (`libasound2-dev`), which CI installs.
- Only WAV and Ogg Vorbis are read. MP3, FLAC and Opus need other decoders; Symphonia's need an exception in `deny.toml`.
- A streamed sound is decoded on the device thread. The file is in memory, so no disk read can stop the sound, but a slow machine with many streams could miss a buffer. Rodio's player takes locks on that thread every 5 ms. Kira does neither; this is the price of the licence.
- A sound that is not streamed is decoded in the frame in which its source appears. A long file that is not streamed makes that frame long; music should be streamed.
- Sounds are not in the asset stores of [ADR-0013](ADR-0013-assets.md): they have no handle, no load state, are not read on the loading threads, and stay in memory until the app ends. Moving them into the stores is its own work, after the demo. *Done by the addition of issue #578 below.*
- A sound straight to one side is silent in the other ear. There is no filter by distance (Godot has one by default), no Doppler, no cone, no reverb, no occlusion and no head-related transfer function.
- Rodio renamed most of its API in 0.22 and 0.23. An upgrade changes the few files of `vibe-audio` that name it.
- The tests mix sound in an offline output and measure the samples, so CI checks what is heard without a device.
- The web is not built yet. Cpal can play in a browser, and a browser plays sound only after the player has clicked or pressed a key.

## Not decided here

- Sound in the asset stores of ADR-0013, with handles and loading on threads. *Decided in the addition of issue #578 below.*
- Effects on a group (reverb, filters), more groups, and a limit on the number of sounds that play.
- Doppler, occlusion, head-related transfer functions.
- How the editor shows and plays the sound components.

## Addition (issue #578): sounds are assets of the stores

Status: proposed with the pull request of issue #578; merging it is the maintainer's acceptance.

### Context

Decision 7 read a sound that is not streamed on the main thread, in the frame in which its source appeared, and kept every sound until the app ended. ADR-0013 names sound as a kind of asset of its stores, and its rules hold for every kind: a handle component derived from the component that names the asset, a store with the states, reading and decoding on the loading threads within the budget of a frame, one asset for one name, removal when nothing uses the asset, and packs. Three questions are left that ADR-0013 does not answer: what a store of sounds holds when sources may stream, how `vibe-audio` finds a sound, and what a source does while its sound loads.

How Unity treats the first and the third question, read on 2026-12-13: the *Load Type* of an audio clip (*Decompress On Load*, *Compressed In Memory*, *Streaming*) is an import setting of the clip, that is of the asset, and not of the `AudioSource`. With *Load In Background*, "Unity defers play requests on AudioClips that are still loading in the background until the clip loads fully", and `AudioClip.loadState` gives the state. Unreal's pages on sound waves and stream caching could not be read (they gave no text to the fetch), so they are not used here.

Source: [Unity, Audio Clip](https://docs.unity.com/en-us/engine/current/manual/audio/reference/class-audio-clip).

### Options considered

| Question | Options | Chosen |
|---|---|---|
| What the stores hold | A: one store of the bytes of files; a source decodes them when it plays. B: one store, whose form the first source that names the file decides. C: two kinds of asset, a decoded sound and the file of a streamed sound, each in its store. D: whether a sound is streamed is a setting beside its file (ADR-0026), as Unity's *Load Type* | C. A decodes in the frame or on the device thread when a sound starts, which is what this addition removes. B gives a form that depends on the order of the entities. D moves the field `streamed` out of `AudioSource`, which scene files have used since ADR-0027; it can come later, and C stays its store |
| How `vibe-audio` finds a sound | A: it reads the handle component. B: it asks the table of names for the handle of the name in the source | B. The handle components are in `vibe-engine`, which `vibe-audio` does not depend on. The table is in `vibe-assets`, and a name is looked up only when a sound starts |
| What a source does while its sound loads | A: the request is lost. B: it waits, and the sound starts from its beginning when it is loaded. C: it waits, and starts as far into the file as the time that it waited | B, as Unity defers a play request on a clip that loads in the background. C is the choice for music that has to keep time with something, which nothing in the engine needs yet |
| How a streamed sound is read | A: the whole file into memory on a loading thread, decoded while it plays, as before. B: parts of the file on demand from the device thread | A. B reads a disk or a pack on the thread of the device, where a slow read is a gap in the sound, and the pack reader reads whole assets |

### Decision

1. **Two kinds of sound asset**, both types of `vibe-audio`: `Sound`, the samples of a file decoded whole, and `StreamedSound`, the bytes of a file that a source decodes while it plays. Their stores are `Assets<Sound>` and `Assets<StreamedSound>`, which `AssetPlugin` adds. A file that one source names streamed and another not streamed is two assets, as a picture that a `Material` and a `Skybox` both name.
2. **The handle component** `AudioSourceAssets` is derived from `AudioSource` by `vibe-engine`, as the other handle components; its use, the marks, the events, holds and removal follow from it as for every asset.
3. **The loading threads** read the file and decode it whole for a `Sound`, or open a decoder on it for a `StreamedSound`, so a file that is not a sound fails before it is played.
4. **`vibe-audio` reads no file.** Its systems find the sound of a source in the stores through `AssetNames::find`, and run in the group `AudioSystems`, after the systems of the assets. Without the stores, as in an app with `AudioPlugin` and without `AssetPlugin`, sounds wait and the log says so once.
5. **A request to play waits** for the sound, and the sound starts from its beginning in the frame in which it is loaded. `stop` ends the wait; a sound that fails is not played.

### Consequences

- No frame reads or decodes a sound. A long file that is not streamed costs memory, as before, and time on a loading thread, no longer in a frame.
- A sound is heard some frames after its source appears, by the time that its file takes to load. A game that needs a sound at once holds it with `AssetHolds`, or shows its level when `WaitingForAssets` is gone.
- A voice that plays holds the data of its store without a copy. Removal from the store does not cut a sound that plays.
- `vibe-audio` alone plays only what is in the stores. Its tests put the sounds there with a system of their own; the loading itself is tested in `vibe-engine`.
