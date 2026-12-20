# REQ-AUDIO-024: A step on a surface is computed from its file, a force, a gap from heel to toe and a seed, the same on every machine

| Field | Value |
|---|---|
| ID | REQ-AUDIO-024 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #979; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 5 (study #973) |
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
- **A board.** The modes of a plate at 88 Hz, under a hard heel and a softer toe. A scuff is noise at 1.8 kHz shaped by the force. A creak comes in 3 of 10 steps: a train of pulses at 30 to 70 a second through the board's resonances.

In `steps.py` the board's heel and toe strike at speeds drawn without the force (`wood`), so a heavier step on wood is no louder there. Issue #979 asks that the force grows with the speed, so this proposal makes the speeds of the board follow the force.

The study heard eight steps at 110 a minute on each surface ("steps-grass", "steps-gravel", "steps-wood", "steps-snow" in `tools/sound-study/sounds.py`). Sand, which issue #979 names, has no model or numbers in the study and was not heard. A designer can describe it with the grain model and other numbers. No file for sand is shipped by this requirement.

## Acceptance criteria

The tests render steps at 48 kHz without a sound device, with the seeds 1 to 20 where a criterion says "for 20 seeds", and the seed 1 otherwise.
- **Shipped.** "The shipped steps" are those of the four shipped files with a `[steps]` table: gravel, snow and grass, new, and wood, which also keeps its `[impact]`.
- **Force and gap.** The force is a factor of the step's force: 1 is the step of the study, and REQ-AUDIO-025 sets it between 0.5 and 2. The gap is in seconds, from 0.085 to 0.125 in the study.
- **Parts.** A part of a step (the force over time, a layer, the grains it starts) is read alone, as the model gives it to a test.
- **Thresholds.** Those marked (proposed) are chosen by this proposal, not taken from the study.

1. **The same samples.**
   - The same description, force, gap and seed give the same samples, a fixed sequence of bits computed without the system's math library, as REQ-AUDIO-010, criterion 2.
   - Another seed, force or gap gives other samples.
2. **The force of the foot.** For a gap g and a force factor w:
   - the force over time has its peak at 12 ms, of w within 1 %;
   - it has a second rise that starts at g, within one sample;
   - it is 0 after g + 220 ms.
3. **A harder step is louder.** For each of the shipped steps, over 20 seeds (proposed):
   - the median root mean square of a step of force 2 is at least 1.5 times that of force 1, and that of force 1 at least 1.5 times that of force 0.5;
   - on the board, the speeds of the heel and the toe are proportional to the force.

   A median, because the grains of one seed differ between two forces. In the prototype, over the seeds 1 to 20, the median ratios of force 2 to 1 were 2.4 on gravel, 2.3 on snow and 3.5 on grass. The smallest single ratios were 1.4, 1.7 and 2.6.
4. **The models keep their character** (proposed), over 20 steps with gaps drawn as in REQ-AUDIO-025:
   - gravel has a higher spectral centroid than snow;
   - snow has at least 90 % of its energy from 20 Hz to 20 kHz below 4 kHz;
   - grass has at least 20 % of its energy above 2.5 kHz;
   - on the board, the modes of the toe start at the gap, within one sample;
   - on wood, 30 % ± 10 % of 200 steps creak.

   In the prototype, over the seeds 1 to 10 at force 1, the centroid was 4.8 to 5.5 kHz on gravel and 1.7 to 2.1 kHz on snow. Snow had 96 to 98 % of its energy below 4 kHz, and grass 28 to 51 % above 2.5 kHz.
5. **A step ends.**
   - Every step of the shipped steps ends within 0.6 s of its start (proposed).
   - Its last 10 ms are below 10^-4 of its peak.
6. **The level.** No sample of a shipped step is above −1 dBFS, at force 2, for gaps of 0.085 and 0.125 s and 20 seeds.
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

| Criterion | Planned test |
|---|---|
| 1 | `req_audio_024_a_step_gives_the_same_samples_and_another_seed_others` |
| 2 | `req_audio_024_the_force_has_a_heel_and_a_toe_after_the_gap` |
| 3 | `req_audio_024_a_harder_step_is_louder` |
| 4 | `req_audio_024_the_models_keep_their_character` |
| 5 | `req_audio_024_a_step_ends` |
| 6 | `req_audio_024_the_shipped_steps_stay_below_full_scale` |
| 7 | `req_audio_024_a_surface_file_describes_its_steps` |
| 8 | `req_audio_024_values_out_of_range_give_finite_samples` |
| 9 | `processor_time_of_a_voice_on_the_device_thread`, with steps added |

## Notes

- **Left to G3:**
  - the names of the table's fields and of the models (ADR-0124, "Public names", proposes `model` with `grains`, `board` and `samples`; grass is a model of its own in the study);
  - where the models live;
  - how a test reads the parts of a step.
- **Recordings.** Recordings for steps (ADR-0124's `samples`, or `files`) come later, as the maintainer answered (answer 4). Issue #979 also names them; this requirement leaves them out, and a later requirement adds them to the same table.
- **Hard floors other than wood.** Stone, metal and glass have no steps in the study. Their files keep no `[steps]`, so a character on them is silent until a model or recordings are added.
- **The other requirements.** When a step is taken and with what force is REQ-AUDIO-025. Which surface sounds, and how the step is heard, is REQ-AUDIO-026.
