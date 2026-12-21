# REQ-AUDIO-027: A hit on water makes a splash with bubbles

| Field | Value |
|---|---|
| ID | REQ-AUDIO-027 |
| Area | Audio |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #980, step 6 of [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), study #973, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/980#issuecomment-7897073282) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

For a hit on a water surface the engine SHALL compute a burst of noise and ringing bubbles in one voice at the point of contact, in place of that surface's solid impact. A harder hit SHALL make a louder splash.

## Rationale

A falling object can strike a surface whose sound depends on the impact. A recording alone cannot follow that hit. The impact in `crates/vibe-audio/src/surface.rs` currently names a description of a solid. The study's `tools/sound-study/water.py` has the splash of a drop and van den Doel's model of a bubble. It has no reference recording of an object falling in. The proposal combines these sounds for that case.

## Acceptance criteria

1. **Material.** A `Surface` can name a water impact in a TOML `.vsurface` file. A water impact replaces the modes on that side only. A file asking for both a water impact and solid modes fails with the offending line. A scene using water gives the same impact from loose and packed content. Existing files, including one with no impact, keep their sound or silence.
2. **Trigger.** Use the hits of [REQ-AUDIO-014](REQ-AUDIO-014.md), criteria 1–10. Use the floor and the 0.4 m box of REQ-AUDIO-014 (density 15.625 kg/m³, mass 1 kg). Drop the box from 1 m onto a static water surface. With impact events enabled at 0.5 N·s, no bounce, one listener in range and room for both voices, hear one splash. With a wood surface on the box hear its wood impact too. With no surface on the box hear only water. Repeat with a 2D ball. With no reported impact, including a sensor crossing, there is no splash. A pair marked for the game to voice stays silent on both sides. An unloaded water asset misses that hit without silencing a loaded wood side or playing late.
3. **Sound.** Each admitted water voice at positive speed has a 3 ms burst of noise at the attack with a band-pass centre between 1.5 and 4 kHz and at least two overlapping bubbles with different starting pitches. No solid modes sound on the water side. For radius r in metres each bubble starts at f = 3/r Hz. Its amplitude after attack falls as exp(−d × t), where d = 0.13f + 0.0072f^1.5 per second. Its frequency at t seconds is f × (1 + ξdt), with positive rise ξ. At r = 4 mm and ξ = 0.25 check 750 Hz initially, 937.5 Hz and 1/e of the extrapolated initial amplitude at t = 1/d, within 1% at the nearest sample. The test reads the envelope and pitch separately.
4. **Strength and variation.** Use the speed and size of REQ-AUDIO-014 criteria 3–4. For a static pool use the size of the striking collider, measured as in REQ-AUDIO-014 criterion 4. For dynamic and kinematic water use the water collider's own size. In both cases clamp to 0.25–4 times the water surface's reference size. At reference size and equal seed, tripling speed from 1 to 3 m/s at least doubles the peak. Above 15 m/s give the same samples as at 15. At 3 m/s a larger size in that range lowers the starting pitches for the same seed. For sizes 0.25, 0.5, 1, 2 and 4 times reference, speeds 1, 3 and 15 m/s and seeds 1–20, the isolated splash has a finite nonzero peak below −1 dBFS and ends within one second (proposed). Zero speed is silent. Repeat a fixed input for identical sample bits as in REQ-AUDIO-009 criterion 2. At 3 m/s and reference size, seeds 1 and 2 give different bubbles.
5. **One hit.** The strength of a splash is the peak absolute sample of its own isolated voice for that surface, speed, size and seed, or an estimate within 1 dB of that peak. Use this strength in the level for the window winner, the 40 dB cutoff and the voice limit (REQ-AUDIO-014 criteria 6, 8 and 9). At 1 ms steps with ample voices and both contacts above the cutoff, send contacts of one pair 29 ms apart with the louder one second, then repeat at 30 ms. Expect one attack from the second point in the first case and two attacks in the second. With only water sounding, a hit 4 m left is heard on the left at one quarter the amplitude at 1 m (within 1%). Use the same seed and speed for the distance comparison. At the voice limit, a splash takes at most one slot regardless of bubble count. With one slot and a default-priority sound playing, the splash loses. A refused splash never starts late.

## Verification

Use 48 kHz offline output without a device. Planned tests, with the criterion numbers in parentheses:

- `req_audio_027_water_surface_round_trip` (1) loads old, conflicting and new files and compares seeded renders after packing in `crates/vibe-engine/tests/`.
- `req_audio_027_bubbles_rise_and_decay` and `req_audio_027_splash_follows_the_hit` (3–4) isolate noise and bubbles, read the centre frequency set on the burst filter and inspect samples in `crates/vibe-audio/src/`.
- `req_audio_027_water_sounds_once_per_hit` and `req_audio_027_splashes_share_the_impact_limit` (2, 4, 5) drive physics and controlled contacts in `crates/vibe-engine/tests/`, with 2D behind `physics-2d`. Compare the strength used for each hit with the rendered peak. At equal speed and seed, strike the same static pool with a pebble and a crate at 0.25 and 4 times its reference size. Check the lower starting pitches for the crate, the released hits, seeds and voice counts as well as the mix.
- Inspect the waveform and spectrogram of both speeds for the attack, rising tracks and decay. Record the seed, speed, size, pictures and listening comparison with the first engine render. Compare the bubble separately with the study's drop.

## Notes

- #976 supplies the material path. Automatic playback depends on #977, now Accepted. Before implementation reconcile REQ-AUDIO-010's modal statement and criteria 3–6 and REQ-AUDIO-014's per-side rendering and strength with this alternative. Keep the solid tests. The physics still decides whether there is an impulse (REQ-PHYS-032). Entry into a non-solid volume without one would need a separate trigger.
- A static pool uses the striking object's size so that a pebble and a crate sound different even at the same speed.
- The bubble law is from the study. Bubble count, size response, levels and limits above are proposals for object impacts. G3 covers the file spelling, model parameters and test access. Under ADR-0124 the device thread computes the samples with no new dependency. Recordings, steps and fluid simulation are outside this change.
