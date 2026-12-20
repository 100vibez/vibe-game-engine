# REQ-AUDIO-016: A piece plays as one protected music source

| Field | Value |
|---|---|
| ID | REQ-AUDIO-016 |
| Area | Audio |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #939, step 3 of proposed ADR-0118 |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

The engine SHALL play the tracks of one piece together through one `AudioSource` in Music, with one musical voice per track.

## Rationale

A chord should survive a burst of effects intact. At `7e714a48`, `crates/vibe-audio/src/output.rs` counts playing and paused sources by entity. `crates/vibe-audio/src/limit.rs` protects Music. Counting every note as a new source would let admission change the arrangement.

## Acceptance criteria

1. Each named note starts that pitch with the track's instrument. `x` strikes at the instrument's own pitch. `.` continues the current envelope without retriggering or reviving an ended note. `-` starts its release and is silent on an idle track. A new note or hit replaces the previous one on that track, including its release, without a second sustained voice. Other tracks keep their timing. An instrument with a short hold may finish before the next step.
2. Starts and replacements respect the envelope continuity bound of REQ-AUDIO-009 criterion 3. Each note or hit draws a new variation seed in step order. For simultaneous starts, use the written track order of the first pattern in the play order throughout the piece, including muted tracks, even when later patterns list tracks differently. Holds, ends and bar separators draw none. A loop continues the sequence. A fixed play seed repeats the mix from the beginning. With variation enabled and no fixed seed, successive plays differ and replaying the same input repeats them under REQ-AUDIO-011. The same piece on two entities has independent play state.
3. The piece uses the ordinary output voice and Music gain and protection even for an explicit Effects setting. When the source group is Effects (including the default), report the Music override on the game thread once per distinct piece asset per game session, including across replays and multiple sources. Master and source volume, placement, speed, autoplay, stop, pause, resume and despawn behave as for file playback under REQ-AUDIO-001 to 003. Pausing freezes progression. A new play starts at the beginning. Muting does not pause.
4. One admitted piece uses exactly one slot under REQ-AUDIO-012, including while paused or all layers are muted. At capacity it displaces the weakest eligible effect with the usual fade. No effect can displace it. With only protected sources already occupying every slot, refuse the whole new piece without waiting or later retry. End or stop frees the slot under the usual source rules.
5. A fixed four-bar test piece at 128 beats per minute with a lead, bass and a drum layer entering at bar two starts and ends at silence, has finite samples and peaks above silence and below −1 dBFS at unity output gains. This limit applies to the fixture.
6. On the reference machine of `docs/systems/audio.md` (i7-9700K, Linux), mixing 32 simultaneous five-track pieces at unit speed must stay within a proposed quarter-core budget based on the measurements for REQ-AUDIO-012. For each workload below, median elapsed time less the empty mixer median must be at most 25% of the actual audio duration rendered.

## Verification

Planned `req_audio_016_*` tests through the offline output in `vibe-audio`.

- **1–3** — Compare isolated tracks and their sum with fixed seeds, short and long notes, rapid replacement, held and empty steps and both stereo channels. Check envelope levels separately from waveform changes. Replay with a second entity, varied seeds and source controls, including double speed, explicit Effects, default group and the warning count across two plays, two entities and a second asset. Reverse the written track order in a later pattern and check that each track retains its seed sequence. Compare successive loop variations across fixed-seed replays with a layer muted and restored.
- **4** — Extend `crates/vibe-audio/tests/voice_limit.rs` with four slots, a piece with more than four tracks, a paused piece, overlapping starts and an all-Music limit. Assert counts, complete mixes, fading, refusal and explicit replay.
- **5** — Fix instruments, levels and seed before measuring. Save the offline WAV, waveform and spectrogram under `target/`. Record the peak and inspect the drum entry, sustained notes and release for unexplained vertical bands or discontinuities. Keep the pictures and observations with implementation evidence.
- **6** — The feasibility study must pass before G3 acceptance. Extend the device-free measurement of `crates/vibe-audio/src/cost.rs` for the study. Use a quiet release build, 48 kHz, five runs each of 187 buffers of 512 frames, including a zero-source control. Mix through the full output. Test 32 independent pieces with all 160 tracks sounding, both sustained filtered oscillators and simultaneous repeated hits at 16 steps per second. Pin fixtures and seeds before measuring. Compare the per-voice cost of the supported instrument fixtures under the same conditions. If a different instrument is the most expensive, also run all 160 tracks with that instrument. Repeat the busiest arrangement with one five-track piece and 31 metal impacts. Every aggregate workload must pass. Record raw times, medians, per-buffer maxima and the net share of one core. Repeat on the implementation. This throughput check cannot prove glitch-free device delivery.

## Notes

Uses REQ-AUDIO-015 and 017. The proposed Music classification takes precedence over any source group setting for a piece. Confirm that exception at acceptance. A source limit alone cannot bound the cost of a large score. The quarter-core target follows the documented 20–24% for 32 metal impacts. A linear estimate from `docs/systems/audio.md` gives 160 × 0.5–2.4 ms per voice-second, or 80–384 ms per second (8–38.4% of one core), before sequencing and mixing. This is an extrapolation from individual voices. The upper estimate exceeds the proposed 25% budget. No piece cost has been measured here. A failure returns the proposal to G2 to lower the track cap or count tracks against the voice limit. Preserve the voice limit and existing file behaviour. Coordinate natural completion and interruptions with proposed REQ-AUDIO-013 (#948). Demo ownership of pause policy, cues and persisted Music volume stays with #910. Game pause need not pause the music source.
