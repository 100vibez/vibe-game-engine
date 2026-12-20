# REQ-AUDIO-017: Steps stay on their samples through tempo changes and loops

| Field | Value |
|---|---|
| ID | REQ-AUDIO-017 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio` |

## Requirement

Every track of a piece SHALL advance on the same exact sample boundaries through changes of tempo, pattern transitions and loops.

## Rationale

Rounding the duration of each step separately accumulates an error. Repeating an already rounded pattern accumulates it again. The study in ADR-0118 checked a change from 120 to 137 beats per minute and a return to an earlier step.

## Acceptance criteria

1. Count stereo sample frames from zero at the first frame of the piece, before source speed changes. The first step starts at zero. Each later boundary is the nearest integer to the sum of all preceding exact step durations, with half frames rounded up. A duration is `60 × sample rate / (beats per minute × steps per beat)`. These boundaries hold throughout playback, with no reset after a fixed duration. Neither a pattern boundary nor a loop discards the fractional remainder. If the initial tempo gives less than one frame per step at the output rate, fail the play with a diagnostic before any sound.
2. A valid tempo change received during a step leaves its end fixed. The last valid change available before the next step starts gives that next step its duration, including at a loop. A change arriving after that start waits another step. A nonpositive, nonfinite or too-fast request leaves the previous valid setting intact. Tempo alone never retunes a note.
3. Play the ordered patterns from their first steps, including repeated occurrences. The source’s `looped` setting selects repetition. With looping enabled, the next step after the last is step zero of the designated occurrence. The introduction plays once. The current tempo persists. A hold across the join continues the same note. Without looping, release remaining notes at the final boundary and end after the last release. No extra step or silent gap is inserted.
4. The boundaries are independent of output block size and game frame rate for the same changes received at the same sample frames. A pause consumes no piece time.

## Verification

Planned `req_audio_017_*` tests in `vibe-audio` through offline output at 44,100 and 48,000 Hz at unit speed.

- **1–2** — Compare every onset to an independent rational sum. At 48 kHz and four steps per beat, request 137 halfway through the first step at 120. Expect starts at 0, 6000, 11255 and 16511. Include an initial tempo too fast for the output and an exact half frame (120 beats per minute and four steps per beat at 44,100 Hz give 5512.5 frames), changes on either side of a boundary, two requests in one step and invalid requests. Check frequency separately. Compare the rendered attack against the isolated note, including its initial zero sample.
- **3–4** — Use an eight-step order returning to step four with a repeated pattern and unequal pattern lengths. Check the first twelve steps and at least 100 loops against the same oracle. Also check the boundary calculation at an hour and a day of uninterrupted looping without writing a day of audio. Include simultaneous tracks, holds over the join, one-shot release, a pause, irregular read sizes and different game update intervals. Compare generated samples and step positions across runs.

## Notes

Uses REQ-AUDIO-015 and 016. Exact timing refers to the source timeline. Device buffering under REQ-AUDIO-008 and speed changes under REQ-AUDIO-002 affect when the listener hears it. Neither the control interface nor the clock representation is specified.
