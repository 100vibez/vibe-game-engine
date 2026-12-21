# REQ-AUDIO-029: A fire sounds at its entity and follows its size

| Field | Value |
|---|---|
| ID | REQ-AUDIO-029 |
| Area | Audio |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #980, step 6 of [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), study #973, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/980#issuecomment-7897073282) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A fire component SHALL play one computed voice at its entity, with a flickering roar, a lapping middle band, a hiss and clustered crackles. The game SHALL be able to vary the fire's size while it sounds.

## Rationale

The maintainer kept the whole fire model after hearing the study. In `tools/sound-study/air.py`, a shared slow change makes the two sides crackle together without repeating the same clicks. A game can move a fire and let it grow or die away. A fire of size 1 here is the study fire. The proposed scale changes its level while keeping its character.

## Acceptance criteria

1. **Continuous layers.** Before placement each side has its own low roar of brown noise filtered at 70 and 380 Hz, a lapping band of pink noise centred at 750 Hz and a quieter hiss of white noise centred at 3.5 kHz. At size 1 use the study's slow random curves F (flicker, 3 points/s) and L (lapping, 7 points/s), each from −1 to 1. Before the common gain the three gains are 0.3 × (0.65 + 0.35F), 0.35 × max(0, L)² and 0.012 × (0.8 + 0.2F). The two sides have different noise. Over 12 s each layer carries energy, the roar has more power below 380 Hz than above, and the hiss has less total power than the roar.
2. **Crackles.** Each side has its own random events at a rate of 40 × (0.08 + 0.92 × max(0, C)²) per second. Both follow the same slow random curve C with 0.8 points/s as in `air.py`. Each event has one to three short clicks starting within 5 ms of its onset, in bands centred from 1.5 to 7 kHz. In about 6% of events the clicks are lower pops at 400–1,100 Hz with four times the excitation length and three times the gain for the same draw. For the first 2,000 events per side, 80–160 are pops (proposed), and all three click counts occur. Forcing C to 0 and 1 for 30 s each gives counts within 5√N of N = 96 and 1,200 respectively per side. In a 12 s normal run the sides share the rate curve and differ in event times.
3. **Size.** For size from 0 to 1 multiply the whole sound by the glided size. With identical seed and elapsed time, half size gives half the root mean square of full size within 1% after settling. Zero gives silence. Clamp finite sizes outside the range. A non-finite value keeps the previous valid target or zero initially. Changing size leaves the sequence of crackles running, with no new attack from a restart.
4. **Changes during play.** Apply [REQ-AUDIO-023](REQ-AUDIO-023.md) criteria 1–5 and 8 to size. Write 0, 1 and 0.5 before one buffer. Only 0.5 reaches that buffer. Jump from zero to one and back. The glided size moves by at most 1/240 per sample at 48 kHz, gets within 1% of the jump in 50 ms and starts a reversal from its current value. Rewriting the same size leaves the samples unchanged. Use the glided size for this check, since the sound itself has sharp clicks.
5. **Place and lifetime.** The fire follows its entity as a spatial `Effects` source at default priority, rolloff and distances (REQ-AUDIO-003). Its two sides mix to mono before placement. With the same render 1 m and 4 m to the left, the left channel at 4 m has one quarter the root mean square at 1 m within 1% and the right is silent. Move it to the right and the louder side changes. Without a listener hear silence. An admitted fire takes one slot even at zero size or during a cluster. Removal, refusal, displacement and explicit restart follow REQ-AUDIO-023 criteria 6–7 and REQ-AUDIO-012. Removing the entity frees the slot.
6. **Repeatability and level.** For a fixed schedule and seed the samples repeat bit for bit under REQ-AUDIO-009 criterion 2. Changing the seed from 1 to 2 changes the crackles and noise. With one fixed gain, each side before placement has a finite nonzero peak below −1 dBFS over 12 s at full size for seeds 1–20 (proposed).

## Verification

Render without a device at 48 kHz, seed 1 unless stated. Planned tests:

- In `crates/vibe-audio/src/`, `req_audio_029_fire_bands_and_flicker` (1) checks the isolated gains against both curves at each sample and the band responses. Drive the lapping and hiss filters separately with an impulse. The largest peaks in a 48,000-point spectrum must lie within 5% of the stated centres (proposed). `req_audio_029_crackles_cluster` (2) reads event times and click parameters without rendering the long count test. `req_audio_029_size_and_seed` (3, 6) compares both sides at equal times after a 100 ms settling period.
- In `crates/vibe-audio/tests/`, `req_audio_029_fire_changes_in_place` and `req_audio_029_fire_obeys_the_limit` (3–5) drive a component through the offline output in 512-frame buffers. Check the glided control, gains, voice counts and the mix. With one slot, the fire voice cannot start while music plays. If the fire voice starts first, music displaces it (REQ-AUDIO-012 criterion 2). When music stops require silence until explicit restart. Test the 2 ms glide reversal separately as in REQ-AUDIO-023 criterion 3.
- Inspect the waveform and spectrogram of 12 s at full size beside the study's `fire` (seed 52). Mark the low roar, middle band, hiss and clusters. If no pop occurs in the clip, inspect a separate pop. Record processor time at full size by the method in `crates/vibe-audio/src/cost.rs` alongside #978. Keep the settings, pictures and first engine render for the maintainer to compare by ear with the frozen study before tuning.

## Notes

- The shared voice path depends on #978 (Accepted). Apply its buffer, glide and lifetime rules to fire during implementation. The device thread computes the sounds under ADR-0124. G3 chooses names and how tests read the layers and events. The Inspector is #983.
- Size as a relative level is a proposal. Changing crackle density or spectrum with size would change the model the maintainer heard. Compare that separately if requested. No simulated fire or recording is needed.
