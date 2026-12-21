# ADR-0162: Footsteps computed on the game thread when the limit admits them

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | Issue #979, [REQ-AUDIO-024](../requirements/audio/REQ-AUDIO-024.md), [REQ-AUDIO-025](../requirements/audio/REQ-AUDIO-025.md), [REQ-AUDIO-026](../requirements/audio/REQ-AUDIO-026.md); step 5 of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md). Builds on [ADR-0156](ADR-0156-impacts-heard-from-the-contacts-of-the-physics.md) (a voice without an entity), REQ-AUDIO-011 (a computed sound through the voice of a file), REQ-AUDIO-012 (the limit on sounds) and REQ-CORE-028 (suspension) |

## Context

REQ-AUDIO-024 says how a step sounds on gravel, snow, grass and wood; REQ-AUDIO-025 when a character of the controller takes a step and with what force; REQ-AUDIO-026 which surface sounds and how the step is heard. Their notes leave to this record the names of the table, its models and the component, the name and the place of the systems, how a game changes the priority, volume and distances of steps, and how tests read the steps, their parts and their voices.

ADR-0124, decision 1, computes the models of the world on the thread of the sound device. The models of steps do not stream: each step is a sum of parts (grains, the modes of a board, a thud, a swish) computed whole, from 0.8 to 1.9 ms for one step of about 0.35 s on an Intel Core i7-9700K in release (`processor_time_of_computing_a_step_on_the_game_thread` in `crates/vibe-audio/src/cost.rs`). The device thread has 10.7 ms for each buffer of 512 frames at 48 kHz, and a burst of steps computed there would take a large part of one buffer.

## Decision

1. **A step is computed on the game thread, whole, when the limit admits its voice.** The systems of sound admit the steps of a frame under the limit, then compute the samples of each admitted step (`Computed`, ADR-0118) and give them to its voice. The device thread only mixes them, as it mixes a file: 1,950 to 2,650 µs per voice and second of sound against about 2,000 for a WAV file (`docs/systems/audio.md`, "How many sounds play at once"). A step that the limit does not admit is not computed. This departs from ADR-0124, decision 1, for steps only.
2. **The table and its models.** A `.vsurface` file has an optional table `[steps]` whose `model` is `grains` (gravel, snow, sand), `grass` or `board` (wood), each with its own fields, every field with a default. `SurfaceSounds::steps` holds it as `synth::StepsDescription`, an enum tagged by `model`, in `vibe-audio` (`src/synth/steps/`). The defaults of each model are the numbers of the study (#973); the shipped `snow` changes those of `grains`. `StepsDescription::render(Step { force, gap, seed }, rate)` gives the mono samples of a step. Values out of range are kept to a range before use. Unit tests read the parts of a step (the force, the toe alone, the strikes of the grains) through functions of the crate.
3. **The component.** `Footsteps { stride }`, with `DEFAULT_STRIDE` 0.7 m and `Footsteps::with_stride`. `FootstepsPlugin` in `vibe-engine` (`src/footsteps.rs`, with the gait in `src/footsteps/gait.rs`), part of `DefaultPlugins`. Its systems run in the fixed step after the physics of both dimensions (`PhysicsSystems::Dim3` and `Dim2`): a counter of fixed steps, then the characters of the 3D physics, then those of the 2D physics (feature `physics-2d`). The engine crate holds them because they read the controller and the loaded surfaces.
4. **The gait.** Each fixed step, a character on the ground that does not slide adds the horizontal distance that it moved (its speed times the step) to what it walked, and takes a step each stride; the first comes after half a stride, and the feet alternate. A landing after a fall with a downward speed of at least 1 m/s is two steps in one fixed step. The threshold keeps a character that is placed on the ground, which the controller settles with one fixed step of gravity, from landing.
5. **Seeds.** `step_seed(fixed step, character, index in the step)` mixes them with the seed of the output through the generator of the impacts (ADR-0156, decision 7). `StepDraw::of(seed)` draws the delay, the factor of the force, the gap, the delay of the second foot of a landing and the seed of the model.
6. **The voices.** A step whose ground has a loaded `Surface` with steps gives `vibe-audio` a `StepSound`: the `StepsDescription`, the `Step`, the delay and the point. `StepVoices`, a resource, carries them to the systems of sound, which admit them after the sources and the hits of the frame and open the output for the first step. A voice of a step has no entity, as a hit (ADR-0156, decision 3): it is placed as a spatial `AudioSource::default()` of the group `Effects` at the place of the character, and is not moved after. Its delay is silence before its samples.
7. **The limit.** A voice of a step has the rank `{kept: false, priority: STEP_PRIORITY (−1), level}`; its level is `level_of` its gains times its force. It shares `admit` with sources and hits.
8. **Settings.** In this step, a game does not change the priority, volume or distances of steps; the volume of `Effects` applies. A game that plays its own steps gives its surfaces no `[steps]` and reads the event `Footstep`.
9. **Suspension.** The systems take only active characters, so a suspended character takes no step and its gait waits. A voice of a step that plays has no entity, so it is not held when its character is suspended: it plays to its end, at most 0.6 s.
10. **What tests read.** The event `Footstep` says each step, sounded or not: the character, the fixed step, the foot, whether it lands, the base force, the force, the delay, the gap and the seed. `AudioOutput::steps` gives the steps whose voices play.

## Options not taken

- **Computing steps on the device thread**, as ADR-0124 decided. A step would have to stream its parts one sample at a time, which the models were not written for, or be computed in one callback, where a burst of steps from several characters would take several milliseconds of a buffer of 10.7 ms.
- **A worker thread that computes steps.** The voice would start a frame or more after its fixed step, against REQ-AUDIO-026, criterion 4.
- **A bank of steps computed when a surface loads**, played in turn. It saves the computing of each step, but steps repeat, and the force, the gap and the seed of each step would be lost.
- **An entity for each step**, with an `AudioSource`: the reasons of ADR-0156 for hits hold.
- **Steps from the contacts of the physics.** The controller moves its character without a contact force between the foot and the ground.

## Consequences

- The game thread spends about 1 to 2 ms for each step admitted in a frame. Twenty characters walking at 1.4 m/s take 40 steps a second; with 32 voices most are admitted, so a frame of 1/60 s computes fewer than one step on average, and two or three when feet fall together.
- `REQ-AUDIO-026`, criterion 6, names the seeds of the output 1 to 20; the seed of the output cannot be set. It is amended at G3 to vary the seeds of the steps by entities spawned before the character.
