# REQ-AUDIO-010: A hit on a surface is computed from its file, a speed, a size and a seed, the same on every machine

| Field | Value |
|---|---|
| ID | REQ-AUDIO-010 |
| Area | Audio |
| Priority | Medium |
| Status | Verified |
| Source | Issue #976, step 2 of `docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md` (study #973) |
| Crates | `vibe-audio`, `vibe-assets`, `vibe-engine` |

## Requirement

`vibe-audio` SHALL compute the samples of a hit on a surface from a description of its impact (the shape of its modes, a fundamental for a reference size, the damping and the internal friction of its material, the contact, the click of the contact and a low body), the speed of the hit, the size of the object and a seed, without a sound device, the same on every machine. For solid impacts the modes SHALL be damped two-pole resonators driven by half a sine of force whose length falls as the speed to the power −0.2 and grows with the size; the level SHALL grow as the speed to the power 0.85; the seed SHALL draw the point struck and the tuning; a mode that the contact hardly excites SHALL not be computed; a hit SHALL end when its slowest mode is 100 dB down. Water impacts use the bubble model of REQ-AUDIO-027. A file kind of its own, `.vsurface` (TOML), SHALL describe the impact of a surface; the engine SHALL load it as an asset that the component `Surface` names.

## Rationale

ADR-0124 proposes that the engine computes the sounds of hits instead of playing the same recording again: a hit that follows the force, the size and the point struck. Its first steps are the model, which later steps play from the contacts of the physics (#977), and the file that a designer tunes by ear and that many entities share. A seed that gives the same samples makes a run of a game repeatable and the model testable.

## Acceptance criteria

1. The same description and hit (speed, size, seed) give the same samples; another seed, speed or size gives other samples.
2. The samples of a fixed description and hit are a fixed sequence of bits, computed without the system's math library.
Criteria 3–6 describe solid impacts; water uses REQ-AUDIO-027 criteria 3–4.

3. A harder hit is louder (at least twice the peak for about three times the speed) and has a larger share of its energy above 2 kHz, for every shape of modes and for the four surfaces shipped. The level follows the speed to the power 0.85; a hit faster than 15 m/s sounds as one of 15 m/s.
4. A hit ends when its slowest mode is 100 dB down: its length is that of the force and of the slowest decay to 10^-5, and its last samples are below 10^-4 of its peak. The four surfaces shipped stay below −1 dBFS at the fastest hit, for 20 seeds and sizes from a quarter to four times their reference.
5. A short contact excites more modes than a long one, and the modes that a contact hardly excites (below 10^-3 of the loudest) are not computed. The modes are kept in groups of eight sorted by their decay, and a group stops when its slowest mode is 100 dB down.
6. An object twice as large rings an octave lower, with a contact twice as long. The point struck changes the amplitudes of the modes; each hit is tuned within its `detune`; twins and the body add their modes.
7. A `.vsurface` file is TOML whose fields all have defaults; a field that a surface does not have or a value of the wrong kind fails with its line. The engine loads the file that a `Surface` names into `Assets<SurfaceSounds>`: the entity waits for it, a wrong or missing file fails once and is not read again, and a game can hold one without an entity.
8. A scene file gives an entity a `Surface`, the editor is told that its field names a `.vsurface` file, and the file goes into the pack of a scene.
9. A value of a description or of a hit that is out of range or not a finite number gives finite samples below 1 that end.

## Verification

Unit tests in `crates/vibe-audio/src/synth/impact/tests.rs`, `synth/resonators.rs`, `synth/math.rs` and `surface.rs` (they run for each pull request), and integration tests in `crates/vibe-audio/tests/impacts.rs` and `crates/vibe-engine/tests/surface_assets.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_audio_010_a_hit_gives_the_same_samples_and_another_seed_others` |
| 2 | `req_audio_010_the_samples_of_a_hit_are_the_same_on_every_machine`; `log2_pow_and_exp_follow_the_standard_library` in `synth/math.rs` |
| 3 | `req_audio_010_a_harder_hit_is_louder_and_brighter`, `req_audio_010_the_level_follows_the_speed_to_the_power_0_85`, `req_audio_010_a_harder_hit_on_a_shipped_surface_is_louder_and_brighter` |
| 4 | `req_audio_010_a_hit_ends_when_its_slowest_mode_is_100_db_down`, `req_audio_010_the_shipped_surfaces_stay_below_their_peak_and_end_at_silence` |
| 5 | `req_audio_010_a_mode_that_the_contact_hardly_excites_is_not_computed`; `groups_stop_from_the_fastest_and_the_bank_counts_its_modes` and `a_mode_rings_at_its_frequency_and_decays_at_its_rate` in `synth/resonators.rs` |
| 6 | `req_audio_010_a_larger_object_rings_lower`, `req_audio_010_the_point_struck_changes_which_modes_sound`, `req_audio_010_each_hit_is_tuned_a_little_differently_within_its_detune`, `req_audio_010_twins_and_the_body_add_modes` |
| 7 | `a_surface_names_only_what_it_changes` and `a_wrong_surface_fails_with_its_line` in `surface.rs`; `req_audio_010_an_entity_waits_for_the_file_of_its_surface`, `req_audio_010_a_surface_that_is_wrong_fails_once_with_the_line`, `req_audio_010_a_game_holds_a_surface_without_an_entity` |
| 8 | `req_audio_010_a_scene_file_gives_back_the_surface_and_the_editor_offers_its_files`, `req_audio_010_the_file_of_a_surface_goes_into_the_pack_of_a_scene` |
| 9 | `req_audio_010_values_out_of_range_are_kept_in_range` |

## Notes

Criterion 2 is checked on Linux, where CI runs: the test holds a hash of the samples, the same in a debug and a release build. The model uses only addition, multiplication, division, square roots and rounding, which IEEE 754 defines to the bit, and the engine's own sine, power of two and logarithm, so the hash holds on every system; a run on another system would show it.

Nothing plays a surface yet: impacts from the contacts of the physics are #977, after the event of a contact with force (#975). The ignored tests of `crates/vibe-audio/tests/impacts.rs` write the four surfaces at three forces and two sizes as WAV files and measure the processor time of a voice; `tools/sound-study/compare_impacts.py` puts the prototype's hits beside them on a page.
