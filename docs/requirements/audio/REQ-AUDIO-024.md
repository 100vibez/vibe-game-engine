# REQ-AUDIO-024: A step on a surface is computed from its file, a force, a gap from heel to toe and a seed, the same on every machine

| Field | Value |
|---|---|
| ID | REQ-AUDIO-024 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #979; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 5 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/979#issuecomment-7897066435) |
| Crates | `vibe-audio` |

## Requirement

`vibe-audio` SHALL compute the samples of one step on a surface without a sound device, the same on every machine. It SHALL take the description of the steps of the surface, the force of the step, the gap from heel to toe and a seed.

- **The force.** The force of the foot over time SHALL drive the sound: a heel, then the ball of the foot after the gap, then the lift, as `tools/sound-study/steps.py` makes it.
- **Three models.** The description SHALL choose one of the three models of that file:
  - **grains:** short bursts of noise whose rate follows the force and its rise, through a few band-pass resonances, over a low thud of the weight;
  - **grass:** a thud of the soil, a swish of blades and a few dry stems;
  - **a board:** the modes of a floor board under the heel and the toe, a scuff, and sometimes a creak. The force SHALL set the speeds with which the heel and the toe strike the board.
- **The seed.** The seed SHALL draw everything random in a step: the grains, the level of the toe, the tuning of the resonances and the creak.
- **The file.** A table `[steps]` of the `.vsurface` file (REQ-AUDIO-010) SHALL describe the steps of a surface. A surface without one has no steps.

## Rationale

ADR-0124 decides that the engine computes footsteps on granular ground, and on wood and grass, with models (its decision, points 1 and 3). The maintainer kept all four models of the study after listening ("The maintainer's verdict": grass, gravel, wood and snow), where the record had leaned to recordings for wood and grass. The maintainer's answer 4 says the models come first, and recordings for steps and hits later.

`.vsurface` files describe only the impact on `develop`. `SurfaceSounds` has the one field `impact` and refuses any other (`crates/vibe-audio/src/surface.rs`; its tests reject a table `[steps]`). The surfaces shipped in `assets/surfaces/` are glass, metal, stone and wood.

The prototype `steps.py` and the numbers it was heard with:
- **The force.** It comes from Cook, "Modeling Bill's gait", AES 22nd Conference, 2002.
  - The heel rises in 12 ms and falls with a time constant of 70 ms.
  - The ball of the foot rises in 40 ms, as half a cosine, and falls with a time constant of 90 ms. It starts at the gap from heel to toe, at a level between 0.55 and 0.8 of the heel.
  - The step lasts the gap plus 220 ms.
- **Grains.** They follow Cook, "Physically informed sonic modeling", Computer Music Journal 21(3), 1997.
  - Their rate is a mix of the force and of its rise.
  - Their size is drawn from a power law (Pareto 2.2), so a few are much louder than the rest.
  - Each resonance is moved by up to 10 % for each step.
  - Gravel: 2,600 grains a second of 1.2 ms, four resonances from 900 Hz to 8 kHz, a low-pass at 11 kHz and a thud at 140 Hz.
  - Snow: 9,000 a second of 0.6 ms, three resonances from 700 Hz to 3.2 kHz, two low-passes at 3.8 kHz and a thud at 90 Hz.
- **Grass.** A thud at 180 Hz, a swish of noise between 2.5 and 9 kHz that follows the force, and stems: grains at 160 a second through resonances at 2.6 and 5.2 kHz.
- **A board.** The modes of a plate at 88 Hz, under a hard heel and a softer toe. A scuff is noise at 1.8 kHz shaped by the force. A creak comes in 3 of 10 steps: a train of pulses through the board's resonances, whose rate starts between 30 and 45 a second and wanders, never below 20.

In `steps.py` the board's heel and toe strike at speeds drawn without the force (`wood`). Only the quiet scuff follows the force, so the modes of a heavier step on wood are no louder there. Issue #979 asks that the force grows with the speed, so this proposal makes the speeds of the board follow the force.

The study heard eight steps at 110 a minute on each surface ("steps-grass", "steps-gravel", "steps-wood", "steps-snow" in `tools/sound-study/sounds.py`). Sand, which issue #979 names, has no model or numbers in the study and was not heard. A designer can describe it with the grain model and other numbers. No file for sand is shipped by this requirement.

## Acceptance criteria

The tests render each step alone at 48 kHz without a sound device, over its whole length.
- **Nominal values.** Unless a criterion says otherwise, the force is 1, the gap 0.105 s, and the seeds are 1 to 20. A criterion holds for each of the steps that it names, unless it names a median.
- **Measures.**
  - The root mean square of a step is taken over all its samples.
  - Its spectrum is the power of its discrete Fourier transform, zero-padded to the next power of two.
  - A share of energy is the power in a band, kept within 20 Hz to 20 kHz, divided by the power from 20 Hz to 20 kHz.
  - The centroid is the mean frequency from 20 Hz to 20 kHz, weighted by the power.
  - A ratio of medians is the median over the seeds of one force, divided by that of the other.
- **Shipped.** "The shipped steps" are those of the four shipped files with a `[steps]` table: gravel, snow and grass, new, and wood, which also keeps its `[impact]`.
- **Force and gap.** The force is a factor of the step's force: 1 is the step of the study. REQ-AUDIO-025 gives forces from 0.3825 to 2.2. The gap is in seconds, from 0.085 to 0.125 in the study.
- **Parts.** A part of a step (the force over time, a layer, the grains it starts) is read alone, as the model gives it to a test.
- **Thresholds.** Those marked (proposed) are chosen by this proposal, not taken from the study.

1. **The same samples.**
   - The same description, force, gap and seed give the same samples, a fixed sequence of bits computed without the system's math library, as REQ-AUDIO-010, criterion 2.
   - Another seed, force or gap gives other samples.
2. **The force of the foot.** For a gap g and a force factor w:
   - the force over time has its peak at 12 ms, of w within 1 %;
   - the force of the ball of the foot alone, as the model gives it, is 0 before g and starts at g, within one sample;
   - it is 0 after g + 220 ms.
3. **A harder step is louder.** For each of the shipped steps (proposed):
   - the ratio of the medians of the root mean square, of force 2 to force 1, is at least 1.5, and so is that of force 1 to force 0.5;
   - on the board, the speeds with which the heel and the toe strike are proportional to the force.

   Medians, because the grains of one seed differ between two forces. For scale only, the prototype at the nominal gap gave ratios of 2.4 and 2.2 on gravel, 2.2 and 2.4 on snow, and 3.5 and 2.9 on grass.
4. **The models keep their character** (proposed), at the nominal values:
   - the median centroid of gravel is higher than that of snow;
   - each step on snow has at least 90 % of its energy from 20 Hz to 4 kHz;
   - each step on grass has at least 20 % of its energy from 2.5 to 20 kHz;
   - on the board, the modes of the toe alone start at the gap, within one sample;
   - on wood, of the 200 steps of the seeds 1 to 200, from 40 to 80 creak (30 % ± 10 points).

   For scale only, the prototype at the nominal values gave median centroids of 4.9 kHz on gravel and 1.8 kHz on snow. The least shares were 96 % below 4 kHz on snow and 30 % above 2.5 kHz on grass.
5. **A step ends.**
   For each of the shipped steps, the seeds 1 to 20, the gaps 0.085 and 0.125 s and the forces 0.3825 and 2.2:
   - every step ends within 0.6 s of its start (proposed);
   - its last 10 ms are below 10^-4 of its peak.
6. **The level.** No sample of a shipped step is above −1 dBFS at the force of 2.2, the most that REQ-AUDIO-025 gives, for the gaps 0.085, 0.105 and 0.125 s and the seeds 1 to 20.
7. **The file.**
   - A `[steps]` table names its model and its numbers, each with a default. A field that a model does not have, or a value of the wrong kind, fails with its line, as the other fields of a `.vsurface` do.
   - A file without `[steps]` still loads, with no steps, as the shipped glass, metal and stone do.
   - A file with only `[steps]` has no impact: a hit on it is silent (REQ-AUDIO-010).
   - The four shipped steps are written as files with the numbers of the study.
8. **Values out of range.** Values of a description, a force or a gap that are out of range or not finite numbers give finite samples below 1 that end.
9. **The cost.** The time of the device thread for one step voice of each model is measured with the method of `crates/vibe-audio/src/cost.rs`. The figures go in the table of `docs/systems/audio.md`, "How many sounds play at once".

## Verification

- **Criteria 1 to 8:** unit tests of the models and of `surface.rs` in `crates/vibe-audio/src/`. They run for each pull request (`cargo nextest run --all-features --profile pr --lib --test editor` in `.github/workflows/ci.yml`), and alone with `cargo test -p vibe-audio --lib req_audio_024`.
- **Criterion 9:** an ignored test in `crates/vibe-audio/src/cost.rs`, run by hand with `cargo test -p vibe-audio --release --lib cost -- --ignored --nocapture --test-threads 1`.

| Criterion | Test |
|---|---|
| 1 | `req_audio_024_a_step_gives_the_same_samples_and_another_seed_others` |
| 2 | `req_audio_024_the_force_has_a_heel_and_a_toe_after_the_gap` |
| 3 | `req_audio_024_a_harder_step_is_louder` |
| 4 | `req_audio_024_the_models_keep_their_character`; the creaks in `req_audio_024_three_in_ten_steps_on_wood_creak` |
| 5 | `req_audio_024_a_step_ends` |
| 6 | `req_audio_024_the_shipped_steps_stay_below_full_scale` |
| 7 | `req_audio_024_a_surface_file_describes_its_steps` |
| 8 | `req_audio_024_values_out_of_range_give_finite_samples` |
| 9 | `processor_time_of_a_voice_on_the_device_thread`, with the four shipped steps; the time to compute a step on the game thread in `processor_time_of_computing_a_step_on_the_game_thread` ([ADR-0162](../../decisions/ADR-0162-footsteps-computed-on-the-game-thread.md)) |

## Notes

- **Left to G3:**
  - the names of the table's fields and of the models (ADR-0124, "Public names", proposes `model` with `grains`, `board` and `samples`; grass is a model of its own in the study);
  - where the models live;
  - how a test reads the parts of a step.
- **Recordings.** Recordings for steps (ADR-0124's `samples`, or `files`) come later, as the maintainer answered (answer 4). Issue #979 also names them; this requirement leaves them out, and a later requirement adds them to the same table.
- **Hard floors other than wood.** Stone, metal and glass have no steps in the study. Their files keep no `[steps]`, so a character on them is silent until a model or recordings are added.
- **The other requirements.** When a step is taken and with what force is REQ-AUDIO-025. Which surface sounds, and how the step is heard, is REQ-AUDIO-026.
