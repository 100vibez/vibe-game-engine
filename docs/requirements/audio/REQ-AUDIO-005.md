# REQ-AUDIO-005: Without a sound device the engine runs, plays nothing and says so once

| Field | Value |
|---|---|
| ID | REQ-AUDIO-005 |
| Area | Audio |
| Priority | Critical |
| Status | Verified |
| Source | Issue #574; ADR-0027 |
| Crates | `vibe-audio` |

## Requirement

When there is no sound output, the engine SHALL run as with one, play nothing, and say so once in the log. An app without sound sources SHALL not open the output.

## Rationale

CI and some machines have no sound device. A game must not stop there, and its log must not fill with the same message in every frame. An app that plays no sound, such as a tool or a test, has no reason to open the device.

## Acceptance criteria

1. With no output, sources that start by themselves and sources that the game plays do not play, the output has no sound, and the app runs on.
2. The log says once that no sound is played, however many sources and frames there are.
3. With the default output, the engine opens the device or, without one, has no output; either way it runs.
4. The output is opened when the first `AudioSource` appears, and not before.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_audio_005_without_an_output_nothing_plays_and_the_log_says_so_once` in `crates/vibe-audio/tests/no_output.rs` |
| 3 | `req_audio_005_the_default_output_is_the_device_or_none` in `crates/vibe-audio/tests/device.rs` |
| 4 | `req_audio_005_an_app_without_sounds_does_not_open_the_output` in `crates/vibe-audio/tests/no_output.rs` |

## Notes

The test of criteria 1 and 2 chooses no output (`AudioOutputKind::Off`), which takes the same path as a device that cannot be opened. The test of criterion 3 opens the device of the machine that runs it, with a sound of volume 0.
