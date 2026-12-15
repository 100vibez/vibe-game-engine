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

A game made with `Game`, started with the environment variable `VIBE_EDITOR_CHANNEL`, SHALL open no window, connect to the editor over the channel that the variable names, draw its frames at the size that the editor says into frames that it hands to the editor, and draw a new frame only after the editor has taken the last one.

## Rationale

Play showed the game in a window of its own (ADR-0028, ADR-0033), and a review of the editor found that this is what most hurts it next to shipped editors: they show the running game in their view of the scene. ADR-0076 keeps the game in a process of its own, so that a crash of the game is not a crash of the editor, and has it render into frames that the editor shows. Until this requirement the game owned its window and its swapchain (`crates/vibe-core/src/window_loop.rs`, `crates/vibe-engine/src/render/setup.rs`) and had no way to draw into anything else.

A frame that the editor never shows is work for nothing, and it takes the GPU from the editor; so the editor's frames pace the game.

## Acceptance criteria

1. With the variable set to the address and the key of an editor's listener, `Game::run` opens no window, connects, and says hello with the key and the version of the channel.
2. The game draws nothing before the editor has said the size of its Viewport; a size with no area is not one.
3. The game says which frames it made (`Frames`) before the first frame of a size, and says each frame that is ready (`Frame`). The editor can read the frame: it shows the scene from the scene's camera.
4. After a frame, the game draws no other frame until the editor has taken that frame (`Taken`); a `Taken` of another frame or set does not count.
5. A new size makes a new set of frames at that size, with the next number.
6. When the editor closes the channel, the game's loop ends, and the game removes the files of its frames.
7. Each message is one line of JSON, in the form of ADR-0103; the editor refuses a hello with another key or another version, and a value of the variable that is not an address and a key is refused with an error that names the variable.

## Verification

Unit tests in `crates/vibe-engine/src/editor_channel/tests.rs` and `crates/vibe-engine/src/editor_channel/play.rs`:

| Criterion | Test |
|---|---|
| 1, 3, 4, 5, 6 | `req_core_019_the_game_draws_frames_without_a_window_and_the_editor_receives_them` (needs a GPU; it returns early without one) |
| 2 | `req_core_019_nothing_is_drawn_before_the_editor_says_the_size` |
| 4 | `req_core_019_the_next_frame_waits_until_the_editor_took_the_last` |
| 6 | `req_core_019_the_game_sees_the_channel_closed_when_the_editor_drops_it` |
| 7 | `req_core_019_each_message_is_a_line_of_json`, `req_core_019_the_editor_knows_its_game_by_the_key_and_the_version`, `req_core_019_a_value_that_is_not_an_address_and_a_key_is_refused` |

## Notes

The editor's side, which shows the frames in the Viewport and sends the input, is in requirements of the editor. The input that the channel carries is REQ-INPUT-019.
