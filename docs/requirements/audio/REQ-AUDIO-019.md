# REQ-AUDIO-019: A game transposes new notes without changing the beat

| Field | Value |
|---|---|
| ID | REQ-AUDIO-019 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio` |

## Requirement

The game SHALL be able to transpose the named notes of a playing piece in semitones independently of tempo and source speed.

## Rationale

Changing `AudioSource` pitch changes playback speed under REQ-AUDIO-002. A change of key needs a different result. A melody can rise an octave while the drum hits stay on the same samples.

## Acceptance criteria

1. Start untransposed. A note is an uppercase letter A through G, optionally one `#` or `b`, then one octave digit 0 through 9. Reject other spellings at load. Octaves change at C. Apply accidentals across octave boundaries, so B#3 equals C4 and Cb4 equals B3. A note sets its starting pitch in twelve-tone equal temperament with A4 at 440 Hz. A sharp raises one semitone and a flat lowers one. A transposition of n whole semitones multiplies the named pitch by `2^(n/12)` before instrument variation and the ordinary synthesis pitch limits. Accept whole semitones from −12 through +12 inclusive. A fractional, nonfinite or out-of-range request preserves the last valid setting. After variation and pitch modulation the synthesizer clamps the resulting pitch to 1 Hz through 0.45 times the sample rate (`crates/vibe-audio/src/synth/voice.rs`). A clamped note remains playable.
2. The latest valid setting received before a note starts applies to that note and later named notes on every track, including after a loop. A change replaces the previous setting. It does not retune a sounding or held note, change its release, move a step or affect an `x` hit at the instrument's own pitch.
3. A change on one source leaves a second source of the same piece unchanged. Resetting to zero restores the written pitches. A fresh play starts untransposed.

## Verification

Planned `req_audio_019_*` tests through `vibe-audio` offline output.

- **1** — Use an unmodulated sine with no variation. Compare A4 at −12, 0 and +12 to isolated 220, 440 and 880 Hz references. Check C0, B9, B#3, Cb4 and invalid lowercase, missing octave, double accidental and octave 10. Compare B9 raised an octave at 48 kHz to a 21,600 Hz reference. Compare a sharp and its equivalent flat, and a seeded varied instrument at a transposed pitch against the equivalent written note.
- **2–3** — Change twice during a held note before the next onset, try ±13, a half step and nonfinite values after +12, reset across a loop and replay. Check the held samples, release and simultaneous hits against unchanged controls. Compare all step boundaries to REQ-AUDIO-017 and the second source against a separate render.

## Notes

Applies to REQ-AUDIO-016. The instrument supplies timbre and envelope under REQ-AUDIO-009. Control names and representation are for design review.
