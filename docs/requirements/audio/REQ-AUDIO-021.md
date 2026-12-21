# REQ-AUDIO-021: Rain is computed as one voice from the number of drops a second that the game sets

| Field | Value |
|---|---|
| ID | REQ-AUDIO-021 |
| Area | Audio |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #978; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 4 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/978#issuecomment-7897072885) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A component of rain on an entity SHALL play one computed voice, as `tools/sound-study/water.py` makes rain, while the entity has it and the limit on sounds lets it play (REQ-AUDIO-023, criterion 7). The voice SHALL have three layers:
- drops at random times, at the number of drops a second that the game sets: ticks on hard ground, pats on leaves, and splashes with a bubble in puddles, each at a random side and level;
- a bed of pink noise between 400 Hz and 9 kHz, whose gain follows the number of drops;
- above 500 drops a second, a low rumble.

The two sides SHALL be different noise. A number of drops that is not valid SHALL not stop the voice. The samples SHALL be computed on the thread of the sound device, without a sound device in tests, and the same for the same seed and values. The cost of the voice SHALL be measured as the other kinds of voice are.

## Rationale

ADR-0124 decides that the engine computes rain (its decision, points 1 and 6). The maintainer kept the model after listening ("The maintainer's verdict": rain and wind, models). Rain is noise-like by nature, so a model can match it well (ADR-0124, "The prototype").

The prototype `water.py` and the figures it was heard with:
- **Drops.** Drops come at random times, a Poisson process. Each is a tick (65 %), a pat on a leaf (25 %) or a splash and a bubble (10 %). Its gain is `min(1, 0.08 × Pareto(1.6))`, and it is placed on a side drawn evenly from left to right, at equal power.
- **The bed.** It is pink noise, high-passed at 400 Hz and low-passed at 9 kHz, one for each side, under a gain `bed_level`. It swells by ±15 % along a slow random curve of 0.4 points a second.
- **The rumble.** Above 500 drops a second, low-passed pink noise at 250 Hz and high-passed at 60 Hz, under a gain of 0.8 × `bed_level`. That is a gain on its noise, not a measured level: the rumble and the bed are filtered differently.
- **What was heard.** The study set `bed_level` by hand for its two files: 0.012 at 70 drops a second and 0.09 at 2,200 ("rain-light", "rain-heavy" in `tools/sound-study/sounds.py`).

Issue #978 asks for one value, the drops a second, so the bed must follow it. The power law through those two settings gives the bed at every other number, with the settings the maintainer heard at both ends.

ADR-0124 measured the cost of rain on a port of the model ("Measurements", "Rain"). That port, `crates/vibe-audio/tests/world_sounds_study/`, was removed with #1002 and is not on `develop`, so its figures cannot be run again as they are. The cost of the voice that this requirement adds is measured with the method of `crates/vibe-audio/src/cost.rs`, which `docs/systems/audio.md` uses for every other kind. No figure here is new.

## Acceptance criteria

The tests render the voice at 48 kHz without a sound device, with the seeds 1 to 20 where a criterion says "for 20 seeds", and the seed 1 otherwise.
- **Rates.** "The rates" are 0, 70, 300, 1,000, 2,200, 5,000 and 10,000 drops a second.
- **Spectra.** They are estimated by Welch's method: windows of Hann of 8,192 samples (bins of 5.86 Hz), half overlapping, over the length stated.
- **Layers.** A layer is read alone, as the voice gives it to a test, and so are its gain and the drops it starts.
- **Thresholds.** Those marked (proposed) are chosen by this proposal, not taken from the study.

1. **The drops.**
   - Over 100 s at 70 drops a second, the voice starts between 6,665 and 7,335 drops, that is 7,000 ± 4√7,000 (proposed: four standard deviations of a Poisson count).
   - Over 10 s at 2,200 drops a second, it starts between 21,407 and 22,593.
   - Of the first 10,000 drops at 2,200 a second, the shares of ticks, pats and splashes are 65, 25 and 10 %, each within 1.5 percentage points (proposed).
   - Each drop is placed by equal power, at a side drawn evenly from left to right.
2. **The gains of the bed and the rumble.**
   - At each rate above 0, the gain of the bed is `0.012 × (rate / 70)^0.584`, within 1 %. The exponent is the power law through the study's 0.012 at 70 and 0.09 at 2,200.
   - The target of the rumble's gain is 0 up to 500 drops a second. Above it, the target is 0.8 times the gain of the bed, as in `water.py`. That ratio is what the gain settles at, not what it is in each sample.
   - The gain of the rumble moves to its target without a step. `water.py` switches it on at 500, which would be a jump of about 0.030 in one sample: 0.8 × 0.012 × (500 / 70)^0.584. Here the gain changes from one sample to the next by at most 0.8 times the gain of the bed, divided by 0.005 × the sample rate in Hz (the step of the gains of a voice), so it takes at least 5 ms to reach its target from 0. If the target is held, the gain is within 1 % of it 50 ms later.
3. **The bands.** Over 10 s:
   - the bed alone has at least 80 % of its energy from 20 Hz to 20 kHz between 400 Hz and 9 kHz (proposed);
   - the rumble alone has at least 80 % below 250 Hz (proposed).
4. **More drops, more energy.**
   - The root mean square of both sides over 10 s rises from each rate to the next, for 20 seeds.
   - At 0 drops a second, every sample is 0.
5. **The two sides.** Over 2 s:
   - the two sides of the bed alone have a correlation between −0.1 and 0.1 (proposed);
   - at 2,200 drops a second, the two sides of the voice have a correlation below 0.9 (proposed), for 20 seeds.
6. **The values.**
   - A number of drops below 0 counts as 0, and one above 10,000, the most that ADR-0124 measured, counts as 10,000.
   - A number that is not finite keeps the last valid one, and before any, 0.
   - None of these stops the voice or gives a sample that is not finite.
7. **The seed.**
   - The same seed and the same values give the same samples, a fixed sequence of bits computed without the system's math library, as REQ-AUDIO-009, criterion 2.
   - The seeds 1 and 2 give other drops.
8. **The level.** One gain applies at every rate, as the study gave its two files one gain, so that the levels keep the study's relation.
   - With that gain, no sample of 10 s is above −1 dBFS at any of the rates, for 20 seeds.
   - The gain is therefore set by the most drops: the bed at 10,000 drops a second is about 7.7 dB above the bed at 2,200.
9. **Through the engine.** A rain component on an entity plays through the offline output as issue #978 asks. With the seed 1, over 10 s after the glide:
   - the root mean square of the output rises from 70 to 300 to 2,200 drops a second;
   - at 2,200 drops a second, at least 80 % of the energy of the output from 20 Hz to 20 kHz is between 60 Hz and 9 kHz (proposed): the bed, the drops and the rumble.
   - **Across 500 drops a second.** The game writes 400, then 600, then 400 drops a second, each held for 1 s. Both times the rate crosses 500, the gain of the rumble, as the voice reports it, keeps the bound of criterion 2, and every sample of the output is finite.
10. **The cost.** The time of the device thread for one rain voice is measured with the method of `crates/vibe-audio/src/cost.rs`, at each rate above 0.
   - The figures go in the table of `docs/systems/audio.md`, "How many sounds play at once".
   - The table says whether 32 voices at 10,000 drops a second fit in a buffer of 512 frames at 48 kHz.

## Verification

- **Criteria 1 to 8:** unit tests of the model in `crates/vibe-audio/src/`. They run for each pull request (`cargo nextest run --all-features --profile pr --lib --test editor` in `.github/workflows/ci.yml`), and alone with `cargo test -p vibe-audio --lib req_audio_021`.
  - How a test reads a layer, its gain and its drops is chosen at G3.
- **Values that change while the voice plays:** REQ-AUDIO-023.
- **Criterion 9:** an integration test through the offline output in `crates/vibe-audio/tests/rain_and_wind.rs`. Pull requests do not run it: the workflow "Full tests" does (`cargo nextest run --all-features` in `.github/workflows/full-tests.yml`), and alone `cargo test -p vibe-audio --test rain_and_wind`.
- **Criterion 10:** an ignored test in `crates/vibe-audio/src/cost.rs`, run by hand with `cargo test -p vibe-audio --release --lib cost -- --ignored --nocapture --test-threads 1`, on the machines whose figures the table holds.

| Criterion | Planned test |
|---|---|
| 1 | `req_audio_021_drops_come_at_the_rate_and_in_the_shares_of_the_study` |
| 2 | `req_audio_021_the_gains_of_the_bed_and_the_rumble_follow_the_drops` |
| 3 | `req_audio_021_the_bed_and_the_rumble_keep_their_bands` |
| 4 | `req_audio_021_more_drops_give_more_energy_and_none_is_silence` |
| 5 | `req_audio_021_the_two_sides_are_different_noise` |
| 6 | `req_audio_021_values_out_of_range_are_kept_in_range` |
| 7 | `req_audio_021_the_same_seed_and_values_give_the_same_samples` |
| 8 | `req_audio_021_rain_stays_below_full_scale` |
| 9 | `req_audio_021_rain_through_the_output_grows_with_the_drops` |
| 10 | `processor_time_of_a_voice_on_the_device_thread`, with rain added |

## Notes

- **Left to G3:**
  - the names of the component and of its field (ADR-0124 proposes `RainSound { drops_per_second }`);
  - where the model lives;
  - how a test reads the layers, the gains and the drops.
- **The other requirements.**
  - How the values reach the voice while it plays, and how they glide, is REQ-AUDIO-023.
  - Wind is REQ-AUDIO-022.
  - Drops of water, splashes and fire are step 6 of ADR-0124 (#980).
- **The demo.** Its rain is step 8 (#982).
- **Where rain is heard.** It is heard from everywhere, not from a place: rain surrounds the listener. As a voice, it counts in the limit on sounds (REQ-AUDIO-012) at the priority of its source.
