# REQ-AUDIO-018: A named layer fades in or out without losing its place

| Field | Value |
|---|---|
| ID | REQ-AUDIO-018 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio` |

## Requirement

The game SHALL be able to change the gain of a named layer during play without a click or a restart of any track.

## Rationale

A drum part that joins the lead must enter on the beat the lead has reached. Starting it again or switching abruptly at a nonzero sample produces an audible discontinuity.

## Acceptance criteria

1. At play start each layer has unity gain. The gain multiplies all and only its tracks. At zero they are silent but still advance, including their envelopes and variation. Returning to unity restores the same samples as uninterrupted playback at the same position.
2. For targets from zero to one, move monotonically from the current gain without overshoot. Measure fade durations on the piece timeline before source speed changes. Reach the target within 19–21 ms for a full-range change. At double speed this takes half as long at the output. Between consecutive sample frames the gain changes by at most `1 / (0.019 × sample rate)` plus floating point rounding of at most 0.000001. Both channels use the same gain. A new target during a fade starts from the gain already reached.
3. A fractional target settles within 21 ms and stays within 0.00001 of the requested gain. The last valid target received before a sample frame applies from that frame. Unknown layers and gains outside zero through one or nonfinite gains leave the mix unchanged. Report an unknown layer once per distinct name per play on the game thread. Pausing freezes the fade. A loop does not reset it.

## Verification

Planned `req_audio_018_*` offline tests in `vibe-audio` at 44,100 and 48,000 Hz.

- **1** — Compare a fixed-seed drum and bass layer against the sum of the isolated tracks with an independent lead. Mute across a note and unmute midway through another. Compare the recovered samples with a never-muted run.
- **2–3** — Use a steady nonzero section of a reference voice to measure gain separately from waveform changes. Check both channels, first change, time to target, each increment, reversal halfway through, partial gain, loop and pause. Compare full fades at unit and double speed. Try an unknown name, check the warning count and try negative, greater than one and nonfinite gains. Subtract the unchanged lead before comparing. Inspect the layer entry in the REQ-AUDIO-016 recording.

## Notes

A linear 20 ms ramp would meet this target. The ADR-0118 prototype used exponential smoothing with a 20 ms time constant, covering about 63% of a full change in that time. Confirm the intended duration at acceptance. This control is independent of the existing source and group gains, including the demo settings of #910. The editor grid, mute and solo controls belong to #943.
