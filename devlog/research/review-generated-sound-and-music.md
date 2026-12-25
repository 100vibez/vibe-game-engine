# Review: sound and music that the engine computes

| Field | Value |
|---|---|
| State | Research written. **No measurement was run.** The [measurement plan](#6-measurement-plan) waits for the maintainer's acceptance. No requirement and no decision record changes status here |
| Started | 2026-12-25, issues #910 and #939, after the maintainer's decision of 22 December 2026 on both |
| Read on | `develop` at `b0eca4fe` |
| Rule | [CONTRIBUTING.md, 6.4](../../CONTRIBUTING.md#64-no-names-of-other-engines): a technique is named by what it does, its source is the paper. Sources are listed in [section 7](#7-sources) with what was read of each |

## Question

On 22 December 2026 the maintainer decided that the demo's sounds, effects and music are made by
the engine's own algorithms wherever that is good enough, and asked first for "research of the
current state of the art, and measurements of the CPU cost of real-time generation on both
development machines", with a measurement plan "written and accepted before any run" (#910, #939).

This document answers five questions and gives the plan:

1. What does the engine compute today, at what cost, and how does it sound to the maintainer?
2. What is the state of the art, about 2018 to 2026, for sound made at run time?
3. The same for music, and how does the proposal of #939 stand against it?
4. Where is the field going for 2027 to 2030, and which of today's choices are dead ends?
5. What should be built for #910 and #939, in which order, and what should not?

## Summary

- **The run-time models are the right kind.** In what was read, research since 2018 has not
  replaced the resonator bank, the bubble and the noise band at run time. It has changed where
  their numbers come from: from recordings and from learned predictors, not from hand tuning.
- **The gap to "professional" is not the models' cost. It is three missing things**: numbers
  fitted to reference recordings, a place for the sound (a shared reverberator and simple bus
  effects), and a blind comparison against recordings. The two published listening tests that
  were read rate plain procedural models well below recordings. In one of them, added
  reverberation, compression and equalisation raised three of five models by about ten points
  of 100.
- **Learned synthesis does not fit the device thread.** One stream of the fastest learned
  decoder that was found costs about as much as fifteen of the engine's wood hits. Text-to-sound
  models take seconds and gigabytes. They are tools for making content, not voices.
- **#910:** compute the contact sounds (hits, steps on every floor, clicks of mechanisms, doors and
  the gate), the wind and the menu cues. Use recordings for birds, the platform's motor and
  handling sounds. Two model families are missing: steps on hard floors and sustained contact.
- **#939:** build `.vmusic`, but not as proposed. Five single-voice tracks cannot hold the
  repository's own platformer music. The proposal has layers, tempo and transposition, and lacks
  one of the two standard arrangement techniques: a change of section at the next bar.
- **Cost:** the repository's own numbers say that 32 voices of the continuous models (stream, pour,
  wind, heavy rain) take 80 to 95 % of a block on average, and nobody has measured the worst block
  of anything. The plan measures the worst block on both machines.

## 1. What the engine computes today

Read from `crates/vibe-audio/src/`, [the audio guide](../../docs/systems/audio.md),
[ADR-0118](../../docs/decisions/ADR-0118-sounds-computed-from-a-description.md),
[ADR-0124](../../docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md),
[ADR-0162](../../docs/decisions/ADR-0162-footsteps-computed-on-the-game-thread.md) and
[ADR-0141](../../docs/decisions/ADR-0141-a-reverberator-of-the-place-is-not-chosen-yet.md).

All costs below are the repository's own, from the audio guide: one Intel Core i7-9700K, Linux,
release build, 48 kHz, blocks of 512 frames (10.7 ms), through the whole path of a sound, less the
empty mixer. They are **means over two seconds of sound**, some taken with other work on the
machine. No worst block was measured for any kind. Nothing was measured on the Mac.

| Kind | Model behind it | Computed on | µs per voice and second of sound | 32 voices: mean share of a 10.7 ms block |
|---|---|---|---|---|
| WAV file (the reference) | Stored samples | Device thread, mixing only | 1,710 to 1,930 | 5.5 to 6.2 % |
| `.vsound`: pick-up, jump | One oscillator (square with a duty, triangle, saw, sine, held noise) with smoothed edges, a pitch that slides, jumps and waves, an envelope, a resonant low-pass, a variation from a seed | Device thread | 2,070 to 2,600; 2,930 to 3,760 | 6.6 to 8.3 %; 9.4 to 12 % |
| Hit on wood, metal, stone, glass (`.vsurface`) | Modal synthesis: a bank of damped two-pole resonators in groups of eight, driven by half a sine of force whose length follows the contact law of Hertz, over a short burst of noise and an optional low body resonance | Modes on the game thread (1.7 to 23 µs a hit), samples on the device thread | Wood 2,580 to 3,540; metal, first 2 s, 6,360 to 7,610 | 8.2 to 11 %; 20 to 24 % |
| Hit on water | Bubbles that rise in pitch, and a burst of noise | Device thread | 7,502 | 24 % |
| Step on gravel, snow, grass, wood | The force of a foot (heel, then the ball) drives grains through band-pass resonances, a thud and a swish, or the modes of a board with a scuff and sometimes a creak | **Game thread**, whole, 0.79 to 1.85 ms a step; the device thread plays the samples | 1,950 to 2,650 | 6.2 to 8.5 % |
| Rain (one stereo voice is the whole shower) | Drops at random times of three kinds (tick, pat on a leaf, bubble in a puddle) over a bed of distant rain | Device thread | 8,432 at 70 drops a second to 25,085 at 10,000 | 27 to 80 % |
| Wind (one stereo voice) | A slow curve of speed moves a broad band of noise, a whistle, leaves and a low buffet | Device thread | 18,225 to 25,252 | 58 to 81 % |
| Drips, stream, pour | Bubbles at a rate, over noise; the pour through the resonance of the air left in the vessel | Device thread | 4,306; 29,707; 26,957 | 14 %; 95 %; 86 % |
| Fire | A roar that flickers, a hiss, and crackles in clusters | Device thread | 14,922 | 48 % |
| Explosion | Kept as a model by the maintainer; "has no step of its own yet" (ADR-0124) | Not in the engine | | |
| Shots | Recordings, by the maintainer's verdict | | | |
| Music | None in the engine. The platformer's two songs are written to Ogg files by `examples/platformer/make_sounds.py` | Before the game runs | | |
| The place (room, echoes) | None. ADR-0141 measured three ways and chose none: each failed its decay time | | | |

What follows from the table, before any new measurement:

- **A voice from a file costs almost as much as a computed one.** The path of the library (one
  call a sample through the player, the voice and the converter) is 1.7 to 1.9 ms a second for a
  WAV file. The pick-up costs 2.1 to 2.6 ms. So most of the cost of a short computed sound is the
  path, not the model.
- **The continuous models are the dear ones**, by a factor of 3 to 10 over a hit on wood; drips
  are the exception. One voice of each is cheap (a full stream is 3 % of one core). Thirty-two of
  them are not. The limit on voices counts a stream and a pick-up as the same.
- **All means.** A device thread fails on its worst block, not on its mean.

### What the maintainer said about how it sounds

Quoted from the records. Nothing here is this study's judgement: this study listened to nothing.

| When | About | Words |
|---|---|---|
| 2026-12-16, recorded in ADR-0124 | The 26 sounds of the Python prototype | "They are not bad. The whole approach is promising. Not quite premium quality yet, but sure we can keep them." |
| The same | Each family | Impacts, footsteps, water, rain, wind, fire and the explosion: "Models". Shots: "Recordings" |
| 2026-12-22, recorded on #982 by the session that ran the check | The engine's own hits, steps, rain and wind in the physics demo, on the Mac | "Verdict: every sound passes for now. They are not bad, but they need substantial fine-tuning to reach a professional level." |
| The same | What comes next | "the tuning goes with the measurement and blind-listening work for the engine's own sounds (#910)" |

No verdict was found in the repository or its issues for the `.vsound` files (jump, pick-up), for
the engine's water and fire (#980 records "manual first listening pending"), or for the
platformer's scripted sounds and music.

## 2. State of the art: sound made at run time

Each part gives what the sources say, then what it means for the engine. "Read" in
[section 7](#7-sources) says how much of each source was read; where only the abstract was read,
only the abstract is used.

### 2.1 Impacts: modal synthesis and where its numbers come from

- A review of 99 papers on sound made at run time by rule counts modal synthesis as its most used
  technique (26 references) and collisions as its most treated sound (15) (Menexopoulos, Pestana
  and Reiss 2023, table 1).
- **From geometry.** A learned solver predicts the modes of a new shape and how it radiates in
  under a second on a GPU, close to the numerical reference (Jin, Li, Wang and Manocha 2021).
- **Learned, with an audio loss.** A network generates the resonators of a 2D shape and material
  through a bank of differentiable recursive filters, and is trained on the sound, not on the
  parameters; the authors see it "paving the way" to models "learned directly from recordings"
  (Diaz, Hayes, Saitis, Fazekas and Sandler 2022). A related work estimates the coefficients of
  second-order resonators with a network conditioned on physical parameters, for contact sounds in
  real time under interactive control (Diaz, Saitis and Sandler 2023). Both abstracts.
- **From recordings.** A public set holds 150,000 recordings of the impacts of 50 everyday objects,
  with the point struck, the force of the contact and the microphone's place (Clarke and others
  2023).

**For the engine.** In all of these the run-time part is a bank of second-order resonators, which
`synth/resonators.rs` already is. The research changes the source of the frequencies, dampings and
gains. The engine takes them from four shape formulas (`plate`, `bar`, `shell`, `random`) and a
loss factor. That is the weak point, not the bank. ADR-0124 already noted a second one: "A real hit
also has the sound of the thing that struck."

### 2.2 Sustained contact: scraping, rolling, friction

- A source-filter model for scraping and rolling constrains the contact force with non-linearities,
  varies the normal force with the motion and morphs impulse responses with the place of contact.
  In listening experiments it gives realistic sounds that convey physical information "similar to
  that in recorded sounds" (Agarwal, Cusimano, Traer and McDermott 2021).
- The review counts friction (12) and rolling (13) among the most treated sounds
  (Menexopoulos and others 2023, table 1).

**For the engine.** It has no sustained contact. ADR-0124 left it "a later step" because the
physics did not report contacts that last. The demo needs it: doors, the gate, a box that is
dragged. The same resonator bank serves; the new part is the excitation.

### 2.3 Footsteps

- A listening test with 19 people (16 kept) compared recordings, six older synthesis methods and
  two adversarial networks trained on 81 samples. Three results matter here. One procedural model
  served as the low anchor; a second, which the authors call "a fairly basic implementation", and
  the statistical and sinusoidal methods were rated lowest. A "more recent and advanced
  procedural model" scored higher, and an additive method that sums "five core elements (modal
  impact, noisy impact, chirped impact, band-limited noise, equalised noise)" higher still. Both
  networks scored "as high as the reference" (Comunità, Phan and Reiss 2021).
- A differentiable synthesizer with an added model of transients improves impulsive sounds such as
  footsteps and gunshots (Liu, Jin and Gunawan 2023, abstract).

**For the engine.** The engine's step models were not in the test, so their rank is not known.
They are procedural models of the same general kind as the three that were. The test says that
detail and layers decide the rating: a step built from an impact of modes, a noisy impact, a
chirp and two noise bands rates higher than the simple models. It also says a learned generator
can equal recordings offline. The paper gives no run-time cost and no control by force or speed.

### 2.4 Liquids, rain, fire, wind

- A survey of sound synthesis in computer graphics describes liquid sound as the sound of bubbles:
  an isolated bubble is a damped sinusoid whose frequency and damping follow its radius, and a
  model of single bubbles synthesizes pouring, a river and rain in real time. Later work couples
  bubbles to a fluid simulation (Liu and Manocha 2020).
- The review counts fire (13), wind (12) and rain (9) among the most treated sounds
  (Menexopoulos and others 2023, table 1).
- In a 2026 test with 20 listeners against recorded references, five procedural models scored
  from 28.85 (a fire) to 56.40 (an explosion) of 100 as they were. With reverberation,
  compression, equalisation or distortion added, three rose by about ten points: the fire to
  40.45, still in the "slight resemblance" range, a helicopter from 41.10 to 51.20 and a gun from
  35.95 to 45.60. The explosion fell to 52.55. A rocket's rise was not significant. A jet was
  left out because listeners found it "too synthetic". The paper's text counts this as a
  significant improvement "in five of the six categories"; its table 3 shows the figures given
  here (Garcia and others 2026).
- A network that filters white noise through 2,048 fixed bands models footsteps, a thunderstorm,
  pottery, knocking and metal from short recordings, and is driven by a loudness curve or by curves
  that the user draws (Barahona-Ríos and Collins 2023).

**For the engine.** Its bubble, drop and noise-band models are the real-time branch of this
literature; nothing cheaper and better was found. The 2026 test is the closest measure found of
how such models stand against recordings: far below, helped in three cases of five by effects
on the bus, and in one case harmed. The engine has no bus effects to try.

### 2.5 Granular and concatenative methods

- The survey describes granular synthesis as rearranging grains of 10 to 50 ms. A method that
  cuts a recording into small segments and picks them by loudness, periodicity and spectrum
  synthesized rain, and later wind, at any length; the survey places it "in the preparation stage
  of a sound bank" (Liu and Manocha 2020).
- A learned space of grains replaces the table of descriptors and needs no stored grains (Bitton,
  Esling and Harada 2020, abstract).
- Slides of a 2010 conference talk by an audio programmer of a console maker name the cases where
  computed sound pays: sounds that repeat (footsteps, impacts) and sounds that take much memory
  (wind, waves). They state that computed sound "is not necessarily more CPU expensive", and
  propose to combine analysis of recordings with synthesis (Fournel 2010).

**For the engine (a reading).** Granular methods need recordings as their material. They are the
way to vary a recording where no model exists: birds, a motor, a crowd. The engine has no grain
player. It is the cheapest answer for the classes that ADR-0124 leaves to recordings.

### 2.6 Differentiable signal processing: synthesis with learned controls

- The founding paper puts classic signal processing (oscillators, filtered noise, reverberation)
  inside a network that learns their controls, and reaches high fidelity "without the need for
  large autoregressive models" (Engel, Hantrakul, Gu and Roberts 2020, abstract).
- A review of the field lists its gains: audio quality, good results "using only minutes of audio",
  faster inference, parameters that can be read, and controls such as pitch and loudness. It lists
  the price: the strong assumptions "narrowly constrain these models to their respective domains
  of application"; sounds that are polyphonic, inharmonic or dense with transients are little
  explored; envelopes and recursive filters are not straightforward to optimise, and the
  frequencies of FM cannot yet be fitted by gradient (Hayes, Shier, Fazekas, McPherson and Saitis
  2023).
- Single results: an FM synthesizer of an established design, controlled by a network trained on
  instrument recordings (Caspe, McPherson and Sandler 2022); 10 to 20 learned wavetables that give
  high-fidelity synthesis (Shan and others 2022); drums from sinusoids, noise and a learned
  transient (Shier and others 2023); a loss made for matching drum sounds with a physical model,
  where the usual spectral loss converges slowly (Han, Lostanlen and Lagrange 2023). All
  abstracts.
- **Sound matching** is the name of the task: find the parameters of a given synthesizer that best
  match a target sound. It began with genetic search and now uses networks and audio losses (Hayes
  and others 2023, section 2.1.4).

**For the engine.** Its models are synthesizers of exactly this kind, with a few dozen numbers
each. Sound matching against a recording is the published way to set those numbers. It runs
offline, in a tool, and leaves the run-time code as it is.

### 2.7 Neural synthesis and codecs: what they cost on a CPU

Figures as the papers give them. The processors differ, so only the order of magnitude compares.

| System | What the paper measured | As a share of real time |
|---|---|---|
| A variational autoencoder for 48 kHz audio (Caillon and Esling 2021) | 985,000 samples a second on a laptop CPU, "20 times faster than real-time"; the number of cores used is not stated | About 5 % for one stream |
| A neural codec, decoding (Défossez and others 2022, table 5) | On one thread of a 2019 laptop: 10.4 times real time at 24 kHz, 5.1 times at 48 kHz | 10 % and 20 % of a core for one stream |
| A noise filterbank network (Barahona-Ríos and Collins 2023) | 30 s of 44.1 kHz audio in 13.4 s on a desktop CPU; 464,000 parameters, but about 1 GB of noise bands | 45 % for one stream |
| A text-to-audio model made fast (Novack and others 2025) | About 12 s of stereo audio in 75 ms on a data-centre GPU, and in 6.6 s on a phone's CPU with 3.6 GB of memory, after 8-bit weights | Not a voice: seconds for each sound |
| The engine's dearest voice, a full stream, for scale (section 1) | 29.7 ms a second on one core | 3 % |
| The engine's wood hit, for scale | 2.6 to 3.5 ms a second | 0.3 % |

- A challenge on synthesized everyday sounds (seven classes, footsteps and rain among them) ranks
  systems by a distance between distributions of embeddings and by listeners' ratings of quality,
  fit and diversity (Choi and others 2023; Kilgour and others 2019 for the distance).
- Newer generators take controls that a game could give: the times of events (Chung, Lee and Nam
  2024, abstract), or curves of loudness, brightness and pitch from a vocal imitation (García and
  others 2024, abstract).

**For the engine.** One learned stream costs what about fifteen wood hits or two streams of water
cost, before any control network. A text-to-sound model cannot answer a contact at all. Nothing
that was read of these says that they give the same samples on every machine, which REQ-AUDIO-009
requires of the engine's voice.

### 2.8 How the field judges a computed sound

- Of the 99 papers of the review, 45 have no evaluation at all, and 18 compare their sound with
  something else by listening (Menexopoulos and others 2023, table 2).
- The survey of graphics asks for "plausible, quantitative sound evaluation metrics" (Liu and
  Manocha 2020).
- The tests found use a hidden reference and an anchor, with recordings as the reference
  (Comunità and others 2021; Garcia and others 2026).

**For the engine.** Its method so far is pictures looked at by a session and one listening by the
maintainer. A test with recordings as the reference is the field's own bar, and the only way found
to give "professional" a number.

## 3. State of the art: music

### 3.1 Music in patterns

- The module format of the first trackers stores 4 channels (6 or 8 in later files), 31 samples,
  patterns of 64 rows and an order table of up to 128 positions. Each cell holds a sample, a pitch
  and one effect. The effects include an arpeggio that cycles three notes in one row ("usually
  used to simulate chords"), slides, vibrato, tremolo, a volume and volume slides, a retrigger, a
  delayed start and a cut of the sample, a jump to a position, a break to the next pattern, and
  the speed set from inside the song (Hamre and others, format description, 4th revision).
- A current synthesizer for programs of 4,096 bytes computes all its sound from a small bytecode;
  "a fairly capable synthesis engine can already be fitted in 600 bytes". It allows 32 voices in
  all, several voices per instrument and per track, unison oscillators, a compressor and an
  equaliser (Sointu, README).
- Very short programs can make music with no stored notes at all (Heikkilä 2011, abstract).

**For the engine.** `.vmusic` is a tracker without the tracker's effects. The first trackers'
format has per-row volume, slides, arpeggio and jumps; the proposal has a note, a hold, an end and
a hit. That four channels were enough because of those effects is a reading, supported by the
format's own note on the arpeggio.

### 3.2 Adaptive and generative music in games

- A survey of 34 systems separates **horizontal arrangement** (composed beats, bars or phrases
  put in a new order over time) from **vertical arrangement** (instruments or groups of
  instruments taken out of and put back into the mix), and both from composition and from
  performance (the interpretation and playback of a composition). Systems of the industry
  "generally address the arrangement task on grid", are rule-based and use recorded audio;
  academic systems compose notes with more varied algorithms, and many "have not been integrated
  into or evaluated within actual gameplay". A phrase lasts 8 to 32 seconds, so a system that
  changes only at the end of a phrase "may feel disconnected from the gameplay". The survey names
  two linked weaknesses of the industry's way: a narrow expressive range (its example makes music
  at one tempo and in one key only) and the labour of annotating every piece with its transitions
  (Plut and Pasquier 2020, read as chapter 2 of Plut 2022).
- A patent of 1994 describes the arrangement on a grid in full: musical sequences with **decision
  points**; jumps taken at those points when the game has enabled them; transition phrases;
  instrument parts enabled, disabled or set in volume; transposition; tempo; and any command
  "deferred to the next musically appropriate moment" (Land and McConnell 1994).
- A 2025 overview of the same field states: many academic systems are "too experimental or
  computationally expensive" for developers, and rule-based systems dominate the industry. The
  quality of many academic systems "is currently not up to industry standards". And "music quality
  depends on more than symbolic representation": expressive rendering is among the "unresolved
  challenges" (Luo and Reiss 2025).
- Single systems: several composing agents with recurrent networks and evolved rules, driven by a
  model of the game's context, put into two games, where players reported higher immersion than
  with the original soundtracks (Hutchings and McCormack 2019); a Transformer that generates
  layers, chosen by a model of emotion (Santos and others 2022, abstract); music generated towards
  an emotion read from the players' speech (Ferreira, Lelis and Whitehead 2020, abstract).

**For the engine.** What ships in games is arrangement on a grid, by rules, both ways: sections in
a new order and layers in and out. #939 has the layers and no sections.

### 3.3 Symbolic generation with learned models, and a game's budget

- Transformers generate minute-long pieces with structure (Huang and others 2018), fill in
  accompaniment for given notes (Thickstun and others 2023) and fill tracks and bars under control
  of instrument and density (Ens and Pasquier 2020). All abstracts. A survey covers the
  representations and models (Le and others 2025, abstract).
- The author of the 2020 survey then used the last of these in a game score and reports: the model
  "is not currently capable of real-time generation". The variations were generated ahead, rendered
  to audio files and re-sequenced at run time, because "real-time synthesis cannot currently match
  the fidelity or computing performance of offline synthesis" (Plut 2022, section 6.5).
- A recurrent model built for performance answers each event "with latency below ten milliseconds"
  (Shepardson, Armitage and Magnusson 2022, abstract). The paper names the GPU it was trained on,
  not the processor of that figure.
- Audio models are far from a CPU: a "live" music model of 750 million parameters reaches 1.8 times
  real time on a data-centre GPU (Lyria Team 2025).
- Control is still research: a 2026 paper trains a MIDI model to follow a requested similarity to
  a theme (Luo and others 2026, abstract).

**For the engine.** No source that was read gives the processor cost of a learned composer
running inside a game. One research system was rated above the original soundtracks in two games
(Hutchings and McCormack 2019); what was read of it gives no cost. The author who used a
Transformer generated ahead of time. Small recurrent models may fit a CPU (a reading: the one
figure found names no processor). They bring weights, a training corpus and its licence, and
output that is not the same on every machine.

### 3.4 Small synthesizers on the CPU

- **Subtractive:** an oscillator through a filter and an envelope. The engine's voice is one
  (ADR-0118, with its own sources).
- **FM:** "complex timbre from a compact set of design primitives" (Caspe and others 2022,
  abstract). The engine has none.
- **Wavetable:** 10 to 20 one-period tables give high fidelity (Shan and others 2022, abstract).
  The engine has none.
- **Drums without samples:** sinusoids, noise and a transient (Shier and others 2023, abstract).
  The platformer's script does a plain form of it: a kick is a triangle with a fast slide down, a
  snare is noise over a triangle, a hat is high-passed noise.
- **Physical models of strings and pipes:** no source on them was read in this session; see
  "Not read".

### 3.5 What makes computed music sound good or cheap

Evidence:

- Reverberation, compression and equalisation raised the rating of three of five computed sounds
  and lowered one (Garcia and others 2026, table 3). The test was on sound effects, not music.
- The industry moved to recorded audio "most likely due to an assumed dislike of MIDI sounds in the
  audience", yet awarded games "make heavy use of synthetic instruments" (Plut and Pasquier 2020).
- What a performance adds to a score is timing and dynamics: a set of 13 hours of drummers'
  performances with "fine-grained timing and dynamics" lets a model turn a quantised score into a
  performance, which the authors call humanisation (Gillick and others 2019, abstract).
- Mixing can be expressed as a few readable parameters per track (Steinmetz and others 2020,
  abstract).
- Small reverberators ring: the "metallic ringing" of delay networks is stronger with fewer delay
  lines, and can be reduced by optimising the feedback matrix and the gains (Dal Santo, Prawda,
  Schlecht and Välimäki 2025).
- Even the 4 KB synthesizer has unison oscillators, a compressor and an equaliser (Sointu, README).

A reading, in the order of effect for the work:

1. Loudness of each note (an accent, a velocity). Without it every note of a track is equally loud.
2. More than one voice in an instrument: a detuned pair, a tone over noise.
3. Sends: an echo and a reverberator for the music, and a limiter on its sum.
4. Small seeded changes of timing and loudness, and swing.
5. Filters that move with an envelope, and a high-pass for hats.

The proposal of #939 has none of the five, except a low-pass that slides.

### 3.6 The proposal of #939 against this

| Point of REQ-AUDIO-015 to 020 | Finding | Advice |
|---|---|---|
| **At most five tracks**, each one voice at a time, each instrument one `.vsound` voice | It cannot hold the music the repository already has. The platformer's level song (`make_sounds.py`) plays a lead, two-note chords, a bass, a kick, a snare of two voices and a hat: seven lines, eight voices. Its title song has an echo on the lead. #942 asks for both as `.vmusic`. The first trackers' four channels had per-row effects that `.vmusic` lacks (3.1). On cost, the repository's own figures give 0.5 to 2.4 ms a second for one voice alone (ADR-0118), so 16 tracks of the dearest voice would be about 4 % of one core: an estimate, to be measured | Replace the cap by a budget of voices per piece, set from the measurement (16 proposed). Allow several notes in one step. Allow an instrument of up to four layered voices |
| **One voice slot per piece**, protected as music | Sound. A piece is one mix; a note that the limit drops would change the arrangement. But the limit then no longer bounds the cost, so the piece needs its own budget (above) | Keep. Drop criterion 6 of REQ-AUDIO-016 as written: 32 pieces at once is not a case a game has. Measure one piece at its budget beside 31 effects, and two pieces during a change of music |
| **Layer gain reaches its target in 19 to 21 ms**, on the piece's own timeline | 20 ms keeps a change free of clicks; it is not a musical fade. The field changes layers over beats and at chosen moments (Land and McConnell 1994; Plut and Pasquier 2020) | Keep 20 ms as the shortest and the default. Add a fade length that the game gives, and a start "at the next step, beat or bar" |
| Tempo from the next step, transposition of new notes, position read back | Matches the patent's controls and the survey's "performance" changes | Keep |
| **No change of section.** The order of patterns is fixed in the file | One of the two standard arrangement techniques (3.2) is missing | Add one requirement: the game asks for a named section, and the piece goes there at the next bar or at the end of the pattern, through an optional transition pattern |
| One note, hold, end or hit per step; no loudness per note | Below the first trackers' format | Add an accent or a level per step |
| Dry sum of the tracks | See 3.5 | An echo and a reverberator as sends, with the work that follows ADR-0141 |
| Generated ahead of time? | Rendering a piece ahead loses tempo, layers and transposition (ADR-0118, option B). The cost estimate above does not ask for it | No, unless the measurement shows a piece at its budget above 10 % of a block |

## 4. Where the field is going, 2027 to 2030

### Evidence

- **Generators for making content get fast and small**, but stay far from a voice: seconds per
  sound and gigabytes on a phone in 2025 (Novack and others 2025); real time only on a data-centre
  GPU for music (Lyria Team 2025).
- **Controls of generators move towards what a game knows**: event times, loudness and brightness
  curves (Chung and others 2024; García and others 2024).
- **Synthesizers with learned or fitted controls spread** from instruments to effects, impacts,
  drums and reverberators (Hayes and others 2023; Barahona-Ríos and Collins 2023; Diaz and others
  2022; Dal Santo and others 2025; Ibnyahya and Reiss 2025, abstract).
- **Tools join retrieval of recordings, computed models and guidance on parameters** in one place
  (Garcia and others 2026).
- **Evaluation becomes formal**: listening tests with references, and distances between
  distributions (Choi and others 2023).
- **In game music, rules still ship and learned composers still do not** (Luo and Reiss 2025).

### A reading

- By 2030 a one-shot sound of any kind will be cheap to generate while making a game. What stays
  worth computing at run time is what follows the state of the game without a break: contacts,
  steps, weather, flows, and music that changes with play. That is the engine's chosen ground.
- The likely form of "premium" for such sounds is the engine's kind of model with numbers fitted
  to recordings, and later a small network that sets those numbers a few hundred times a second.
  Learned waveforms for each voice are unlikely on a CPU beside a game before 2030: the figures
  found are one to two orders of magnitude above the engine's hit, and nothing that was read
  promises the same samples on every machine.
- For music, generation ahead of time followed by arrangement at run time is the pattern that has
  worked. A format with sections, layers and seeded variation can take generated patterns later
  without a change.

### Which of today's choices are dead ends

A reading; each names the evidence it leans on.

| Choice today | Why it does not last | Leans on |
|---|---|---|
| Numbers of the models set by hand and judged by ear and by pictures, with no reference recording | The field fits them to recordings and tests against recordings. Both of the maintainer's verdicts on the hand-tuned sounds stop short of professional quality | 2.1, 2.6, 2.8; the maintainer's two verdicts |
| Every voice straight into one mixer, with no bus and no sends | No reverberator, equaliser or limiter can be placed. In the one test found, such effects raised three of five computed sounds by about ten points of 100 | 2.4 (Garcia and others 2026); ADR-0141 |
| One call a sample through the library's path for every voice | The path costs as much as the model for short sounds, hides the loop from vector instructions, and has no place for a bus. A mixer that works on blocks is where this goes | Section 1; threshold T2 of the plan |
| A `.vsound` of one voice, and `.vmusic` instruments of one voice | A snare, a hit with a body, a detuned lead all need two or more | 2.3 (five elements), 3.5, the platformer's own script |
| A cap of five tracks | See 3.6 | 3.1, 3.6 |
| A new hand-written model for each family, each with its own fields | Fitted numbers need a common description: an excitation, a resonator bank, noise bands, an envelope. Several of today's models are already that underneath | 2.1 to 2.6. This one is the least certain |
| The limit on voices counts every kind as one | A stream costs about twelve pick-ups | Section 1 |

Not dead ends: the resonator bank, the bubble, descriptions in text files, seeds, the same samples
on every machine, computing on the device thread, and steps computed whole on the game thread.

## 5. Verdict

### #910, the sounds of the demo

**Build, in this order.**

1. **Run the accepted measurement plan** on both machines. It sets the limits that the demo's
   scenes must respect.
2. **What the demo needs from the engine whatever the source of a sound**: a game that sets the
   priority, group, volume and distances of hits and steps; the fade of a forced stop
   (REQ-DEMO-007, criterion 5); both are listed as missing in the audio guide.
3. **Steps on hard and soft floors.** The demo's surface key has cobbles, sandstone, tile, boards,
   metal and upholstery. The engine has gravel, snow, grass and boards. Build one model of a shoe
   on a hard floor from the parts that the listening test rated highest (2.3): the modal impact of
   the floor, a noisy impact, and bands of noise for the scuff. Add a soft surface for hits and
   steps.
4. **Clicks of mechanisms** (plate, lever, latch, lamp) as small hits of the modal bank and as
   `.vsound` files of more than one voice, with a high-pass and a band-pass. The menu cues are
   `.vsound` files.
5. **Sustained contact**: a door, the gate, a box that is dragged (2.2).
6. **The place**: a shared reverberator, after the revised model that ADR-0141 asks for. The
   Archive indoors and the Courtyard outdoors differ mostly by it.
7. **Fit and compare.** For each cue, fetch a credited recording (it is the fallback anyway). Fit
   the model's numbers to it with a tool, offline. Then a blind comparison, recording against
   model. The model ships where it holds.

**Recordings, for this delivery:** birds, the motor of the moving platform, the handling sounds of
picking up and throwing, and any cue whose model loses the comparison. ADR-0124 already leaves
animals and machines to recordings.

**Do not build:** learned synthesis at run time; sounds rendered ahead into banks to save
processor time (nothing in the repository's figures asks for it; steps are already whole); a
reverberator for each voice (ADR-0141 measured it as the dearest by far).

**Question for the maintainer.** Shall the engine get the two missing contact families now (steps
on hard and soft floors, and sustained contact for doors, the gate and dragging), as their own
issues before the demo's requirements are revised, while birds, the platform's motor and handling
sounds are recordings in this delivery?

**Advised answer: yes.** Both reuse the resonator bank, so their cost is known in kind. Contact
sounds are the most treated class in the review of 2.1. Without them the demo's steps and doors
would be recordings, and the demo would test little of what the engine computes.

### #939, music in patterns

**Build, in this order.**

1. **Measure the music voices** with the plan: one piece of 1 to 32 tracks, beside effects.
2. **Revise REQ-AUDIO-015, 016 and 018 before G2** as in 3.6: a budget of voices per piece from
   the measurement in place of five tracks; several notes in a step; instruments of up to four
   layered voices; a level per step; a fade length and a start at the next step, beat or bar.
   Add a requirement for a change of section at a bar.
3. **The sequencer**: REQ-AUDIO-015 to 017 and 020 as revised.
4. **Layers, transposition and sections.**
5. **The platformer's two songs as `.vmusic`** (#942) as the acceptance case: if they cannot be
   written, the format is not done.
6. **Sends for the music** (an echo, the reverberator), and seeded changes of timing and loudness.
7. Later, and only when asked: patterns chosen by rule and by a seed (alternatives, fills,
   probabilities per step).

**Do not build:** a learned composer at run time; a reader of standard MIDI files with a set of
instruments (ADR-0118 already set it aside); music rendered ahead of time by default.

**Question for the maintainer.** Shall the cap of five single-voice tracks be replaced by a budget
of voices for each piece, set from the measurement (16 proposed), with several notes in a step and
instruments of up to four layered voices?

**Advised answer: yes.** The repository's own platformer music needs seven lines and eight voices.
The estimate from the repository's figures puts 16 voices near 4 % of one core. The measurement
settles the number.

## 6. Measurement plan

**Nothing below has run.** The maintainer accepts or changes this plan first. Every threshold is
stated here, before the run, and is not changed after it.

### 6.1 What is measured

| Id | Quantity | How it is defined |
|---|---|---|
| Q1 | **Time of each block** | The time of the device thread's work for one block of B frames: one pull of the whole mix into a buffer made before the run. Kept for every block. Reported as median, 99th percentile, 99.9th percentile and **the worst block**, in milliseconds and as a share of the block's length |
| Q2 | **Cost of one voice** | (Median block with N voices − median block of the empty mixer) / N, as µs per voice and second of sound, at N = 1, 8 and 32, so that a cost that does not grow in a straight line shows |
| Q3 | **Voices that fit** | For each kind, the largest N whose worst block over all runs stays within 25 % of the block's length (N25), and within 50 % (N50). Found by doubling, then halving the gap, from 1 to 256 |
| Q4 | **Work on the game thread** | The time to compute one step, to make the modes of one hit, and to estimate the strength of one splash: median and worst over 320 of each |
| Q5 | **Music** | Q1 to Q3 for one piece of T tracks, T = 1, 5, 8, 16 and 32, for each instrument fixture, with notes held and with a hit on every step at 16 steps a second; then one piece at T = 16 beside 31 metal hits, and two such pieces at once |
| Q6 | **Tails** | Q1 for 5 s after every source has stopped or been set to zero, against the median before the stop. ADR-0124 measured a hit made many times slower by numbers near zero; ADR-0141 found buffers 12 times slower where such numbers were in the state |
| Q7 | **The same samples** | A checksum of the output of every run. Equal within a cell, or the cell is not valid. Equal between the two machines, or REQ-AUDIO-009 has a fault that this plan reports and does not study |

The 25 % share is the quarter that REQ-AUDIO-016 proposed. The device thread also decodes streamed
files and waits for the system's scheduler, and ADR-0122 saw gaps under load with silence alone.

### 6.2 Workloads

Every kind that `processor_time_of_a_voice_on_the_device_thread` measures today, with the same
fixtures and seeds, and what is missing from it:

| Group | Kinds |
|---|---|
| Control | The empty mixer; a WAV voice |
| `.vsound` | Pick-up; jump; the dearest description of `tests/computed_sounds.rs` ("square, everything") |
| Hits | Wood, metal, stone, glass, water. Each twice: started again and again, as today; and **all N started in the same block**, which is the burst that the limit exists for |
| Steps | Gravel, snow, grass, wood on the device thread; Q4 on the game thread |
| Rain | 70, 300, 1,000, 2,200, 5,000 and 10,000 drops a second |
| Wind | 5 and 20 m/s, gustiness 0 and 1 |
| Water and fire | Drips at 10 a second; stream at full flow; pour at full flow and fill; fire at full size |
| Music (Q5) | Four instrument fixtures: a triangle bass; a square lead with vibrato and a filter that slides; a noise hat; a kick with a slide |
| Scenes | "Courtyard": one piece of 16 tracks, one wind, four steps a second, and a burst of 20 wood hits every second, at `max_voices` 32. "Worst allowed": 32 voices of the kind with the lowest N50 |

### 6.3 Machines, rates, blocks, builds

| | Linux | Mac |
|---|---|---|
| Machine | x86-64, Intel Core i7-9700K, 8 cores, 15 GB, RTX 2080 SUPER (not used) | arm64, Apple M5, 10 cores, 32 GB |
| Rate of its sound device (ADR-0122) | 48 kHz | 44.1 kHz |

- **Primary cell:** 48 kHz, blocks of 512 frames (10.67 ms), release profile of the workspace
  (`opt-level = 3`, `lto = true`, one codegen unit), offline output, on both machines. Every
  workload.
- **Spot cells**, for eight workloads (empty, WAV, jump, metal hits in a burst, rain 2,200, wind
  5 m/s with gusts, stream, a piece of 16 tracks) and the two scenes:
  - 44.1 kHz at 512 frames (11.61 ms): the Mac's device rate.
  - 48 kHz at 128, 256 and 1,024 frames: 256 because the Mac showed no gap there, 1,024 because it
    is the default on Windows.
  - The dev profile (`opt-level = 1`) at the primary rate and block: ADR-0118 says that a game in
    a dev build computes its sounds.

### 6.4 Runs

- **A run** builds its voices from fixed seeds, pulls 2 s of sound that are not timed, then times
  1,875 blocks (20 s of sound at 512 frames).
- **A cell** is five runs in one process: 9,375 timed blocks. The worst block is the worst of them.
- **A session** is the whole matrix once. Three sessions on each machine, as separate processes,
  at least ten minutes apart.
- **Valid** means: every run of the cell has the same checksum, and the medians of its five runs
  lie within 10 % of each other. A cell that is not valid is run once more. If it fails again it
  is reported as noisy, with its numbers, and no limit is taken from it.
- **Stage B, on the device**, after the offline results: the three heaviest workloads that passed
  and both scenes play for 60 s through the real device with the master volume at 0, idle and
  loaded as ADR-0122 loaded the machine (8 busy threads and a release build with 4 jobs). Gaps and
  underruns are counted as `tests/latency.rs` counts them. Stage B needs a sound device and a
  second acceptance of its harness; it decides nothing that stage A already rules out.

### 6.5 How the machine is kept quiet

Other sessions build on both machines. A mean hides that; a worst block does not.

- **A quiet window** is agreed with the coordinator before each session: no other session builds
  or tests on that machine while it runs. The test binary is built before the window
  (`cargo test -p vibe-audio --release --lib --no-run -j 4`).
- **Before a session**, by the rule of the machine: `free -h` and `df -h /tmp`. A session does not
  start with a 1-minute load average above 0.5 (`uptime`), and records it again at its end. A
  session whose end load is above 1.0 is run again.
- **Linux:** the process is pinned to one core (`taskset -c 3`). The governor is recorded
  (`cat /sys/devices/system/cpu/cpu3/cpufreq/scaling_governor`). ADR-0141 measured under
  `powersave`; this plan asks the maintainer to set `performance` for the window, and otherwise
  records `powersave` and says so beside every number.
- **Mac:** on mains power, Low Power Mode off (`pmset -g`), no other application in front, the
  thermal state recorded (`pmset -g therm`). A process cannot be pinned to a core there, so a run
  may land on an efficiency core. The plan does not correct for that: it reports the worst.
- **Stage A plays no sound** and opens no device.

### 6.6 What is recorded

For every session: the commit, `rustc -V`, the profile, the machine and its system version, the
processor's name, the governor or power state, the load averages before and after, the date, the
rate, the block size and the seeds.

For every run: the kind, N, the checksum and **every block time**. The summary tables and a
histogram of each cell go to one folder for each machine under `devlog/measurements/`, named as
the folders there are, with a README. The raw block times (several million rows) stay out of the
repository. They are kept with the study's evidence and named by their SHA-256 in that README, as
ADR-0141 names its logs.

### 6.7 Which decision each number feeds

| Decision | Numbers | Today |
|---|---|---|
| `DEFAULT_MAX_VOICES` | N25 and N50 of every kind, both machines; the scenes | 32, chosen from means on one machine |
| Whether a dear kind counts as more than one voice, or gets a quality setting (fewer bubbles, drops or modes) | Q2 and Q3 of stream, pour, wind, rain and metal | Every kind counts as one |
| The budget of voices of a piece, in place of the five-track cap; whether a piece stays one slot | Q5 | Five tracks, proposed |
| Whether anything is computed ahead of time | Q2 at N = 1; Q4; Q5 | Steps only (ADR-0162) |
| `DEFAULT_DEVICE_BUFFER` on each system | The spot cells at 256 and 1,024 frames; stage B | 512 on Linux and macOS |
| What a reverberator of the place may cost | The share left by the scenes at their worst block | Not decided (ADR-0141) |
| Whether a dev build needs its own setting for this crate | The dev spot cells | None |
| Whether limits are one number or one for each system | Mac against Linux | One number |
| Whether steps of many characters are spread over frames | Q4 on both machines | Not spread (ADR-0162) |

### 6.8 What result would change the design

| Id | If | Then |
|---|---|---|
| T1 | The worst block of 32 voices of a kind is above 50 % of the block on either machine | That kind does not count as one voice: it gets a weight in the limit, or a lower density as a setting. The means already put stream (95 %), pour (86 %), wind (81 %) and the heaviest rain (80 %) there |
| T2 | A WAV voice costs half or more of what a `.vsound` voice costs | The library's path is the first thing to change, before any model: a mixer on blocks. The present means (1.7 to 1.9 ms against 2.1 to 2.6 ms) say this will trigger |
| T3 | One piece of 16 tracks of the dearest instrument has its worst block within 5 % of the block on the slower machine | The cap of five has no ground in cost: the budget is 16 voices. Otherwise the budget is the largest of 5, 8 and 12 that stays within 5 %. Above 10 % at five tracks, tracks count in `max_voices` |
| T4 | In a steady workload the worst block is more than 3 times the median | No limit is derived from that kind until the cause is found (an allocation, a lock, numbers near zero). `AudioOutput::render` allocates on each call today |
| T5 | A block of the tail (Q6) is above twice the median before the stop | Numbers near zero are handled in the voices before any limit is set, and the Mac is measured for it apart |
| T6 | The cost of a voice differs by more than a factor of 2 between the machines | Limits become constants for each system, as the device buffer is |
| T7 | The dev profile costs more than twice the release profile for a kind | A proposal to build this crate optimised in dev builds, under its own issue (the root `Cargo.toml` is a shared file) |
| T8 | One voice of a kind is above 5 % of a block, or one piece at its budget above 10 % | That kind is a candidate for computing ahead of time; otherwise nothing is. No single voice is above 3 % in the present means |
| T9 | At 256 frames both scenes keep their worst block within 25 % on the Mac, and stage B has no gap | A proposal to ask for 256 frames on macOS |

### 6.9 What exists and what has to be written

**Exists** (rows of [the record of ignored tests](../testing/ignored-tests.md), run unchanged three
times on each machine as step 0, so that the new numbers can be tied to the published ones):

```text
cargo test -p vibe-audio --release --lib processor_time_of_a_voice_on_the_device_thread -- --ignored --nocapture --test-threads 1
cargo test -p vibe-audio --release --lib processor_time_of_computing_a_step_on_the_game_thread -- --ignored --nocapture --test-threads 1
cargo test -p vibe-audio --release --test computed_sounds processor_time_of_computed_voices -- --ignored --nocapture --test-threads 1
cargo test -p vibe-audio --release --test impacts processor_time_of_an_impact -- --ignored --nocapture --test-threads 1
cargo test -p vibe-audio --test latency latency_of_each_device_buffer -- --ignored --nocapture
```

The last one needs a sound device and belongs to stage B; `VIBE_AUDIO_LOAD=8` adds its load.

What these do not give: `cost.rs` times 187 blocks as one span and prints a median of five spans.
It keeps no block time, starts hits one after another, has no stone or glass, no music, no tail,
no count of voices that fit, one rate and one block size. `AudioOutput::render` allocates a vector
and takes a lock on every call, so its own cost is in every block.

**To be written**, all test-only, in `cost.rs` split into a folder to stay under the file limit;
no public API:

1. A pull of the offline mix into a buffer made before the run, private to the crate.
2. A timer around each block, the statistics of 6.1, and a writer of one row per block to
   `target/audio-cost/`.
3. The rate, the block size, the kinds and N from the environment, so that one binary runs every
   cell.
4. The missing kinds: stone and glass, the dearest `.vsound`, hits in a burst, the two scenes.
5. The search for N25 and N50.
6. **A sequencer fixture for Q5**: T computed voices summed in one source of the group `Music`,
   retriggered on a grid, with the four instruments. It measures the cost of the proposal before
   the proposal is built. It is not the sequencer of #939 and is removed when that one exists.
7. The tail of Q6 and the checksum of Q7.
8. For stage B only: a run on the device that plays the engine's voices and counts gaps.

Each new ignored test gets its row in the record of ignored tests in the same pull request.

The harness is one pull request, reviewed before any run, as the patch of ADR-0141 was. The runs
and their record are a second one. Listening is not part of this plan: the blind comparison of
section 5 needs a plan of its own.

## 7. Sources

Only sources opened in this session are cited. "Read" says how much.

### Read

| Source | Read |
|---|---|
| Menexopoulos, Pestana, Reiss: *The State of the Art in Procedural Audio*, Journal of the Audio Engineering Society 71(12), 2023. [Companion page](https://dmenex.github.io/proceduralaudioreview) | The abstract, tables 1 and 2 and the figure captions, from the companion page. The article's text could not be fetched |
| Comunità, Phan, Reiss: *Neural Synthesis of Footsteps Sound Effects with Generative Adversarial Networks*, preprint 2021. [arXiv:2110.09605](https://arxiv.org/abs/2110.09605) | The abstract, the data and the listening test with its results (section 4.1) |
| Garcia, Bhattacharjee, Mason-Williams, Mason-Williams, Benetos, Reiss: *Quality Audio Prototyping: a prototype system for unified sound retrieval and procedural generation*, DAFx 2026. [arXiv:2606.00629](https://arxiv.org/abs/2606.00629) | The abstract, the list of the six models, the listening test with table 3, and the discussion of its results |
| Barahona-Ríos, Collins: *NoiseBandNet: Controllable Time-Varying Neural Synthesis of Sound Effects Using Filterbanks*, preprint 2023. [arXiv:2307.08007](https://arxiv.org/abs/2307.08007) | The abstract, the training and inference figures, the discussion |
| Hayes, Shier, Fazekas, McPherson, Saitis: *A Review of Differentiable Digital Signal Processing for Music & Speech Synthesis*, preprint 2023, for Frontiers in Signal Processing. [arXiv:2308.15422](https://arxiv.org/abs/2308.15422) | The abstract, section 2.1.4 on sound matching and the discussion (section 5) |
| Liu, Manocha: *Sound Synthesis, Propagation, and Rendering: A Survey*, preprint 2020. [arXiv:2011.05538](https://arxiv.org/abs/2011.05538) | The parts on granular synthesis, fire and liquids, and the conclusion |
| Caillon, Esling: *RAVE: A variational autoencoder for fast and high-quality neural audio synthesis*, preprint 2021. [arXiv:2111.05011](https://arxiv.org/abs/2111.05011) | The abstract and section 5.2 on synthesis speed, with its table |
| Défossez, Copet, Synnaeve, Adi: *High Fidelity Neural Audio Compression*, preprint 2022. [arXiv:2210.13438](https://arxiv.org/abs/2210.13438) | The abstract, section 4.6 and table 5 |
| Novack and ten others: *Fast Text-to-Audio Generation with Adversarial Post-Training*, preprint 2025. [arXiv:2505.08175](https://arxiv.org/abs/2505.08175) | The abstract and section 3.7 on devices |
| Lyria Team and others: *Live Music Models*, preprint 2025. [arXiv:2508.04651](https://arxiv.org/abs/2508.04651) | The abstract and the parts on the model's size and its speed |
| Choi and seven others: *Foley Sound Synthesis at the DCASE 2023 Challenge*, technical report 2023. [arXiv:2304.12521](https://arxiv.org/abs/2304.12521) | The abstract and the sections on the task and its evaluation |
| Dal Santo, Prawda, Schlecht, Välimäki: *Optimizing tiny colorless feedback delay networks*, EURASIP Journal on Audio, Speech, and Music Processing, 2025. [arXiv:2402.11216](https://arxiv.org/abs/2402.11216) | The abstract, the introduction and the background on delay networks |
| Plut: *Application and evaluation of affective adaptive generative music for video games*, PhD thesis, Simon Fraser University, 2022. [PDF](https://summit.sfu.ca/_flysystem/fedora/2022-11/etd21917.pdf). Its chapter 2 is, by its own heading, Plut, Pasquier: *Generative music in video games: State of the art, challenges, and prospects*, Entertainment Computing 33, 2020 | Sections 2.2, 2.4 and 2.9, and section 6.5 |
| Luo, Reiss: *Procedural Music Generation Systems in Games*, AES International Conference on Artificial Intelligence and Machine Learning for Audio, 2025. [arXiv:2512.12834](https://arxiv.org/abs/2512.12834) | The abstract, section 6 on challenges and the conclusion |
| Hutchings, McCormack: *Adaptive Music Composition for Games*, IEEE Transactions on Games, 2019. [arXiv:1907.01154](https://arxiv.org/abs/1907.01154) | The abstract and the background |
| Land, McConnell: *Method and apparatus for dynamically composing music and sound effects using a computer entertainment system*, US patent 5,315,057, 1994. [Text](https://patents.google.com/patent/US5315057A/en) | The abstract and the passages on decision points, jumps, parts and deferred commands |
| Hamre, Lin, Kennett, Cox, Hanning, Midtskogen, Espie, Meyer: *Noisetracker/Soundtracker/Protracker Module Format*, 4th revision, undated. [Text](https://www.aes.id.au/modformat.html) | The whole text |
| Sointu, a synthesizer for small programs: README of the project. [Repository](https://github.com/vsariola/sointu) | The summary and the list of features |
| Fournel: *Future Technologies for Game Sound Design*, slides, CEDEC 2010. [PDF](https://cedec.cesa.or.jp/2010/archive/files/C10_P0051/C10_P0051.pdf) | The text of the slides |
| Shepardson, Armitage, Magnusson: *Notochord: a Flexible Probabilistic Model for Real-Time MIDI Performance*, AI Music Creativity 2022. [arXiv:2403.12000](https://arxiv.org/abs/2403.12000) | The abstract; the text was searched for the hardware of its latency figure |

### Read: the abstract only

Each is used only for what its abstract states.

| Source |
|---|
| Engel, Hantrakul, Gu, Roberts: *DDSP: Differentiable Digital Signal Processing*, preprint 2020. [arXiv:2001.04643](https://arxiv.org/abs/2001.04643) |
| Jin, Li, Wang, Manocha: *NeuralSound: Learning-based Modal Sound Synthesis With Acoustic Transfer*, preprint 2021, revised 2022. [arXiv:2108.07425](https://arxiv.org/abs/2108.07425) |
| Diaz, Hayes, Saitis, Fazekas, Sandler: *Rigid-Body Sound Synthesis with Differentiable Modal Resonators*, preprint 2022. [arXiv:2210.15306](https://arxiv.org/abs/2210.15306) |
| Diaz, Saitis, Sandler: *Interactive Neural Resonators*, preprint 2023. [arXiv:2305.14867](https://arxiv.org/abs/2305.14867) |
| Clarke, Gao, Wang, Rau, Xu, Wang, James, Wu: *RealImpact: A Dataset of Impact Sound Fields for Real Objects*, CVPR 2023. [arXiv:2306.09944](https://arxiv.org/abs/2306.09944) |
| Agarwal, Cusimano, Traer, McDermott: *Object-based synthesis of scraping and rolling sounds based on non-linear physical constraints*, Proceedings of DAFx2020 (Vienna, 2021). [arXiv:2112.08984](https://arxiv.org/abs/2112.08984) |
| Liu, Jin, Gunawan: *DDSP-SFX: Acoustically-guided sound effects generation with differentiable digital signal processing*, preprint 2023. [arXiv:2309.08060](https://arxiv.org/abs/2309.08060) |
| Caspe, McPherson, Sandler: *DDX7: Differentiable FM Synthesis of Musical Instrument Sounds*, ISMIR 2022. [arXiv:2208.06169](https://arxiv.org/abs/2208.06169) |
| Shan, Hantrakul, Chen, Avent, Trevelyan: *Differentiable Wavetable Synthesis*, ICASSP 2022. [arXiv:2111.10003](https://arxiv.org/abs/2111.10003) |
| Shier, Caspe, Robertson, Sandler, Saitis, McPherson: *Differentiable Modelling of Percussive Audio with Transient and Spectral Synthesis*, Forum Acusticum 2023. [arXiv:2309.06649](https://arxiv.org/abs/2309.06649) |
| Han, Lostanlen, Lagrange: *Perceptual-Neural-Physical Sound Matching*, preprint 2023. [arXiv:2301.02886](https://arxiv.org/abs/2301.02886) |
| Bitton, Esling, Harada: *Neural Granular Sound Synthesis*, ICMC 2021. [arXiv:2008.01393](https://arxiv.org/abs/2008.01393) |
| Kilgour, Zuluaga, Roblek, Sharifi: *Fréchet Audio Distance: A Metric for Evaluating Music Enhancement Algorithms*, preprint 2018. [arXiv:1812.08466](https://arxiv.org/abs/1812.08466) |
| Chung, Lee, Nam: *T-Foley: A Controllable Waveform-Domain Diffusion Model for Temporal-Event-Guided Foley Sound Synthesis*, preprint 2024. [arXiv:2401.09294](https://arxiv.org/abs/2401.09294) |
| García, Nieto, Salamon, Pardo, Seetharaman: *Sketch2Sound: Controllable Audio Generation via Time-Varying Signals and Sonic Imitations*, preprint 2024. [arXiv:2412.08550](https://arxiv.org/abs/2412.08550) |
| Ibnyahya, Reiss: *Differentiable Attenuation Filters for Feedback Delay Networks*, preprint 2025. [arXiv:2511.20380](https://arxiv.org/abs/2511.20380) |
| Huang and nine others: *Music Transformer*, preprint 2018. [arXiv:1809.04281](https://arxiv.org/abs/1809.04281) |
| Thickstun, Hall, Donahue, Liang: *Anticipatory Music Transformer*, preprint 2023, accepted by Transactions on Machine Learning Research. [arXiv:2306.08620](https://arxiv.org/abs/2306.08620) |
| Ens, Pasquier: *MMM: Exploring Conditional Multi-Track Music Generation with the Transformer*, preprint 2020. [arXiv:2008.06048](https://arxiv.org/abs/2008.06048) |
| Le, Bigo, Keller, Herremans: *Natural Language Processing Methods for Symbolic Music Generation and Information Retrieval: a Survey*, ACM Computing Surveys 57(7), 2025. [arXiv:2402.17467](https://arxiv.org/abs/2402.17467) |
| Luo, Guo, Shi, Reiss: *How Close to the Theme? Similarity-Label Conditioning for Game Music Generation*, preprint 2026. [arXiv:2611.01047](https://arxiv.org/abs/2611.01047) |
| Santos, Baffa, Briot, Feijó, Furtado: *An adaptive music generation architecture for games based on the deep learning Transformer model*, preprint 2022. [arXiv:2207.01698](https://arxiv.org/abs/2207.01698) |
| Ferreira, Lelis, Whitehead: *Computer-Generated Music for Tabletop Role-Playing Games*, AIIDE 2020. [arXiv:2008.07009](https://arxiv.org/abs/2008.07009) |
| Gillick, Roberts, Engel, Eck, Bamman: *Learning to Groove with Inverse Sequence Transformations*, ICML 2019. [arXiv:1905.06118](https://arxiv.org/abs/1905.06118) |
| Steinmetz, Pons, Pascual, Serrà: *Automatic multitrack mixing with a differentiable mixing console of neural audio effects*, preprint 2020. [arXiv:2010.10291](https://arxiv.org/abs/2010.10291) |
| Heikkilä: *Discovering novel computer music techniques by exploring the space of short computer programs*, preprint 2011. [arXiv:1112.1368](https://arxiv.org/abs/1112.1368) |

The abstracts of five more were opened and are not used above: Zeghidour and others 2021 (a neural
codec), Kumar and others 2023 (a neural codec), Evans and others 2024 (a text-to-audio model),
Kreuk and others 2022 (a text-to-audio model), Copet and others 2023 (a text-to-music model).

### Not read

Not opened, or the fetch failed. Nothing above describes their content, except where a source
that was read describes it, and then that source is the one cited.

| Source | What was expected from it |
|---|---|
| Moffat, Reiss: *Perceptual Evaluation of Synthesized Sound Effects*, ACM Transactions on Applied Perception 15(2), 2018 | Ratings of several synthesis methods against recordings over several classes of sound. The publisher and two repositories refused the fetch |
| The text of Menexopoulos and others 2023 | Its judgement of quality and its part on neural synthesis. Two addresses refused the fetch |
| The journal version of Plut and Pasquier 2020 | Read as the thesis chapter instead |
| Traer, Cusimano, McDermott: *A perceptually inspired generative model of rigid-body contact sounds*, DAFx 2019 | Impact sounds from statistics of measured objects. The archive did not answer |
| Schlecht, Habets: *Accurate reverberation time control in feedback delay networks*, DAFx 2017; Prawda, Schlecht, Välimäki: *Improved reverberation time control for feedback delay networks*, DAFx 2019 | Why a delay network decays faster or slower than it is set, which is what ADR-0141 measured. The archive did not answer |
| Liu, Cheng, Tong: *Physically-based statistical simulation of rain sound*, ACM Transactions on Graphics (SIGGRAPH) 2019 | A statistical model of rain on different surfaces |
| Selfridge, Moffat, Avital, Reiss: *Creating Real-Time Aeroacoustic Sound Effects Using Physically Informed Models*, Journal of the Audio Engineering Society, 2018 | Wind and tones of air from physical laws, in real time |
| Jin and others: *Deep-Modal*, ACM Multimedia 2020; Wang, James: *KleinPAT*, SIGGRAPH 2019; Clarke and others: *DiffImpact*, CoRL 2021 | Modes from shape by a network; fast precomputation of radiation; modal parameters fitted to recordings |
| Masuda, Saito: *Synthesizer Sound Matching with Differentiable DSP*, ISMIR 2021 | Fitting a subtractive synthesizer with an audio loss. Known here only through Hayes and others 2023 |
| Collins: *Game Sound*, MIT Press 2008; Sweet: *Writing Interactive Music for Video Games*, 2014 | The practice of adaptive music in games |
| Talks at game developers' conferences on computed sound and generated music (2010 to 2017) | Costs and practice in shipped games. They are videos; only the 2010 slides above were read |
| Any source on physical models of instruments (strings, pipes) | A small synthesizer of that kind and its cost |
| ITU-R BS.1534 | The method of the listening tests cited above |
| The sources that ADR-0118 and ADR-0124 cite for the engine's own models (van den Doel, Kry and Pai 2001; van den Doel 2005; Cook 1997 and 2002; Farnell 2010; Välimäki and Huovilainen 2007; Zavalishin 2012) | Not opened in this session. This document refers to them only through those records |

## 8. Limits of this study

- **Nothing was listened to and nothing was measured.** Every cost of the engine is quoted from
  the repository's records, which are means on one machine with other work running.
- **About half of the sources were read as abstracts only**, and three central ones (the 2018
  listening test, the text of the 2023 review, the 2019 rain model) were not read at all.
- **The comparison of costs in 2.7 crosses different processors and years.** It supports an order
  of magnitude and no more.
- **Venues.** DAFx, ICASSP, ISMIR, ICMC and AES are covered by at least one source whose own page
  names the venue. The venue of a preprint is given only where its page states it. ACM TOG and
  SIGGRAPH are covered only through the 2020 survey. NIME is not covered. The talks of the
  industry are covered by one set of slides from 2010.
- **The reading in section 4 is a reading.** The table of dead ends rests on a few sources each,
  and its sixth row on the least.
- **The estimate of 4 % of a core for 16 tracks** adds the cost of single voices from ADR-0118. No
  piece has been measured.
