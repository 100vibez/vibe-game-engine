# REQ-AUDIO-020: The game can follow the current pattern and step safely

| Field | Value |
|---|---|
| ID | REQ-AUDIO-020 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio` |

## Requirement

The game SHALL be able to read a coherent position for each playing piece without either the game or the audio thread waiting for the other to exchange position or live controls.

## Rationale

A pattern may occur twice. The game must know which occurrence is playing. Reading a new pattern with an old step can give a position that never existed. The device may also be rendering ahead of the loudspeaker.

## Acceptance criteria

1. The position identifies the occurrence in the order, pattern and step of the most recently rendered source frame, starting at the first step. At a boundary all fields advance together, including at a loop. During the final release retain the last step. After an audio advance the game can observe that position or a newer one by its next update.
2. No current position is reported before the first rendered sample, while loading, on refusal or failure, or after stop, removal or completion has been observed by the game. A paused source keeps its last position. Restarting cannot expose the previous play's position.
3. Position and tempo, layer and transpose changes cross threads without locks or waiting for the peer. Neither side sees partial values. The audio thread performs no file access, parsing or allocation for this exchange. With one side suspended the other continues. Changes for one source or an earlier play cannot leak into another.

## Verification

Planned `req_audio_020_*` device-free tests and review in `vibe-audio`.

- **1–2** — Advance offline output to either side of known boundaries, including a return to a repeated pattern of a different length from its predecessor. Compare each update to REQ-AUDIO-017. Exercise loading, pause, release, refusal, failure, stop, despawn and immediate replay. Distinguish generated frames from frames already consumed by a listener.
- **3** — Exercise the control exchange concurrently with offline rendering, alternating distinct valid positions and settings on two pieces. Hold each side in turn at a test barrier outside the exchange. Require the other to finish a bounded batch before release, with a timeout to fail a stalled test. Check each observation against complete published values. Inspect every exchange path for locks, waits, allocation and I/O. Stress alone cannot establish their absence.

## Notes

Applies to REQ-AUDIO-016 to 019. Existing voice gains and speed cross threads in `crates/vibe-audio/src/voice.rs`. This requirement covers the new exchange only. G3 chooses the interface and synchronization. Document timing, controls and position in `docs/systems/audio.md` with implementation. Seeking and editor preview are outside #939.
