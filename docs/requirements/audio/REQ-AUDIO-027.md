# REQ-AUDIO-027: A hit on water makes a splash with bubbles

| Field | Value |
|---|---|
| ID | REQ-AUDIO-027 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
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

Run the offline mixer at 48 kHz. Unit tests in `crates/vibe-audio/src/synth/water/` cover the model; integration tests in `crates/vibe-engine/tests/water_impacts.rs` use the shared impact test harness.

| Criterion | Test |
|---|---|
| 1 | `req_audio_027_water_surface_round_trip` in the water unit tests and `crates/vibe-engine/tests/surface_assets.rs` (strict field line, serialization, equal samples from loose and packed surfaces); the existing surface tests cover old files |
| 2 | `req_audio_027_water_sounds_once_per_hit`, `req_audio_027_a_2d_ball_splashes` (with `physics-2d`), `req_audio_027_unloaded_water_misses_the_hit_and_a_sensor_is_silent`; the existing impact tests exercise the shared loading and contact path |
| 3 | `req_audio_027_bubbles_rise_and_decay`, `req_audio_027_noise_and_bubble_pitches_follow_size` (the attack, pitch and envelope separately) |
| 4 | `req_audio_027_splash_follows_the_hit`, `req_audio_027_noise_and_bubble_pitches_follow_size`, `req_audio_027_static_pool_uses_the_striking_size`, `req_audio_027_moving_water_uses_its_own_collider_size` |
| 5 | `req_audio_027_splash_follows_the_hit` compares strength and full peak for the seeded cases. `req_audio_027_splashes_share_the_impact_limit` checks the window, count and distance. `req_audio_027_a_splash_refused_by_default_priority_never_starts_late` checks admission. REQ-AUDIO-014 covers the shared cutoff and rank path. |

`req_audio_027_to_029_first_renders` in `crates/vibe-audio/src/synth/water/render.rs` writes offline WAV files for the comparison at seed 1, reference size 0.4 m and speeds 1 and 3 m/s, plus the 4 mm bubble. Run with `VIBE_WATER_EVIDENCE` set to the output directory. The listening comparison is a separate manual verification.

## Notes

- #976 supplies the material path. Automatic playback uses #977. REQ-AUDIO-010 describes the solid model and this requirement the water alternative; REQ-AUDIO-014 shares their per-side strength and admission. The solid model tests remain applicable. The physics still decides whether there is an impulse (REQ-PHYS-032). Entry into a non-solid volume without one would need a separate trigger.
- A static pool uses the striking object's size so that a pebble and a crate sound different even at the same speed.
- The bubble law is from the study. Bubble count, size response, levels and limits above are proposals for object impacts. G3 covers the file spelling, model parameters and test access. Under ADR-0124 the device thread computes the samples with no new dependency. Recordings, steps and fluid simulation are outside this change.
