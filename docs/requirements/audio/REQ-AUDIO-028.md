# REQ-AUDIO-028: A game can vary the sound of drips, a stream or a pour at an entity

| Field | Value |
|---|---|
| ID | REQ-AUDIO-028 |
| Area | Audio |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #980, step 6 and the maintainer's verdict in [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), study #973, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/980#issuecomment-7897073282) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A water component SHALL play one placed, computed voice of drips, a stream or water pouring into a vessel. The game SHALL be able to change the drip rate, stream flow, or pouring flow and fill during play.

## Rationale

The maintainer kept all three water models after listening, including the stream, and assigned pouring and the stream to #980. The study's `tools/sound-study/water.py` makes finite examples. A game needs control over how long the water runs and how full the vessel is. Its level can fall as well as rise.

## Acceptance criteria

Use the dry sounds of the study. Rates below are per second. Flow and fill are fractions from 0 to 1. The control ranges, how they scale the examples and test tolerances are proposed. Use the bubble law of REQ-AUDIO-027 criterion 3 for all three kinds, allowing zero rise in the stream and pour as in the study.

1. **Drips.** At a steady rate R from above 0 to 10 drops/s, intervals vary uniformly from 5/(7R) to 9/(7R) seconds. At 10/7 drops/s this is the study's 0.5–0.9 s. Over 1,000 intervals at each of 1, 10/7 and 10 drops/s the mean is within 3% of 1/R. Each drop has a 3 ms splash with a band-pass centre between 1.5 and 4 kHz. Of 1,000 drops, 800–900 also give one bubble 2–12 ms after onset, radius 2.5–6.5 mm and rise 0.15–0.6 under [REQ-AUDIO-027](REQ-AUDIO-027.md) criterion 3. Allow one sample of timing error. When the rate changes, retain the fraction of the interval already elapsed. For a drawn interval of I seconds at 1 drop/s, change to 2 drops/s halfway through. With the same draw the remaining half takes I/4 seconds at the new steady rate. Test the interval separately from the control glide.
2. **Stream.** Hear bubbles over a swelling bed of pink noise filtered at 150 and 1,400 Hz. Before placement the two fields have independent noise and bubbles. On each side the bubble rate is 900 × flow × (0.55 + 0.45s), where s is the study's slow random swell from −1 to 1 with 0.7 points/s. Radii follow the study's inverse-square density from 0.8 to 8 mm. Each side contains three quarters of its field and one quarter of the other. Halving flow halves the bed's amplitude at the same swell.
3. **Pour.** Hear bubbles at 900 × flow per second, radii 1–8 mm with density proportional to radius to the power −2.2, and a noise band centred at 1,200 Hz. As in the study the air above the water resonates at 343 / (4 × (0.25 − 0.22 × fill)) Hz. At full flow move fill from 0 to 1 over six seconds as (elapsed seconds / 6)^0.9. Hold the endpoints until the glide settles. The resonance moves from 343 to about 2,858 Hz, within 2%. Hold full for two seconds without a reset, then lower fill to 0 and recover the original pitch. At fixed fill half flow halves the noise amplitude and bubble rate. Flow alone never changes fill.
4. **Continuous control.** Apply [REQ-AUDIO-023](REQ-AUDIO-023.md) criteria 1–5 and 8 to the controls above. Compare a jump from zero to maximum and back with a reversal during a glide. The latest flow and fill of one frame arrive together. Rewriting the same values leaves the samples unchanged. Clamp finite values to range. A non-finite value keeps its last valid target, initially zero. At steady zero rate or flow there are no new drops or bubbles, and every sample of the voice is exactly zero from 0.5 s after the start of the buffer that takes the zero target until rate or flow rises again. Restoring rate or flow starts no backlog. Changing fill at zero flow is silent.
5. **Place and lifetime.** Each kind follows its entity as a spatial `Effects` source at default priority, distances and rolloff (REQ-AUDIO-003). Mix stereo to mono before placement. With the same render 1 m and 4 m to the right, the right channel at 4 m has one quarter the root mean square at 1 m within 1% and the left is silent. Move the entity across the listener and hear the side change. Without a listener hear silence. An admitted component keeps its one voice through changes including zero. Removal, refusal, displacement and explicit restart follow REQ-AUDIO-023 criteria 6–7 and REQ-AUDIO-012. A removed entity leaves no counted voice.
6. **Repeatability and level.** For each kind, the same seed and control schedule give the same sample bits under REQ-AUDIO-009 criterion 2. Seeds 1 and 2 give different event times. Over 10 s at maximum rate or flow, with the six-second fill sweep of criterion 3 followed by four seconds full for pouring, the isolated voice before placement has a finite nonzero peak below −1 dBFS for seeds 1–20. Keep one gain per kind across control values and seeds.

## Verification

Render without a device at 48 kHz. Use seed 1 unless stated. Read event times, layers, gains and resonance separately as well as the mix. Planned tests:

- In `crates/vibe-audio/src/`, `req_audio_028_drip_intervals_and_bubbles` (1), `req_audio_028_stream_fields` (2), `req_audio_028_pour_follows_fill` (3) and `req_audio_028_seed_and_peak` (6). For 1 and 3 read the centre frequency set on the noise filter. For 2 check each side’s three-quarter and one-quarter contributions before the mono mix of criterion 5. For 2–3 compare counts at half and full flow over 20 s to the integrated rate N per field within 5√N. Check the fraction below 2 mm against the integral of each radius density within 4 percentage points. Check the resonance against the peak of its isolated response at each endpoint.
- In `crates/vibe-audio/tests/`, `req_audio_028_water_changes_in_place` and `req_audio_028_water_obeys_the_limit` (4–5) drive all three kinds through the offline output in 512-frame buffers. Check the reported controls, voice count and samples. Use the interrupted glide unit test of REQ-AUDIO-023 for a reversal within one buffer. With one slot, the water voice cannot start while music plays. If the water voice starts first, music displaces it (REQ-AUDIO-012 criterion 2). Free the slot and require silence until explicit restart.
- For 1–3 inspect waveforms and spectrograms beside `water-drips`, `water-stream` and `water-pouring` (study seeds 31–33). Record intervals, the stream bed and the rising band. Record the processor time of each kind at maximum rate or flow using the method in `crates/vibe-audio/src/cost.rs` alongside #978. Keep the first engine renders, settings and pictures for tuning by ear against those and the frozen study.

## Notes

- The shared voice path depends on #978 (Accepted). Apply its buffer, glide and lifetime rules to water during implementation. The device thread computes the sounds under ADR-0124. G3 chooses names, test access and how to expose the controls. The game supplies fill so a different vessel need not fill in six seconds.
- The prototype adds a tiled room to drips. For the listening comparison drive pouring flow from zero to full over the first 0.25 s as in the example. Compare dry drops separately and label the room difference when listening. A general reverberator belongs to #981. Contact splashes use REQ-AUDIO-027. Rain remains #978 and the Inspector #983.
