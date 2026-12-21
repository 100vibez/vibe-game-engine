# ADR-0024: Actions with a value, a cursor that the window holds, and bindings in a file

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#569) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-INPUT-008 to REQ-INPUT-012. Issue #564, item G5 of the [demo game plan](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/roadmap/demo-game.md) |

## Context

The demo game is a first-person game: walk with W, A, S and D, look with the mouse, jump, use, and Esc for a pause menu. `InputActions` (`crates/vibe-input/src/action.rs`) knows only whether an action is pressed. A game that walks reads four keys and computes the direction itself, and has to make the diagonal as fast as a straight line. A game that looks has to grab the cursor through the window of the window library (`WindowHandle::window`), and give it back when the window loses the focus. The bindings are in the code, so a player cannot change them. And `KeyCode` has 63 keys: a game cannot bind the number pad, Home or a key of punctuation.

Three shipped engines were looked at. They answer the same questions:

- **The value of an action.** In two of the three an action has a type of value; in one of these the types are a flag, one axis and two axes. A value comes from the keys through the binding: in one, a binding of four keys gives a vector, normalised by default; in the other, modifiers make a value of two axes from keys. In the third, actions are buttons, and two calls combine two or four actions into a value, with the diagonal at length 1; the motion of the mouse is not an action there.
- **Changes to a value.** One has processors that scale a value or invert an axis.
- **The cursor.** Two of the three have a setting that holds the cursor, and hold it again by themselves when the window gets the focus back.
- **The bindings.** One lists the keys of each action in a mapping of its own. One saves the bindings that a player changed as JSON over the defaults.

## Options considered

### The shape of a value

1. **Values from buttons.** Actions stay buttons. `axis` and `vector` take the names of two or four actions. A file has one action for each direction, and the motion of the mouse is read from `Mouse` and multiplied by the game.
2. **Values from bindings.** A binding gives a value: a key gives 1, two keys give an axis, four keys give a vector, the motion of the mouse gives its motion times a sensitivity. One action, "Move" or "Look", has all of them, and `axis` and `vector` take its name.

### Where the held cursor lives

1. **The game, as today**, through the window of the window library.
2. **`vibe-input`** holds what the game asks for, and `vibe-core` a second resource that a system of `vibe-core` gives to the window.
3. **`vibe-core`**, next to the window: one resource, a system that follows the focus and the keys from what the window reported, and a system that tells the window. `vibe-input` and the prelude give the same type.

### When the window gets the focus back

1. **The cursor is held again by itself.**
2. **The game asks again**, as the pointer lock of a browser does: the player clicks into the window.

### The syntax of the file

1. **JSON**, with `serde_json`, which is a dependency of the workspace.
2. **TOML**, with the crate `toml`, which `vibe-assets` uses but which is not a dependency of the workspace.

## Decision

Option 2 for the shape of a value, option 3 for the place of the cursor, option 2 for the focus, and JSON for the file.

- **A binding gives a value** (REQ-INPUT-009, REQ-INPUT-010). `InputBinding` gets `Axis { negative, positive }`, `Vector { up, down, left, right }` and `MouseMotion { sensitivity, invert_y }`. `InputActions::axis` and `InputActions::vector` give the value of an action, with x to the right and y up. The keys, buttons and touch of one action are added, and a sum longer than 1 is shortened to 1; the motion of the mouse is added after that, with no limit. So W with the up arrow is not faster than W, and a fast flick of the mouse is not cut. The value bindings do not make an action pressed: `pressed`, `just_pressed` and `just_released` read the buttons only, as before.
- **The cursor** is the resource `CursorGrab` in `vibe-core` (REQ-INPUT-011). `grab` holds it, `release` gives it back; it is also given back when the window loses the focus, and when a release key that the game set goes down. A system of the phase `Collect` tells the window: `Locked` first, `Confined` if the window refuses that, and the cursor hidden. A test checks the rules without a window, and the two calls of the window through a trait with a fake window.
- **A file of bindings** is JSON (REQ-INPUT-012), because a program writes it: the game writes its defaults, and later a menu of the game writes what the player chose. This is rule 1 of [ADR-0017](ADR-0017-file-formats.md), and it needs no new dependency. Each action that the file names takes its bindings from the file; the others keep those of the game. A missing or bad file changes nothing, and the reason goes to the log. The game names the file; the engine gives it no ending of its own, because no tool of the engine looks for it.
- **Every key** of the window library is a `KeyCode` (REQ-INPUT-008): 194, with the names of the window library, except that the letters stay `A` to `Z`.

The public names are for the maintainer to choose: `InputBinding::Axis`, `Vector` and `MouseMotion`, `InputBinding::is_button`, `ActionBindings::with_axis`, `with_vector` and `with_mouse_motion`, `InputActions::axis`, `vector`, `from_json`, `to_json`, `apply_file` and `write_file`, `BindingsError`, `CursorGrab` with `grab`, `release`, `is_grabbed`, `set_release_key` and `release_key`, and `KeyCode::ALL`.

## Consequences

- A game that walks and looks needs two actions and two calls, and a player can change both in a file.
- An action with keys of a value and buttons is pressed by its buttons only. A game that asks whether "Move" is pressed gets false, and has to ask for its value.
- `InputBinding` and `KeyCode` have more variants. A game that matched one of them without a wildcard does not compile until it has one. No code of the workspace did.
- An upgrade of the window library that adds keys adds variants to `KeyCode` too.
- Every `App` has two more systems, in `Input` and `Collect`, and the resource `CursorGrab`, also without a window. `Collect` had no system before.
- After the focus comes back the cursor is free until the game asks again. A game that wants it at once calls `grab` in each frame while it plays.
- Whether a real window holds the cursor is not checked by a test. It is a manual check on each system, as for the raw motion of REQ-INPUT-003.

## Not decided here

- Gamepads, and actions bound to the wheel or to a combination of keys.
- Processors beyond the sensitivity and the inverted y, such as a dead zone or a curve.
- A menu that rebinds a key in the game. The file and `write_file` are what it needs.
- Recording and playing back input (item G15 of the plan).
