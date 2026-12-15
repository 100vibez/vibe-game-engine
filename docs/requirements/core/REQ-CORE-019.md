# REQ-CORE-019: A game that the editor starts with its channel runs without a window and hands its frames to the editor, paced by the editor

| Field | Value |
|---|---|
| ID | REQ-CORE-019 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #859; ADR-0076, step 2; ADR-0103 |
| Crates | `vibe-engine`, `vibe-core` |

## Requirement

A game made with `Game`, started with the environment variable `VIBE_EDITOR_CHANNEL`, SHALL open no window, connect to the editor over the channel that the variable names, draw its frames at the size that the editor says into frames that it hands to the editor, never draw into a frame that the editor has, and have at most three frames that the editor has not shown.

## Rationale

Play showed the game in a window of its own (ADR-0028, ADR-0033), and a review of the editor found that this is what most hurts it next to shipped editors: they show the running game in their view of the scene. ADR-0076 keeps the game in a process of its own, so that a crash of the game is not a crash of the editor, and has it render into frames that the editor shows. Until this requirement the game owned its window and its swapchain (`crates/vibe-core/src/window_loop.rs`, `crates/vibe-engine/src/render/setup.rs`) and had no way to draw into anything else.

A frame that the editor never shows is work for nothing, and it takes the GPU from the editor; so the editor's frames pace the game, as a display paces a game in its own window. A game that waited for the editor to take each frame before it drew the next ran slower in the Viewport than in its own window (issue #882): 25 to 39 ms a frame against 21 ms. So the game draws ahead, as a swapchain that keeps two frames lets it, into slots of a ring that the editor does not have, and the GPU reads each frame back while the game runs the next (ADR-0103, "The pacing").

## Acceptance criteria

1. With the variable set to the address and the key of an editor's listener, `Game::run` opens no window, connects, and says hello with the key and the version of the channel.
2. The game draws nothing before the editor has said the size of its Viewport; a size with no area is not one.
3. The game says which frames it made (`Frames`) before the first frame of a size, and says each frame that is ready (`Frame`). The editor can read the frame: it shows the scene from the scene's camera.
4. The game starts a frame only into a slot that is neither being read back nor handed to the editor and not yet returned (`Taken`); a `Taken` of another set does not free a slot of this one.
5. The game starts a frame only while fewer than three of its frames are being read back or wait for the editor: after a frame and two more that the editor has not returned, it starts the next only when the editor returns one.
6. A new size makes a new set of frames at that size, with the next number.
7. When the editor closes the channel, the game's loop ends, and the game removes the files of its frames.
8. Each message is one line of JSON, in the form of ADR-0103; the editor refuses a hello with another key or another version, and a value of the variable that is not an address and a key is refused with an error that names the variable.

## Verification

Unit tests in `crates/vibe-engine/src/editor_channel/tests.rs` and `crates/vibe-engine/src/editor_channel/in_editor.rs`:

| Criterion | Test |
|---|---|
| 1, 3, 5, 6, 7 | `req_core_019_the_game_draws_frames_without_a_window_and_the_editor_receives_them` (needs a GPU; it returns early without one) |
| 2 | `req_core_019_nothing_is_drawn_before_the_editor_says_the_size` |
| 4 | `req_core_019_the_game_never_draws_into_a_frame_that_the_editor_has` |
| 5 | `req_core_019_three_frames_are_not_yet_shown_at_most` |
| 7 | `req_core_019_the_game_sees_the_channel_closed_when_the_editor_drops_it` |
| 8 | `req_core_019_each_message_is_a_line_of_json`, `req_core_019_the_editor_knows_its_game_by_the_key_and_the_version`, `req_core_019_a_value_that_is_not_an_address_and_a_key_is_refused` |

## Notes

The editor's side, which shows the frames in the Viewport and sends the input, is in requirements of the editor. The input that the channel carries is REQ-INPUT-019.
