# REQ-EDITOR-256: On macOS the Viewport shows the frames of the game in place, as IOSurfaces that the game shares with the editor's GPU

| Field | Value |
|---|---|
| ID | REQ-EDITOR-256 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #860; ADR-0076, step 3; ADR-0137 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

On macOS with Metal, the editor SHALL offer the game in its Viewport IOSurfaces of the GPU that draws the Viewport, show the game's frames from them without a copy, and return each to the game only when its GPU no longer reads it; when the frames cannot be opened or shown, it SHALL refuse them, and show the frames that the game then makes in a file.

## Rationale

Frames through a file cost the editor a read and an upload of each frame, 2 ms at the size of the Viewport, on the thread that draws its interface (ADR-0103). ADR-0076 decided that the editor shows the game's frames as textures that it shares with the game where the system allows it.

## Acceptance criteria

1. The window gives the session its GPU (`set_game_gpu`) before Play, and the session offers IOSurfaces of that GPU when the game says hello; the session names no GPU interface (REQ-EDITOR-001).
2. The Viewport shows the frames of a game made with the engine as IOSurfaces (`game_frames_shared`), at the size of the Viewport, and again after the Viewport changes its size.
3. A frame shown in place is marked `Shown` and returned with `Taken` once the next frame was shown and the GPU finished the editor's frames that read it; when the game makes a new set, the frames of the set before are returned.
4. IOSurfaces that cannot be opened or shown are refused (`Refused`), with a line in the log and no notice; the frames that follow come through a file.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_256_the_viewport_shows_the_frames_of_an_engine_game_in_place` in `crates/vibe-editor/tests/play_game/shared_frames.rs` (macOS, needs a GPU), `req_editor_001_session_code_names_no_window_or_gpu_api` |
| 3 | `req_core_020_frames_that_a_game_process_draws_arrive_in_the_editors_textures` and `req_core_020_the_game_draws_into_iosurfaces_that_the_editor_offers_and_resizes_them` in `crates/vibe-engine/src/editor_channel/surface_tests.rs`, and inspection of `crates/vibe-editor/src/session/viewport_game.rs` |
| 4 | Inspection of `crates/vibe-editor/src/session/viewport_game.rs`; the game's side of the fallback is REQ-CORE-020, criterion 7 |
