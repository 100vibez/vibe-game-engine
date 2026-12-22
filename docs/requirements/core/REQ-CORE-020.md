# REQ-CORE-020: On macOS a game in the editor's Viewport draws into IOSurfaces that the editor shows in place, and into frames through a file otherwise

| Field | Value |
|---|---|
| ID | REQ-CORE-020 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #860; ADR-0076, step 3; ADR-0137 |
| Crates | `vibe-engine` |

## Requirement

A game that the editor plays in its Viewport (REQ-CORE-019) SHALL, on macOS, when the editor offers IOSurfaces of the GPU on which the game draws, draw each frame into an IOSurface that the editor opens by a Mach port, without a copy, and say that a frame is ready only after its GPU has finished it; it SHALL never draw into an IOSurface that the editor shows or may still read. It SHALL make its frames through a file (ADR-0103) when IOSurfaces are not offered, cannot be made on that GPU, or are refused.

## Rationale

Frames through a file cost a copy into a buffer on the game's GPU, a write and a read of the file, and an upload on the editor's GPU for each frame: 1 ms in the game and 2 ms in the editor at the size of the Viewport (ADR-0103). ADR-0076 decided that on macOS the frames are textures that both processes share, passed by Mach port and not by the deprecated global id, with the file as the fallback for another GPU or another system. Two processes order nothing between their GPUs, so the editor must not read a frame that the game still draws, and the game must not draw into one that the editor still reads (ADR-0076, "Synchronising").

## Acceptance criteria

1. The editor says which kinds of frames it can open (`Stores`) before the first size; IOSurfaces carry the registry id of the editor's GPU and the name of its Mach service.
2. With IOSurfaces offered and the game drawing on the same GPU, the game makes a set of five IOSurfaces (`FrameStore::Surface`), sends their Mach ports to the editor's service with the key of the channel before it names the set, and draws into them. A frame drawn by the game's process arrives in the editor's texture with the same pixels.
3. The game says `Frame` only after its GPU finished the frame.
4. A frame that the editor shows in place (`Shown`) counts as shown and keeps its slot until the editor returns it (`Taken`); the game then has at most three frames that are not yet shown, as REQ-CORE-019 says.
5. The editor returns a frame shown in place only once the next was shown and its GPU finished the frames that read it.
6. A new size makes a new set of IOSurfaces of that size.
7. The game makes its frames through a file when IOSurfaces are not offered, when only a file is offered, when the editor's GPU is another, and after the editor refused a set (`Refused`).
8. The editor drops IOSurfaces that come with another key.
9. The messages are lines of JSON in the form of ADR-0137, of `CHANNEL_VERSION` 2 or later (version 3 adds `Edit`, ADR-0120).

## Verification

Unit tests in `crates/vibe-engine/src/editor_channel/surface_tests.rs` (macOS, with a GPU of Metal; they return early without a GPU) and `crates/vibe-engine/src/editor_channel/in_editor.rs`:

| Criterion | Test |
|---|---|
| 1, 2, 3, 5 | `req_core_020_frames_that_a_game_process_draws_arrive_in_the_editors_textures` (a second process of the test program is the game) |
| 2, 4, 6 | `req_core_020_the_game_draws_into_iosurfaces_that_the_editor_offers_and_resizes_them` |
| 4 | `req_core_020_a_frame_shown_in_place_is_shown_and_keeps_its_slot` |
| 7 | `req_core_020_frames_go_through_a_file_when_iosurfaces_are_not_offered_or_cannot_be_used`, `req_core_020_a_set_that_the_editor_refused_is_made_again` |
| 8 | `req_core_020_surfaces_of_another_key_are_not_opened` |
| 9 | `req_core_020_the_channel_names_the_iosurfaces_by_their_gpu` |

## Notes

The editor's side is REQ-EDITOR-256. Step 4 of ADR-0076 adds [REQ-CORE-029](REQ-CORE-029.md) on Linux and [REQ-CORE-030](REQ-CORE-030.md) on Windows.
