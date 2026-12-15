# REQ-AUDIO-009: A sound is computed from a description and a seed, the same on every machine, without clicks

| Field | Value |
|---|---|
| ID | REQ-AUDIO-009 |
| Area | Audio |
| Priority | Medium |
| Status | Verified |
| Source | Issue #937, step 1 of `docs/decisions/ADR-0118-sounds-computed-from-a-description.md` (study #930) |
| Crates | `vibe-audio` |

## Requirement

`vibe-audio` SHALL compute the samples of one voice from a description of a few numbers (a wave, a pitch with a slide, a jump and a vibrato, the duty of a square and its slide, an envelope, a resonant low-pass filter whose cutoff slides, a repeat and a volume) and a seed that draws a variation of the pitch, the slide, the length and the cutoff. The same description, seed and rate SHALL give the same samples on every machine, without a sound device. A computed sound SHALL start and end at silence and SHALL have no step of its envelope steeper than from silence to full in 1 ms. Every field of the description SHALL have a default.

## Rationale

The study of issue #930 proposes sounds that the engine computes when they play, a little different each time, instead of files that a script writes (ADR-0118). Its first step is the voice and its description, which later steps load from files and play. A seed that gives the same samples makes a run of a game repeatable and the voice testable; a level that jumps is heard as a click.

## Acceptance criteria

1. The same description and seed give the same samples; another seed gives other samples when the description varies or is noise; a description without variation and noise gives the same samples for every seed.
2. The samples of a fixed description and seed are a fixed sequence of bits, computed without the system's math library.
3. No envelope, also with times of 0, below 0 or not finite, changes its level by more than `1 / (0.001 × rate)` between two samples; its first and last levels are 0, and so are the first and last samples of a sound.
4. Without a filter, no sample is larger than the volume (at most 1). The jump, the pick-up and the explosion of the study stay below −1 dBFS for 20 seeds.
5. Each parameter has its measured effect: the pitch, the slide, the jump, the repeat and the vibrato give the frequencies they describe; the duty and its slide the share of a square that is high; the envelope the length and the levels; the volume the amplitude; the filter, its slide and its resonance what is let through; each wave its form; noise changes once a period; each variation stays within its range and changes what it varies.
6. A description deserializes from an empty object as the defaults, from some fields with the defaults for the others, and an unknown field fails.

## Verification

Unit tests in `crates/vibe-audio/src/synth/tests/` (they run for each pull request) and an integration test:

| Criterion | Test |
|---|---|
| 1 | `req_audio_009_a_seed_gives_the_same_samples_and_another_seed_others` |
| 2 | `req_audio_009_the_samples_of_a_seed_are_the_same_on_every_machine`; the math functions against the standard library in `synth/math.rs` |
| 3 | `req_audio_009_no_step_of_the_envelope_clicks`, `req_audio_009_a_sound_starts_and_ends_at_silence` |
| 4 | `req_audio_009_a_sound_without_a_filter_stays_within_its_volume`; `req_audio_009_the_effects_stay_below_their_peak_and_end_at_silence` in `crates/vibe-audio/tests/computed_sounds.rs` |
| 5 | The `req_audio_009_` tests of `crates/vibe-audio/src/synth/tests/parameters.rs`, one or two for each parameter |
| 6 | `req_audio_009_every_field_has_a_default_and_unknown_fields_fail` |

## Notes

Criterion 2 is checked on Linux, where CI runs: the test holds a hash of the samples. The voice uses only addition, multiplication, division and rounding, which IEEE 754 defines to the bit, and its own sine and power of two, so the hash holds on every system; a run on another system would show it.

Playing a description through `AudioSource` is issue #938 (`.vsound` files), music issue #939. The ignored tests of `computed_sounds.rs` write the three effects as WAV files and measure the processor time of a voice.
