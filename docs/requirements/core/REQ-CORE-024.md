# REQ-CORE-024: A game can ask to end, and the app ends after that frame

| Field | Value |
|---|---|
| ID | REQ-CORE-024 |
| Area | Core runtime |
| Priority | High |
| Status | Implemented |
| Source | Issue #945, found by #928 (the platformer's menus and sounds); `docs/decisions/ADR-0123-a-game-asks-to-end.md` (Proposed) |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

A system SHALL be able to ask the app to end. The frame in which it asks SHALL run to its end, no frame SHALL follow, and the loop that runs the frames SHALL end: in a window, the window closes and `App::run` returns.

## Rationale

A game could not close its window or end the app. The Quit of the platformer and of the sprite game called `std::process::exit` from a system that only their `main` added, so the program ended in the middle of a frame: no destructor ran, sounds were cut off, and nothing could be saved.

## Acceptance criteria

1. A system asks to end with one call on a resource of `vibe-core` that every `App` has.
2. An app without a window that asks to end in frame N runs exactly N frames, and its loop returns.
3. Every system of the frame in which the request is made runs, among them the systems after the one that asked in the same phase and the systems of later phases. A system that runs after the one that asked sees the request.
4. With a window, the loop runs no frame after the one that asked, closes the window, drops the world and returns from `App::run`.
5. A game in the editor's Viewport that asks to end ends after that frame, without the editor closing the channel; the editor sees the channel close.
6. An app in which no system asks runs on: the request is not made by itself.
7. Quit in the title menu of the platformer and of the sprite game asks to end through the engine, with the keys and with the mouse; neither game calls `std::process::exit`.

## Verification

Tests named `req_core_024_*`: in `crates/vibe-core/src/app/tests.rs` for criteria 2, 3 and 6, and in `crates/vibe-engine/src/editor_channel/tests.rs` for criterion 5. Criterion 1 is the doc test of `EndRequest`. Criterion 7 is `the_mouse_starts_the_level_and_quits` and `req_core_024_quit_by_the_keys_asks_to_end` in `examples/platformer/tests/play/menus.rs`, and `the_mouse_starts_the_game_and_quits` and `req_core_024_quit_by_the_keys_asks_to_end` in `examples/sprite-game/tests/play/menus.rs`. Criterion 4 is checked by running a game with a window by hand; the pull request says who did it.

## Notes

**As built.** The resource is `EndRequest`, with `EndRequest::ask` and `EndRequest::is_asked`; `App::new` inserts it. `App::end_asked` reads it, and the three loops read that after each frame: the window loop of `App::run`, `App::run_without_window`, and the loop of a game in the editor's Viewport. `App::update` does not read it, so a test runs as many frames as it calls. Nothing takes the request back.

When the window loop ends, the app is dropped, with the window and every resource of the world: the output of the sound device closes there. A plugin has no step of its own at the end. A game that has work to do before the end, such as saving, does it in a system that runs after the one that asks, in the same frame.

In the editor's Viewport the program of the game ends with the exit code 0. The editor already leaves Play when the program of the game ends, as Stop does, with the notice "The game ended" (`finish_play` in `crates/vibe-editor/src/session/game.rs`); nothing changed in the editor.

The app has no exit code: `App::run` returns nothing, and a game that ends this way ends with the exit code 0.
