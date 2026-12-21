# ADR-0132: A menu sends an event when its focus moves, and a game gives its own keys to the menus as commands

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#1042) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-16 |
| Serves | Issue #947, found by #928; [REQ-UI-009](../requirements/ui/REQ-UI-009.md) |
| Follows | [ADR-0029](ADR-0029-game-ui.md) (menus, "Input that a menu takes") |

## Context

ADR-0029 gave the menus one event, `MenuPressed`, and the state `MenuState`, which the engine writes when it changes. The two 2D examples, `platformer` and `sprite-game`, play a sound when the focus moves and let W and S move the focus besides the arrows. To do it, each:

- kept the focus of the last frame in a component of its own and compared it with `MenuState` in every frame (`hear_the_focus`);
- moved the focus with `MenuState::focus` from a system of the phase `Update`, after the menus had read the input, and made its menus not modal so that W and S reached that system;
- could not run that system in the phase `Input` before the menus: `do_scene_and_world_requests`, a system of the whole world, runs there between `WindowInput` and `MenuInput` with no group, so a game's system between the same two had no order to it, and the order check (REQ-CORE-011) failed.

What has to be decided: how the engine tells a game that the focus moved, and how a game's own keys reach the menus.

## Options considered

### 1. How a move of the focus is told

1. **An event**, `MenuFocusMoved`, with the menu, the button before, the button after and what moved it, sent once in the frame of the move.
2. **A flag of `MenuState`**, true in the frame in which the focus moved.
3. **Nothing new**: the game compares `MenuState` with the last frame, as the examples did.

**Recommendation: 1.** It is the form of `MenuPressed`, a game reads it as it reads that one, and it carries what a sound or a hint needs. A flag says less (not from where, not by what), and a system that runs before the menus in a frame would see the flag of the last frame. Option 3 is what the issue asks to remove.

### 2. How a game's keys reach the menus

1. **Commands**: the event `MenuCommand` (previous, next, press, back), which the menu in front does as the keys of the engine. A game sends it from a system of a public group, `MenuControls`, which runs before the menus in the phase `Input`.
2. **The focus, set by the game**: a system of the group calls `MenuState::focus` with the button it wants, and the engine tells a move when the focus differs from the one it last saw.
3. **Keys that the game binds**: a resource with the keys of the menus, to which a game adds W and S. No group is needed.

**Recommendation: 1.** The engine keeps the rules of the focus in one place: labels are skipped, the focus goes round from the last button to the first, Escape presses the button that `back` names. With option 2 each game copies them, and the engine has to keep a second focus to tell a move by the game from one it made itself. Option 3 serves keys only; a game with a gamepad of its own, touch or named actions sends commands from any of them. The group is also where a game's other input for the menus goes, and it removes the order check's failure.

`MenuState::focus` stays for a game that sets the focus directly, such as to the button of the last choice when a menu comes up; such a focus is not told as a move.

### 3. What moved the focus

The event says `MenuInputFrom::Keyboard`, `Mouse` or `Game`, and so does `MenuPressed`. When the keyboard and a command act in one frame, the keyboard is named. When the keys move the focus and the cursor moves it again in one frame, the mouse is named, and no event is sent when the focus is back where it was.

## Decision

- `MenuFocusMoved { menu, from, to, by }`, sent by the system of `MenuInput` once for each menu whose focus is on another button at the end of the frame. None when the menu comes up, when the game gives the focus, or when the focus stays.
- `MenuPressed` gets `by: MenuInputFrom`.
- `MenuCommand` with `Previous`, `Next`, `Press` and `Back`. The menus read the commands in every frame, also without a menu in front, so a command does not wait for a later menu.
- The group `MenuControls`, in the phase `Input`. `UiPlugin` runs `MenuInput` after it; `Game` runs `do_scene_and_world_requests` before it, so a menu of a scene loaded in the frame takes the commands of the frame.
- The examples send W and S as commands from `MenuControls`, play the sound of a move from `MenuFocusMoved`, and their menus are modal again.

## Public names

For the maintainer to choose:

- `MenuFocusMoved` with `menu`, `from`, `to` and `by`. Alternatives: `MenuFocusChanged`, `FocusMoved`.
- `MenuInputFrom` with `Keyboard`, `Mouse` and `Game`, and the field `MenuPressed::by`. Alternatives: `MenuInputSource`, `MovedBy`.
- `MenuCommand` with `Previous`, `Next`, `Press` and `Back`. Alternatives: `MenuMove`, `MenuKey`; `Up`/`Down` for `Previous`/`Next`.
- The group `MenuControls`. Alternatives: `BeforeMenus`, `GameMenuInput`.

None of them has a type of the ECS library in its signature.

## Consequences

- A game plays a sound for a move with a reader of one event, and gives any key or device of its own to the menus without knowing which menu is in front.
- A game's system in `MenuControls` added to an app without `Game` states `.after(WindowInput)` itself: nothing of `UiPlugin` runs between the two.
- Two commands of one kind in a frame count once, as two presses of a key in a frame do.
- Gamepads are still not in the engine (REQ-UI-003, Notes); a game that reads one sends commands.
