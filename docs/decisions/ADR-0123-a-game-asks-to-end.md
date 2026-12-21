# ADR-0123: A game asks to end with a resource, and every loop ends after that frame

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#984) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | [REQ-CORE-024](../requirements/core/REQ-CORE-024.md). Issue #945, found by #928 |

## Context

Checked on `develop` at 999e14ab:

- `App::run` (`crates/vibe-core/src/app.rs`) starts the window loop (`window_loop.rs`), which ends only when the window reports that it is to be closed. No system could end it.
- The platformer and the sprite game set a resource of their own, `QuitAsked`, on Quit; a plugin that only their `main` added, `EndOnQuit`, called `std::process::exit(0)` in the next system. The program ended in the middle of the frame: no destructor ran, so the sound device was not closed and nothing could be saved.
- A game in the editor's Viewport runs the loop of `crates/vibe-engine/src/editor_channel/play.rs` instead, without a window, until the editor closes the channel. When the program of a game ends, the editor already reports "The game ended" and leaves Play, as Stop does (`finish_play` in `crates/vibe-editor/src/session/game.rs`).
- `Plugin` has one method that does work, `build`. There is no step at the end of an app. The output of the sound device is the resource `AudioOutput` of `vibe-audio`, which closes the device when it is dropped.
- No loop without a window ran more than one frame at a time: a test calls `App::update`.

## Options considered

### How a system asks

| Option | How a game writes it | For | Against |
|---|---|---|---|
| **A. A resource of `vibe-core` that every `App` has: `EndRequest`, with `ask()` and `is_asked()`** | `fn quit(mut end: ResMut<EndRequest>) { end.ask(); }` | One call; a later system of the same frame, and a test after `App::update`, read it as state; nothing to add to the app | A resource that is set once and never cleared |
| B. An event that a system sends | `ends.send(EndOfApp)` | Fits the other messages between systems | The loop has to look into the list of an event outside the schedule; a test reads a count of events; the list drops it after two rounds |
| C. A command | `commands.end_app()` | Short | A new method on the commands of the border to the ECS library; it takes effect only when the commands are applied |

### What ends, and where

| Option | For | Against |
|---|---|---|
| **1. The frame that asks runs to its end, including the picture; no frame follows** | Every system of the frame runs, whatever its order to the one that asks; the last picture is drawn | One more picture after Quit |
| 2. The rest of the frame is skipped | Ends sooner | Systems after the one that asks do not run, which is what `std::process::exit` did |

### At the end of the app

| Option | For | Against |
|---|---|---|
| **a. No step of its own: the world is dropped when `run` returns, and a system that has work before the end runs after the one that asks, in that frame** | No new part of `Plugin` or `App`; the sound device is closed by its drop | A plugin cannot run a system after the last frame |
| b. Systems that run once at the end, `App::add_end_system`, as startup systems run at the start | A place for saving and closing | No user of it yet: no plugin of the engine needs one |

### The exit code

| Option | For | Against |
|---|---|---|
| **i. None: `App::run` returns nothing, and the program ends with 0** | Nothing changes for `main` | A tool that ends a game with a failure has no code to give |
| ii. `EndRequest::ask_with_code(u8)` and `App::run` returns `ExitCode` | A failure can be told | Every `main` that wants it changes; no user yet |

### Without a window, and in the editor

- **Without a window**: `App::run_without_window(&mut self)` runs frames until a system asks to end, and keeps the app, so that a test reads its world. `App::update` does not read the request.
- **In the editor's Viewport**: the loop of the game ends after the frame that asks, and the program ends with 0. The editor sees the channel close and the program end, says "The game ended" and leaves Play, as Stop does. The other choice, that the game stops and the editor keeps Play with a stopped picture, would need a new message of the channel and a new state of Play, for no use that is known.

## Decision

A, 1, a and i, with `App::run_without_window` and the Viewport as above. `App::end_asked()` reads the request for the loops and for tests.

The names are choices for the maintainer:

| Now | Other choices |
|---|---|
| `EndRequest` | `AppEnd`, `Ending`, `EndOfApp` |
| `EndRequest::ask`, `EndRequest::is_asked` | `request` / `is_requested`, `end` / `is_ending` |
| `App::run_without_window` | `App::run_headless`, `App::run_until_end` |
| `App::end_asked` | none: the loops read the resource |

`EndRequest` is not in the prelude of `vibe-engine`; a game writes `vibe_engine::core::EndRequest`.

## Consequences

- Quit of the platformer and of the sprite game asks through the engine; `QuitAsked`, `EndOnQuit` and `std::process::exit` are gone from both.
- After Quit the program returns from `main`: destructors run, and the sound device is closed by the drop of `AudioOutput`. The sound of the button that Quit plays is cut off at once, as before.
- `App::new` inserts one more resource.

## Not decided here

- An exit code (option ii) and systems at the end (option b), until a game or a plugin needs them.
- What the close button of the window does: it ends the loop between two frames, as before, and does not set the request.
