# REQ-AUDIO-026: The surface of the ground that a character stands on chooses the sound of its steps, heard from the character within the limit on sounds

| Field | Value |
|---|---|
| ID | REQ-AUDIO-026 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #979; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 5 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/979#issuecomment-7897066435) |
| Crates | `vibe-engine`, `vibe-audio` |

## Requirement

The engine SHALL play each step of a character (REQ-AUDIO-025) as the steps of the surface of its ground (REQ-AUDIO-024), in 3D and in 2D.
- **The ground.** The ground SHALL be the entity that `CharacterState::ground` names in the fixed step of the step.
- **Silence.** A ground without a `Surface` whose file is loaded and has steps SHALL be silent for that step. The step SHALL still be counted.
- **The voice.** The step SHALL sound through the voice of a computed sound (REQ-AUDIO-011).
- **The place.** It SHALL be placed at the character and heard as a placed sound of the group `Effects`.
- **The limit.** It SHALL obey the limit on sounds (REQ-AUDIO-012) at a priority below the default of a source.

## Rationale

ADR-0124 decides that "the ground's material chooses the model" (its decision, point 5). Its context notes that the ground is an entity, so its collider can carry what it is made of.

What exists, checked on `develop`:
- The controller names the ground in `CharacterState::ground`. It is the entity of the collider under the character (`settle` in `crates/vibe-physics/src/character/movement.rs`).
- A `Surface` names a `.vsurface` file that the engine loads into `Assets<SurfaceSounds>` (`crates/vibe-audio/src/surface.rs`, REQ-AUDIO-010).
- An `AudioSource` has a `priority` (default 0), a `group` (default `Effects`) and `spatial` placement. Its defaults are a rolloff `Inverse` from `min_distance` 1 m to `max_distance` 500 m.
- The output has a limit `AudioSettings::max_voices` and counts its voices in `AudioOutput::voices` (REQ-AUDIO-012).

The choices of this proposal, and why:
- **Silent, not delayed.** A file that is still loading, missing or wrong gives a silent step. The walk goes on, and the next step on a loaded surface sounds at its place in the stride. A step that waited for its file would sound out of time.
- **The ground of the step.** A character that walks from gravel onto a wooden floor changes its sound at the first step on the floor, not at the next landing.
- **At the character.** The controller does not give the point under the foot. The step is placed at the character's position after its fixed step. A listener on the character, as in a game in the first person, hears it from the middle. A listener elsewhere hears where the character walks.
- **A priority below the default.** A crowd of characters can take many voices. At −1, steps use the free voices and give way to every sound that keeps the default priority. This is the priority that REQ-AUDIO-014 gives impacts.

## Acceptance criteria

The setup of REQ-AUDIO-025 applies, with the floor's `Surface` on the floor's collider entity, unless a criterion says otherwise. The tests listen through the offline output, without a sound device, with the `AudioListener` 1.6 m above the floor where the character starts.

1. **The surface of the ground.**
   - On a floor with the shipped gravel, each step of REQ-AUDIO-025 starts one voice. After the silence of its delay, the voice gives the samples that REQ-AUDIO-024 computes for gravel and the step's force, gap and seed.
   - On a floor without a `Surface`, the steps start no voice, and the stride goes on: a walk onto a gravel floor sounds the first step there at its place in the stride.
   - A `Surface` whose file is still loading, missing or wrong, or has no `[steps]` (the shipped stone), starts no voice for that step. The step is not delayed: the next step sounds as it would have.
2. **The ground of each step.**
   - A character walks at 1.4 m/s from a floor of gravel onto one of wood.
   - Each step sounds the surface of the ground named in its own fixed step.
   - A landing sounds the surface that the character lands on.
3. **The place.** The voice of a step is placed at the character's position after its fixed step. It is heard from the `AudioListener` as an `AudioSource` with `spatial`, the default rolloff and distances, in the group `Effects`.
   - A character that walks 4 m to the left of the listener is louder in the left channel.
   - A step beyond 500 m starts no voice.
   - In 2D, the position (x, y) is placed at (x, y, 0).
4. **The timing.**
   - The voice of a step starts in the frame that runs its fixed step. The limit (REQ-AUDIO-012) admits or refuses it in that frame. Its first sample is mixed with the first sample of an `AudioSource` that a system starts in that frame.
   - The first round(delay × 48,000) samples of the voice are silent, and the samples of the step follow. The delay is that of REQ-AUDIO-025. An admitted voice counts in the limit from its first sample, its silence included.
   - With room in the limit for both, both feet of a landing start their voices in the frame of the landing. In the offline output at 48 kHz, the samples of the two steps start, after their silence, the difference of their delays apart, within one sample frame. The start is that of the step's samples, not the first sample that is not zero.
5. **The cadence in the output.**
   - Walking on gravel for 10 s, 20 voices of steps start at 1.4 m/s and 40 at 2.8 m/s.
   - The root mean square of the output is higher at 2.8 m/s than at 1.4 m/s.
6. **A landing from higher is louder.** On gravel, with the seeds of the output 1 to 20, the peak of the output is taken in the 0.4 s from the first sample of the landing's first voice. The median peak of a landing from 2 m is higher than that of a landing from 0.5 m. *Amended at G3 (#979): the seed of the output is a constant that a game cannot set (REQ-AUDIO-025, criterion 8, makes the seed of a step from it). The test varies the seeds of the steps instead, by spawning 1 to 20 entities before the character, which changes the character and so the seed of each step; the 20 landings from each height are compared as written.*
7. **The limit on sounds.**
   - The voices of steps count in `AudioSettings::max_voices`. They have a priority below the default priority of an `AudioSource` (0), by default −1.
   - With `max_voices` 1 and one looped `AudioSource` of the default priority, no step starts, and the source keeps its voice.
   - Twenty characters walk on gravel at 1.4 m/s with `max_voices` 8, while one looped `AudioSource` of the default priority plays. `AudioOutput::voices` never exceeds 8, and the source never loses its voice.
8. **What repeats.** Two runs with the same fixed steps, one at frames of 1/30 s and one at frames of 1/60 s, with the listener still, the output not full and only steps playing:
   - the voices of the steps give the same samples from their first sample on;
   - each starts in the frame that runs its fixed step.
9. **In 2D.** A character of `vibe-physics-2d` that walks on a floor with the shipped gravel starts one voice for each step.

## Verification

Integration tests in `crates/vibe-engine/tests/footsteps.rs`, beside those of REQ-AUDIO-025 (`footsteps/heard.rs` for criteria 1–4, `footsteps/mixed.rs` for criteria 5–9), with the 2D case behind the feature `physics-2d`. They read the steps from the event `Footstep`, the voices of steps that play from `AudioOutput::steps`, and the samples that the offline output mixes ([ADR-0162](../../decisions/ADR-0162-footsteps-computed-on-the-game-thread.md)). Criterion 6 varies the seeds of the steps by entities, as amended at G3. Criterion 8 walks at 0.7 m/s, so that each voice has ended before the next starts and only steps play, one at a time. `a_step_plays_on_when_its_character_is_despawned` checks that a voice of a step plays to its end and is then forgotten when its character and its ground are despawned. Pull requests do not run them: the workflow "Full tests" does (`cargo nextest run --all-features` in `.github/workflows/full-tests.yml`), and alone `cargo test -p vibe-engine --all-features --test footsteps`.

| Criterion | Test |
|---|---|
| 1 | `req_audio_026_the_ground_chooses_the_steps_and_without_a_surface_they_are_silent`, `req_audio_026_a_walk_onto_gravel_sounds_from_its_first_step_there` |
| 2 | `req_audio_026_each_step_sounds_the_ground_of_its_fixed_step` |
| 3 | `req_audio_026_a_step_is_heard_from_the_character` |
| 4 | `req_audio_026_a_step_starts_at_its_delay_in_the_frame_of_its_fixed_step` |
| 5 | `req_audio_026_the_output_follows_the_cadence` |
| 6 | `req_audio_026_a_landing_from_higher_is_louder` |
| 7 | `req_audio_026_steps_give_way_to_the_sounds_of_the_game` |
| 8 | `req_audio_026_the_voices_of_steps_do_not_depend_on_the_frames` |
| 9 | `req_audio_026_a_2d_character_is_heard_on_its_ground` |

The ignored test `req_audio_026_walks_are_written_as_wav_files` writes, for listening, a walk of 10 s at 1.4 m/s and a landing from 1 m on each of the four shipped steps to `target/footsteps/`. It needs no device.

## Notes

- **Left to G3:**
  - the name and the place of the system;
  - how a game changes the priority, the volume and the distances of steps;
  - how tests read the voices of steps.
- **A game that plays its own steps** does not give its character the component of REQ-AUDIO-025.
- **Impacts of the character.** Steps do not come from the contacts of the physics. The controller makes its character's collider see every kind of pair (`CHARACTER_PAIRS` in `movement.rs`). A pair sends a `ContactImpact` when either of its colliders has `impact_events` and the impulse between them first goes above the threshold (REQ-PHYS-032, `crates/vibe-physics/src/events.rs`). A ground that asks for impacts can therefore send them for the character too. This requirement neither needs nor checks that. A game that wants only steps from its character can mark the character as voiced by the game, which silences every pair it is part of (REQ-AUDIO-014, criterion 2).
- **Depends on** REQ-AUDIO-024 and REQ-AUDIO-025. Issue #979 also depends on #977, whose REQ-AUDIO-014 is Accepted. This requirement uses only what is on `develop`: the voice of a computed sound, the limit and `Surface`.
- **The demo's use of steps** is step 8 of ADR-0124 (#982), not this requirement.
