# REQ-EDITOR-297: The Inspector plays a selected recording on request

| Field | Value |
|---|---|
| ID | REQ-EDITOR-297 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1033, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1033#issuecomment-7897071343) |
| Crates | `vibe-editor`, `vibe-audio` |

## Requirement

The author SHALL be able to listen to the selected WAV or Ogg Vorbis recording in the Inspector without running the game.

## Rationale

Duration helps compare files but cannot tell two similar cues apart. The author needs to hear the selected recording without changing the scene.

## Acceptance criteria

1. Selection alone neither opens output nor starts playback. For a decoded recording, Play starts once from the beginning and offers Stop. Only one preview can sound. Stop or natural completion returns to Play. Tab reaches the named control with visible focus. A click or a fresh Space or Enter press activates it once. Holding the key cannot restart or stop playback.
2. Changing or clearing selection, closing or switching projects, refreshing or entering game Play cancels pending starts and stops sound. Once moves under REQ-EDITOR-276 are available, moving the selected file does the same. A late result cannot start even after the old path is reused. During game Play preview playback is unavailable with a reason.
3. Without output an attempt gives a visible accessible reason, leaves duration available and returns to idle. A later explicit attempt can retry. A missing, unsupported or undecodable file exposes the failure without an enabled Play control. Preview leaves scene contents, history, dirty state and asset files unchanged.

## Verification

The `req_editor_297_*` tests in `crates/vibe-editor/src/shell/recording/tests.rs` use offline output. They check fresh and repeated keys, playback from the first frame, completion and Stop, a failed open and retry, and cancellation of pending starts. The selection test in `crates/vibe-editor/tests/assets/inspection.rs` also covers a recording replaced by a corrupt file.

Full verification checklist (including follow-up checks):

- For 1 count opens, starts and rendered frames for mono WAV and stereo Ogg. Check the first samples, natural end, Stop, held keys, visible focus and silence after stopping. Listen to both recordings on a host with output to check actual start, Stop and end.
- For 2 exercise every cancellation during playback and with a delayed start, including a supported move once available. Check for no further preview frames and no restart on late completion or exit from game Play.
- For 3 refuse output, then allow it on retry. Inspect the accessible reason and duration. Check missing and corrupt files and an unsupported codec. Compare file bytes and scene history before and after.

## Notes

REQ-EDITOR-292 covers file details. REQ-AUDIO-001 and REQ-AUDIO-005 describe game behavior. The Sound label on MP3 or FLAC promises no additional decoder here. Coordinate editor output design with #943 at G3. Computed sound and pattern music remain with #943 and #939. ADR-0153 describes the recording output.
