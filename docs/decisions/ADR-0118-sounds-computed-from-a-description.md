# ADR-0118: Sounds and music that the engine computes from a description, on the thread of the sound device, beside sounds from files

| Field | Value |
|---|---|
| Status | Proposed. For the maintainer to decide: the choices are in "Public names" and "Questions for the maintainer" |
| Date | 2026-12-15 |
| Serves | Issue #930 (study), part of #803. Follows [ADR-0027](ADR-0027-sound.md) (sound), [ADR-0013](ADR-0013-assets.md) (assets), [ADR-0017](ADR-0017-file-formats.md) (file formats) and [ADR-0044](ADR-0044-sheets-and-frame-lists.md) (a file kind of our own) |

## Context

The maintainer asked to explore sounds and music that are computed, not all read from WAV files. A game would describe a sound with a few numbers (a wave, a pitch and its slide, an envelope, noise, a filter) and the engine would compute it when it plays, a little different each time, so that a repeated act does not sound the same. Music would be notes in patterns that the engine plays, whose tempo and voices the game changes as it goes. Today the 2D examples get their sounds from scripts that write files (#928, #929).

What exists, checked on `develop` at 2c335c48:

- **`vibe-audio` plays files** (ADR-0027): WAV and Ogg Vorbis, through rodio 0.23 on cpal 0.18, which stay private to the crate. A game puts an `AudioSource` on an entity; the field `sound` names a file against the asset root.
- **Sounds are assets** (ADR-0027, addition of #578): a loading thread decodes a file into `Assets<Sound>`, or keeps its bytes in `Assets<StreamedSound>`. `vibe-engine` derives the handle component `AudioSourceAssets` from `AudioSource` (`crates/vibe-engine/src/asset_handles/sound.rs`) and the loader dispatches on the kind of handle (`asset_loader.rs`, `Named::Sound`, `Named::Stream`). `vibe-audio` finds the sound by its name in `AssetNames`.
- **Every playing sound is a `Voice`** (`crates/vibe-audio/src/voice.rs`): it wraps any `Box<dyn Source + Send>` of rodio, makes it stereo, and applies two gains and a speed that the systems of the frame write into atomics (`Controls`). The gains move to their new values within about 5 ms. The groups (`Music`, `Effects`), `AudioVolumes`, the place in the world and `pitch` all reach the sound through these controls, whatever the samples are.
- **The output** (`output.rs`): `start` puts the `Voice` into a rodio `Player`, and the player's queue into the mixer, in the frame in which the sound starts (phase `Derive`, after the systems of the game). `AudioOutputKind::Offline` gives a mixer that the program reads, which the tests use.
- **Files of our own** are TOML written by a person, with an ending of the form `v` and one short word (ADR-0017), loaded on the loading threads like `.vsheet` (ADR-0044) and `.vtiles`.

### What the library allows

Read in the sources of rodio 0.23.0 and cpal 0.18.2 in `Cargo.lock`.

- **A source whose samples are computed is any type that implements `rodio::Source`**: an iterator of `f32` with a channel count and a rate. The engine's `Voice` takes one already, so a computed source needs no change of the output, the mixer or the gains.
- **The thread.** The mixer is pulled by the data callback of cpal, on the thread that cpal makes for the stream (on Linux the ALSA host). Each sample of each source is one call of `next` through the player's queue, the `Voice`, and a converter of the channel count and rate (`UniformSourceIterator`). Rodio's player takes its locks every 5 ms on that thread (ADR-0027, Consequences).
- **The buffer.** `DeviceSinkBuilder::from_device` asks for about 50 ms, rounded to a power of two: 2048 frames at 48 kHz, 42.7 ms. `with_buffer_size` sets another. A source that is added waits in a channel and joins the mix at the next call of the callback.
- **Rates.** A source at another rate than the device is converted by linear interpolation. A computed source at the rate of the device is not converted, except while `pitch` is not 1, which changes the rate of the `Voice`, as for a file.
- **Generators.** Rodio has a sine, a square, a triangle and a saw (`source::SignalGenerator`), and noises of several colours (white, pink, brown and others) behind its feature `noise`, which adds `rand` and `rand_distr`. They have no envelope, no slide, no duty, no filter, and their edges are not band-limited, so a high square folds back into low tones. They are not used: the voice of the prototype is about 400 lines and its sequencer about 200.

### The prototype

`crates/vibe-audio/tests/synthesis_study/`: tests that are all ignored and run by hand, so nothing of it is public API or runs in CI.

- `synth.rs`: one voice. Waves: square with a duty, triangle, saw, sine, and noise that takes a new random value at each period, so its colour follows the pitch. The edges of the square and the saw are smoothed over two samples with polynomial band-limited steps (Välimäki and Huovilainen, "Antialiasing Oscillators in Subtractive Synthesis", IEEE Signal Processing Magazine, 2007). Pitch with a slide in octaves per second, a jump by a factor after a time, vibrato, a slide of the duty, an envelope (attack, decay, sustain, hold, release, each ramp at least 1 ms), a resonant low-pass filter whose cutoff slides (a state-variable filter in the topology-preserving form, Zavalishin, "The Art of VA Filter Design", 2012), and a repeat that starts pitch, jump and duty again. A variation draws changes of pitch, slide, length and cutoff from a seed with xorshift64*.
- `sequencer.rs`: tracks of steps, one voice per track, written as text (`E5 . . . C5 . A4 . -`: a note, `.` holds, `-` ends, `x` is a hit at the pitch of the instrument). A step starts at the sample `round(k × step length)`, counted from the start of the piece as a fraction, so the steps do not drift. A change of tempo holds from the next step; a layer moves to a new gain within about 20 ms; the piece loops back to a step.
- `cpu.rs`, `latency.rs`, `main.rs`: the measures below.

## Measurements

On one development machine (Intel Core i7-9700K, 8 cores at 3.6 GHz, Linux, PipeWire through its ALSA plugin), with other sessions building at the same time (load average about 4). `cargo test -p vibe-audio --release --test synthesis_study -- --ignored --nocapture --test-threads 1`, and the same without `--release` for the dev profile (the workspace's crates at `opt-level = 1`, dependencies at 2).

### Processor time

32 voices, each giving 10 s at 48 kHz, one after the other on one thread. "Alone" calls the voice; "through the mixer" puts each voice into a rodio `Player` and that player's queue into a stereo mixer, as `AudioOutput::start` does, and pulls the mix as the device thread would (the engine's `Voice`, with its gains, is not in it: it is private to the crate). Microseconds of the processor for one voice and one second of sound; in brackets the share of one core that the 32 voices take. Release: the median of three runs; the runs were within about 30 % of each other.

| Voice | Release, alone | Release, through the mixer | Dev, alone | Dev, through the mixer |
|---|---|---|---|---|
| A constant (the mixer's own cost) | | 890 (2.8 %) | | 1,140 (3.7 %) |
| Triangle | 460 (1.5 %) | 1,360 (4.3 %) | 510 (1.6 %) | 1,530 (4.9 %) |
| Saw, band-limited | 520 (1.7 %) | 1,420 (4.5 %) | 520 (1.7 %) | 1,560 (5.0 %) |
| Square, band-limited | 600 (1.9 %) | 1,510 (4.8 %) | 730 (2.3 %) | 1,710 (5.5 %) |
| Noise through a filter that slides | 820 (2.6 %) | 1,680 (5.4 %) | 890 (2.9 %) | 1,930 (6.2 %) |
| Square with everything: slide, jump, repeat, vibrato, duty slide, resonant filter that slides | 2,400 (7.7 %) | 3,330 (10.6 %) | 2,370 (7.6 %) | 3,460 (11.1 %) |

- **A computed voice costs about as much as the library's path for one sound**, which every file pays too: about 18 ns a sample, through the player's wrappers and the converter of channels and rate. 32 voices of the dearest kind take about a tenth of one core.
- **The dev profile is not much slower** for this code (`opt-level = 1`), so a game in a dev build can compute its sounds on the device thread.
- The dearest voice calls `exp2` three times a sample (slide, vibrato, filter). The factor of a slide is the same for every sample and can be computed once; the prototype does not, so its numbers are an upper bound.
- Computing a whole effect in the frame instead (option C below) would take 0.5 to 2.4 ms for each second of sound.

### Latency

From `Mixer::add`, which the engine calls in the phase `Derive` of the frame in which the game asks for the sound, to the first pull of the new source by the device thread: 40 requests at random times. Then, from cpal directly with the same buffer, the delay that the driver reports from a call of the device thread to the moment its samples are played.

| Device buffer | Frames per call | To the first pull: median, 90 %, max | From the call to the device | From the request to the sound, median |
|---|---|---|---|---|
| 2048 frames (42.7 ms), what rodio asks for and the engine uses today | 2048 | 26 ms, 38 ms, 160 ms | 128 ms | about 154 ms |
| 512 frames (10.7 ms), `with_buffer_size` | 512 | 4.9 ms, 8.2 ms, 25 ms | 32 ms | about 37 ms |

- The driver keeps three periods queued, so the delay to the device is three times the buffer. The largest wait to the first pull was the first request after the device opened.
- **A computed sound has the same latency as a file**: both start in the frame of the request and wait for the device. The 154 ms are a gap of the output today, for files too; a smaller buffer is its own step (below). Without a device, as in CI, the latency cannot be measured; it is then the buffer of the device times about four.

### Rendered sounds

Written by `effects_and_a_pattern_are_written_as_wav_files` to `target/synthesis-study/`, 16-bit mono at 48 kHz; the pictures were made with ffmpeg (`showwavespic`, `showspectrumpic` with a logarithmic scale) and looked at. Each effect is played three times with the seeds 1, 2 and 3, with 0.15 s between them. The test checks that the peak is below −1 dBFS, that each file starts and ends at silence, and that no envelope moves by more than 1/48 of its range between two samples (from 0 to full in 1 ms at the least), which is where a computed sound would click.

| File | Length | Peak | What the pictures show |
|---|---|---|---|
| `jump.wav` | 1.19 s | −6.9 dBFS | A square that rises from about 220 Hz; its partials go up in parallel lines and fade above the 6 kHz filter. Each play is a little higher or lower and longer or shorter. The waveform: a 2 ms attack, a decay to 0.7, the hold, a straight release to zero. At each start, a short line over all frequencies, 60 dB or more below the peak above 10 kHz: the 2 ms attack |
| `pickup.wav` | 1.33 s | −8.0 dBFS | Two notes, B5 and a fourth above after 70 ms, a square with a duty of 25 % (every fourth partial is missing). Above 10 kHz there are partials folded back from above half the rate, about 40 dB below the main ones: the band-limited edges lower them but do not remove them. A filter on the effect, or more samples per period, would |
| `explosion.wav` | 3.23 s | −4.0 dBFS | Noise held at 2.4 kHz falling by 1.2 octaves a second through a filter that closes: the energy moves down over 0.9 s, and the dark lines that fall with it are the zeros of the held noise at multiples of its rate. The three plays differ a little in length and in colour |
| `pattern.wav` | 7.80 s | −2.7 dBFS | Four bars at 128 beats a minute: a square lead with vibrato (its partials wave), a triangle bass, and the drums, whose layer comes in at the start of bar 2 (the kick, the snare as noise, the hats as short lines over all frequencies). No line over all frequencies where none is meant; the release of the last notes ends at silence |

`notes_start_on_their_samples_through_a_change_of_tempo_and_a_loop` checks that 12 steps start on exactly the samples computed ahead, with a change of tempo from 120 to 137 made in the middle of a step and a loop back from step 8 to step 4. `one_seed_gives_one_sound` checks that a seed gives the same samples again and another seed others.

## Options considered

### Where the samples are computed

| | A: on the device thread, for each play | B: on a loading thread, once per description, into a `Sound` | C: when the sound starts, in the frame, into a `Sound` | D: at build time only, into WAV files |
|---|---|---|---|---|
| Variation | Any, for each play, from a seed | A few versions computed ahead, one chosen per play; or none | Any | None, or a few files |
| Changes while it plays (tempo, layers, a slide that follows the game) | Yes, through atomics as the gains are | No | No | No |
| Music | Yes: a sequencer is a source | A whole piece in memory: 23 MB a stereo minute, no change of tempo | No | A file, as today |
| Cost | On the device thread, per sample: 0.5 to 2.4 ms a second per voice, about what the library's path costs a file | Once, on a loading thread; memory for each version (192 KB a mono second) | In the frame: 0.5 to 2.4 ms for each second of the effect | None while the game runs |
| Risk | A slow voice is a gap in the sound; a cap on voices bounds it | None new | A long frame on a long sound | None new |
| Latency of the first play | That of a file | That of a file | That of a file | That of a file |
| Code in the engine | The voice, the sequencer, a source | The voice, a loader | The voice | The voice and a step of the build |

### How a game writes a description

1. **A file kind of its own**, TOML with its own ending, named by `AudioSource::sound` as a file is. The same component, the same groups, the same place in the world, the same packs and holds; the editor can show it and play it later. Like `.vsheet`.
2. **A component with the parameters**, beside or instead of `AudioSource`. The sound design is then in each scene file and each entity, and the same sound on two entities is two copies. A second component doubles `volume`, `group`, `spatial` and the rest.
3. **Code only**: a game builds the description in Rust and puts it into the store under a name, as an app without `AssetPlugin` puts sounds into the stores today. It needs no file, and does not show in the editor.

### Music

1. **A piece as its own file kind**, played by the same voices as effects, as one source in the group `Music`.
2. **Music from files only**, with layers as several streamed files started together. Changes of tempo are not possible, and the layers start in step only when no call of the device thread falls between their starts: each source joins the mix on its own, and nothing holds two back for the same sample.
3. **A complete music format of another kind** (standard MIDI files with a set of instruments): a reader, a set of instruments to ship, and no way to describe the instruments with the same numbers as the effects.

## Decision (proposed)

1. **A computed sound is a `rodio::Source` made in `vibe-audio` and played through the same `Voice`** on the device thread, for each play (option A). Nothing in the output, the mixer, the gains, the groups or the place in the world changes: `AudioSource` with `volume`, `group`, `spatial`, `rolloff`, the distances and `pitch` (still a factor on the speed, as for a file) apply as they do to a file. `streamed` has no meaning for it and is ignored.
2. **An effect is a file `.vsound`**, TOML, one voice, named by `AudioSource::sound`. A game can also put a description made in code into the store under a name (option 3 above, beside the file). Example:

   ```toml
   wave = "square"      # square, triangle, saw, sine, noise
   duty = 0.5
   duty_slide = -0.6    # per second
   pitch = 220          # Hz, or a note: "A3"
   slide = 2.5          # octaves per second
   cutoff = 6000        # Hz; left out: no filter
   volume = 0.45

   [envelope]
   attack = 0.002
   decay = 0.04
   sustain = 0.7
   hold = 0.12
   release = 0.08

   [vary]               # up and down, drawn for each play
   pitch = 1.5          # semitones
   slide = 0.15         # share of the slide
   length = 0.1         # share of the hold
   ```

   The other parameters are those of the prototype: `jump` and `jump_time`, `vibrato` (depth in semitones, rate in Hz), `cutoff_slide`, `resonance`, `repeat`. One voice per file: a sound of two voices (a thump under a noise) is two sources until somebody misses it in one file.
3. **The asset.** A loading thread reads and checks the file into a store of descriptions (`Assets<SoundDescription>`); the loader knows it by its ending, as it knows `.vsheet`, because a description is not a sound file whose content tells its format. A file that is wrong fails with its line, as a sheet does. Packs and `AssetHolds` work as for every asset.
4. **Variation.** Each play draws a seed from a generator of the output that is seeded once, so a run of the same input in the same order gives the same sounds. A source can fix the seed. The same description with the same seed is the same samples on every machine.
5. **Music is a file `.vmusic`**, TOML: a tempo, steps per beat, instruments (each a `.vsound` by its path, or the same keys inline), patterns of tracks written as steps of text, the order of the patterns, the pattern from which it loops, and layers (named groups of tracks). It plays as one source with the `Voice` of its `AudioSource`, in the group `Music`. Its steps start on exact samples on the device thread. The game changes the tempo (from the next step), the gain of a layer (over about 20 ms) and a transposition through a component or resource whose values reach the device thread through atomics, as the gains do. The position (pattern, step) is written back by the device thread for the game to read, so that it can act in time with the music, one frame late at most.
6. **Rendering to a file.** The voice and the sequencer are pure code that can compute their samples without a device: a function gives the samples of a description and a seed, which a test, a tool or the editor writes to WAV or draws. The build step does not render the descriptions: a computed sound costs little while it plays, and a file would lose the variation.
7. **No new dependency.** The voice, the filter, the noise and the sequencer are the engine's code. TOML is read with the parser that `vibe-assets` has.

## Consequences

- Effects and music can be written as small text files, changed without compiling, and differ a little at each play. The examples could later replace the WAV files that their scripts write.
- The device thread computes the voices: the cost per voice is in the measurements. A limit on the number of voices that play (the gap "no limit on the number of sounds" of ADR-0027) becomes more needed; it is a step of its own.
- The latency from a request to the first sample is that of a file: a sound starts in the frame of the request and is heard after the buffer of the device. With rodio's buffer of 2048 frames that is the latency measured above; a smaller buffer is a setting of the output, a step of its own.
- A sound computed in a dev build runs at `opt-level = 1`; the measured cost there is within about 25 % of a release build, so a dev build needs nothing of its own.
- The engine has two kinds of description to keep in step with the editor and the docs.
- The pure render function makes waveforms and spectrograms of computed sounds testable without a device, as the offline output does for files.

## What the editor needs later

Not in this study, and not before the Inspector shows `AudioSource` (a gap of `docs/systems/audio.md`):

- A panel for a `.vsound`: a field or a slider for each parameter, Play, a button that draws a new seed, presets to start from (jump, pick-up, hit, explosion, blip), and a picture of the waveform from the render function. Playing needs an output in the editor, which it does not open today.
- A grid for a `.vmusic`: tracks as columns, steps as rows, play from a step, mute and solo of a layer, the tempo.
- Reading a changed file while the game runs, which no asset has yet (ADR-0115).

## Steps

Each is an issue, part of #803. The order keeps the pull requests independent where possible.

| Step | Issue | What | Depends on |
|---|---|---|---|
| 1 | #937 | The voice and its description in `vibe-audio`, variation from a seed, the samples of a description without a device | |
| 2 | #938 | `.vsound` files, loaded as assets and played by `AudioSource` through the `Voice` | #937 |
| 3 | #939 | The sequencer and `.vmusic` files, with tempo, layers and position for the game | #937, #938 |
| 4 | #940 | A smaller buffer of the sound device, measured (for files too) | |
| 5 | #941 | A limit on the number of sounds that play | |
| 6 | #942 | The platformer's sounds and music as `.vsound` and `.vmusic` files | #928, #938, #939 |
| 7 | #943 | The editor makes and plays `.vsound` and `.vmusic` files | #938, #939, the Inspector for `AudioSource` |

Steps 1, 4 and 5 can be worked on at the same time; 4 and 5 both touch `output.rs` of `vibe-audio`, in different functions. Each step that adds behaviour brings its requirement and its part of `docs/systems/audio.md`.

## Public names

For the maintainer to choose; alternatives in brackets.

- The endings `.vsound` (`.vsfx`) and `.vmusic` (`.vsong`, `.vtune`).
- In a `.vsound`: `wave` with `square`, `triangle`, `saw`, `sine`, `noise`; `duty`, `duty_slide`, `pitch`, `slide`, `jump`, `jump_time`, `vibrato`, `cutoff`, `cutoff_slide`, `resonance`, `repeat`, `volume`; `[envelope]` with `attack`, `decay`, `sustain`, `hold`, `release`; `[vary]` with `pitch`, `slide`, `length`, `cutoff`.
- In a `.vmusic`: `tempo`, `steps_per_beat`, `[instruments]`, `[patterns]`, `order`, `loop_from`, `[layers]`; in a step, a note name, `.`, `-` and `x`.
- `vibe-audio`: `SoundDescription` (`Synth`, `EffectDescription`), `Piece` (`Music`), a field `seed` of `AudioSource`, and the controls of a piece (`MusicControls`).

## Questions for the maintainer

1. Computing on the device thread for each play (A), or only once per description on a loading thread (B), which loses the variation and the music?
2. One voice per `.vsound`, or layered voices in one file from the start?
3. Should the seed of each play be drawn so that a run repeats (proposed), or from the clock?
