# REQ-AUDIO-022: Wind is computed as one voice from a speed and a gustiness that the game sets

| Field | Value |
|---|---|
| ID | REQ-AUDIO-022 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #978; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 4 (study #973) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A component of wind on an entity SHALL play one computed voice, as `tools/sound-study/air.py` makes wind, while the entity has it and the limit on sounds lets it play (REQ-AUDIO-023, criterion 7). Its values are a speed in m/s and a gustiness from 0 to 1.
- **The strength.** The voice SHALL be driven by a strength from 0 to 1. It follows the speed, and swells and gusts around it in proportion to the speed and to the gustiness, so that a wind of 0 m/s is silent at every gustiness.
- **The layers** SHALL follow that strength:
  - a broad band of noise whose centre rises with the strength;
  - a whistling narrow band whose pitch rises with it;
  - leaves that rustle only in strong gusts;
  - a low buffet.
- **The two sides** SHALL be different noise, and the right side SHALL hear each gust 0.35 s after the left.
- **Bad values** SHALL not stop the voice.
- **Computed and measured.** The samples SHALL be computed on the thread of the sound device, without a sound device in tests, and the same for the same seed and values. The cost of the voice SHALL be measured as the other kinds of voice are.

## Rationale

ADR-0124 decides that the engine computes wind (its decision, points 1 and 6). The maintainer kept the model after listening ("The maintainer's verdict"). The study's own notes on its file say that "the gusts are slower than the name says" (ADR-0124, "The prototype"). The model follows the layered design of Farnell, "Designing Sound" (MIT Press, 2010), as `air.py` says.

The figures of `air.py`, for a strength g from 0 to 1:

| Layer | What `air.py` does |
|---|---|
| Body | Pink noise through a band-pass with a centre of 180 + 900·g Hz and a Q of 0.9, then a high-pass at 50 Hz, under a gain of 1.3 × (0.05 + 0.95·g^1.3) |
| Whistle | White noise through a band-pass with a centre of 420 + 950·g Hz and a Q of 14, under 0.6·g². It is an edge tone, whose pitch rises with the speed |
| Leaves | White noise between 2.2 and 7 kHz, under 0.12 × max(0, g − 0.45)² × (0.6 + 0.4 × a flutter of 9 points a second) |
| Buffet | Brown noise between 35 and 110 Hz, under 0.25·g² |
| Gusts | A slow swell of 0.12 points a second and faster gusts of 0.5 points a second, each a curve from −1 to 1: g = 0.38 + 0.28 × swell + 0.34 × gusts, kept from 0.03 to 1, then raised to the power 1.4 |
| Sides | One curve of strength, the right side 0.35 s behind the left; independent noise on each side |

`air.py` has no speed in m/s: its strength is a number from 0 to 1, around a fixed mean of 0.38 with fixed gusts. Issue #978 asks for a speed and a gustiness that the game sets.
- **The speed.** This proposal maps the speed to a base strength b = min(speed / 20 m/s, 1). 20 m/s is within force 8 of the Beaufort scale of the World Meteorological Organization, a gale of 17.2 to 20.7 m/s. The full strength is the owner's choice (Notes).
- **The gusts.** They keep `air.py`'s curves and its depth relative to its mean, (0.28 × swell + 0.34 × gusts) / 0.38, scaled by b and by the gustiness k:
  - s = b × (1 + k × (0.28 × swell + 0.34 × gusts) / 0.38), kept from 0 to 1.
  - A wind of 0 m/s therefore has no gusts and is silent, which a game that turns the wind off needs.
  - At a high speed, the gusts reach full strength and are cut there: at 20 m/s they can only dip.
- **The body.** `air.py`'s body keeps 0.05 of its gain at a strength of 0, so its wind never stopped. Here its gain is `air.py`'s times min(1, s / 0.03), 0.03 being `air.py`'s lowest strength. It sounds as in `air.py` from that strength on, and is silent at 0.

The cost of wind was not measured by ADR-0124, and the port in which it measured rain is no longer on `develop` (REQ-AUDIO-021, Rationale). The cost is measured with the method of `crates/vibe-audio/src/cost.rs`. No figure here is new.

## Acceptance criteria

The tests render the voice at 48 kHz without a sound device, with the seeds 1 to 20 where a criterion says "for 20 seeds", and the seed 1 otherwise.
- **Spectra of the sound.** They are estimated by Welch's method: windows of Hann of 8,192 samples (bins of 5.86 Hz), half overlapping, over 10 s. Criterion 1 gives its own estimate for the strength, whose changes are below 1 Hz.
- **Layers.** A layer, the strength and the gain of a layer are read alone, as the voice gives them to a test.
- **Thresholds.** Those marked (proposed) are chosen by this proposal, not taken from the study.

1. **The strength and its gusts.**
   - With a gustiness of 0, the strength is constant at b.
   - With a gustiness of k, the strength follows the formula of the Rationale, with `air.py`'s swell of 0.12 random points a second and gusts of 0.5, each joined as in `air.py`.
   - At 5 m/s (b = 0.25), where the strength is never cut, the standard deviation of the strength over 120 s at k = 0.25 is half that at k = 0.5, within 5 % (proposed).
   - Most of the movement of the strength is slow. Take the strength 100 times a second over 600 s at 10 m/s and k = 1, and remove its mean. Estimate its spectrum by Welch's method, with windows of Hann of 4,096 points (about 41 s, bins of 0.024 Hz), half overlapping, leaving out the bin at 0 Hz. At least 90 % of the power is below 1 Hz (proposed).
   - The gusts move smoothly: the strength changes by at most 0.0001 from one sample to the next (proposed). `air.py`'s curves, of at most 0.5 points a second joined by cosine steps, move it by about 0.00003.
   - At 20 m/s and k = 1, the strength is never above 1.
2. **The whistle and the body.** With a gustiness of 0, at b = 0.25, 0.5 and 1:
   - the spectrum of the whistle alone, which is white noise through its band, peaks at 420 + 950·b Hz, within 3 % (proposed);
   - for the body alone, which is pink noise through its band, the spectrum times the frequency peaks at 180 + 900·b Hz, within 10 % (proposed). Multiplying by the frequency undoes the fall of pink noise, so the peak is that of the band and not one shifted downward.
3. **Louder with the speed.**
   - With a gustiness of 0, the root mean square of both sides over 10 s rises at each of 2.5, 5, 10 and 20 m/s, for 20 seeds.
   - At 0 m/s, every sample is 0, at gustinesses of 0, 0.5 and 1.
4. **The leaves and the buffet.**
   - The gain of the leaves is 0 at a strength of 0.45 and below.
   - It has no step at 0.45: `air.py`'s 0.12 × max(0, s − 0.45)² is 0 there and rises from it, with the flutter only scaling it. With the strength moving as criterion 1 allows, the gain of the leaves changes by at most 0.0001 from one sample to the next (proposed). By the formula, it can move by about 0.00002.
   - The other gains (body, whistle, buffet) are continuous in the strength and have no threshold.
   - At b = 0.9 and a gustiness of 0, the leaves alone have at least 80 % of their energy between 2.2 and 7 kHz (proposed).
   - The buffet alone has at least 80 % below 110 Hz (proposed).
5. **The two sides.**
   - With a gustiness of 0 at 10 m/s, the two sides have a correlation between −0.1 and 0.1 over 2 s (proposed).
   - With a gustiness of 1 at 10 m/s, take the root mean square of each side in windows of 50 ms over 60 s. The two series are most alike when the right one is taken 0.35 s later, within 0.05 s (proposed).
6. **The values.**
   - A speed below 0 counts as 0; above 20 m/s, the base strength stays 1.
   - A gustiness below 0 counts as 0, and above 1 as 1.
   - A value that is not finite keeps the last valid one, and before any, 0.
   - None of these stops the voice or gives a sample that is not finite.
7. **The seed.**
   - The same seed and the same values give the same samples, a fixed sequence of bits computed without the system's math library, as REQ-AUDIO-009, criterion 2.
   - The seeds 1 and 2 give other gusts and noise.
8. **The level.** One gain applies at every speed and gustiness. With it, no sample of 10 s is above −1 dBFS at 20 m/s and a gustiness of 1, for 20 seeds.
9. **Through the engine.** A wind component on an entity plays through the offline output as issue #978 asks. With a gustiness of 0 and the seed 1, over 10 s after the glide:
   - the root mean square of the output rises from 5 to 10 to 20 m/s;
   - the spectral centroid of the output between 100 Hz and 4 kHz rises from 5 to 20 m/s, by at least 100 Hz (proposed). Between 5 and 20 m/s, the whistle moves by 712 Hz and the body by 675 Hz.
   - **Across the leaves' threshold.** The game writes 8, then 10, then 8 m/s, at a gustiness of 0 and each held for 1 s, so the strength crosses 0.45 both ways. The gain of the leaves, as the voice reports it, keeps the bound of criterion 4, and every sample of the output is finite.
10. **The cost.** The time of the device thread for one wind voice is measured with the method of `crates/vibe-audio/src/cost.rs`, at 5 and 20 m/s, each with a gustiness of 0 and of 1.
   - The figures go in the table of `docs/systems/audio.md`, "How many sounds play at once".
   - The table says whether 32 such voices fit in a buffer of 512 frames at 48 kHz.

## Verification

- **Criteria 1 to 8:** unit tests of the model in `crates/vibe-audio/src/`. They run for each pull request (`cargo nextest run --all-features --profile pr --lib --test editor` in `.github/workflows/ci.yml`), and alone with `cargo test -p vibe-audio --lib req_audio_022`.
  - How a test reads the strength, a layer and its gain is chosen at G3.
- **Values that change while the voice plays:** REQ-AUDIO-023.
- **Criterion 9:** an integration test through the offline output in `crates/vibe-audio/tests/rain_and_wind.rs`. Pull requests do not run it: the workflow "Full tests" does (`cargo nextest run --all-features` in `.github/workflows/full-tests.yml`), and alone `cargo test -p vibe-audio --test rain_and_wind`.
- **Criterion 10:** an ignored test in `crates/vibe-audio/src/cost.rs`, run by hand with `cargo test -p vibe-audio --release --lib cost -- --ignored --nocapture --test-threads 1`.

| Criterion | Planned test |
|---|---|
| 1 | `req_audio_022_the_gusts_swing_the_strength_with_the_speed_and_the_gustiness` |
| 2 | `req_audio_022_the_whistle_and_the_body_rise_with_the_strength` |
| 3 | `req_audio_022_more_speed_is_louder_and_none_is_silence` |
| 4 | `req_audio_022_leaves_rustle_only_in_strong_gusts_and_the_buffet_is_low` |
| 5 | `req_audio_022_the_right_side_hears_each_gust_later` |
| 6 | `req_audio_022_values_out_of_range_are_kept_in_range` |
| 7 | `req_audio_022_the_same_seed_and_values_give_the_same_samples` |
| 8 | `req_audio_022_wind_stays_below_full_scale` |
| 9 | `req_audio_022_wind_through_the_output_is_louder_and_brighter_with_the_speed` |
| 10 | `processor_time_of_a_voice_on_the_device_thread`, with wind added |

## Notes

- **Left to G3:**
  - the names of the component and of its fields (ADR-0124 proposes `WindSound { speed, gustiness }`);
  - where the model lives;
  - how a test reads the strength and the layers.
- **For the owner:**
  - **The full strength,** 20 m/s here, maps the game's speed to the prototype's strength.
  - **The curve of the prototype.** `air.py` raised its strength to the power 1.4 and kept it above 0.03. Here the strength is in a straight line with the speed, with gusts in proportion to it, and 0 m/s is silence.
  - **The gusts.** The study's notes found them slower than the name says. Faster gusts are a change of the model, to be tuned by ear against its first version, as ADR-0124's verdict says of every model.
- **The other requirements.** How the values reach the voice while it plays, and how they glide, is REQ-AUDIO-023. Rain is REQ-AUDIO-021.
- **The demo.** #910 (pull request #1144) proposes recorded wind throughout the Tower of the demo. Whether the demo plays that recording or this model is for #910 and for step 8 of ADR-0124 (#982); a level that played both would hear wind twice.
- **Where wind is heard.** It is heard from everywhere, not from a place. As a voice, it counts in the limit on sounds (REQ-AUDIO-012) at the priority of its source.
