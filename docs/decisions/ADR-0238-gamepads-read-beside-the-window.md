# ADR-0238: Gamepads are read beside the window, and go the way of the keys

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-31 |
| Serves | REQ-INPUT-021, REQ-INPUT-022, REQ-INPUT-023. Issue #1708 |

## Context

The window library of the engine, `winit` 0.30, has no event for a gamepad on any system. A game that wants the degrees of a stick or a trigger gets nothing. The keys come through a chain that a gamepad needs too: only while the window has the focus (REQ-INPUT-018), in the recorder and the player (REQ-INPUT-013, REQ-INPUT-015), and the same for every system of a frame.

## Options considered

### What reads the device

1. **The interfaces of each system**, written by us: event devices on Linux, HID on macOS, the system's gaming interface on Windows. Three pieces of code, and a table of the buttons of every gamepad that is sold.
2. **`gilrs` 0.11.2** (Apache-2.0 or MIT). It reads all three, and its table is the community's list of controllers, under the zlib licence. It asks for no window and no loop of its own. 0.11.2 is the newest version on 2026-12-31. One person maintains it.

### How the reports come into the world

1. **A resource of its own**, written by a system that asks the library. The focus, the recorder and the player would each have to learn about it.
2. **As a `WindowReport`**, handed over by the window loop through its gate, although no window reported it.

### Who asks the library

1. **A system of the input plugin.** It would run in every test and in every program without a window, and a gamepad on the desk of a developer could change the result of a test.
2. **The window loop**, before each frame, through a function that the input plugin gives it.

## Decision

Option 2 of each.

- `gilrs` is used in one file, `crates/vibe-input/src/gamepad_source/device.rs`, and in the tests of that file. No public type of the engine names it, so it can be changed without a change in a game.
- `WindowReport` gets one variant, `Gamepad { pad, change }`. A recording keeps it as it keeps a key.
- The input plugin puts a function into the world (`InputPoll`). The window loop calls it before each frame, and before the window gets or loses the focus, so that what was pressed in another program does not count in the game. A program without a window does not do so by itself, and then opens no device. One that calls it, as the example `gamepads` does, opens them.
- The library's own dead zone is off. The game sets one (REQ-INPUT-022), and a recording has the values of the device, so that a later dead zone applies to an old recording too.
- At the start of the game, when the window gets the focus back, when a recording starts, and when one has ended, the reader says which gamepads there are and how their sticks and triggers stand. The library sends no event for a gamepad that was there before the game, and without this a trigger that is held through would read 0 until it moves.
- Where a stick or a trigger stands is a report of its own (`GamepadChange::Stands`), beside the one that it moved. Otherwise a gamepad that lies there with a held trigger would take the game out of the hand of the player each time the window gets the focus.
- That everything is let go of at a load, without a button that tells it, is a report too (`GamepadChange::LetGo`). Only a recording that is made while another one plays needs it: the load is not its own, so nothing else in its file says it.
- A recording starts without a gamepad, and the reader says in its first frame which there are. So the game that is recorded and the one that is played begin the same, and a button that was held before counts in neither.
- A button is named by its place (`South`, `East`, `West`, `North`), because what is printed on it differs from maker to maker.

## What the library brings with it

| System | It reads | Packages, beside `gilrs`, `gilrs-core`, `uuid`, `fnv`, `log` and `vec_map` |
|---|---|---|
| Linux | The event devices, and `libudev` for what is plugged in and out | `libudev-sys`, `inotify`, `nix`, `libc`. The program is linked to the `libudev` of the system |
| macOS | The HID manager of IOKit | `objc2-io-kit`, `objc2-core-foundation`. Only frameworks of the system |
| Windows | The gaming interface of the system | `windows` |

On Linux and macOS the library has a thread that sleeps until the system reports something. On Windows its thread asks every 8 ms. It is started before the first frame of a window, with a gamepad or without. The force feedback is on by default, and its thread wakes every 50 ms, 20 times a second, also when nothing shakes (read in its source). It is switched off, so that thread is never started.

## Levels of hardware

There is no level for this. Every level, the lowest too, reads gamepads in the same way: nothing of it is on the graphics card, and the work of a frame is to take the reports that have come in. A game without a gamepad has the thread above and asks once a frame whether there is something new. On an i7-9700K with Linux, dev profile, that question took 0.004 to 0.005 ms in the middle of all frames, with a gamepad or without. Three single frames took longer: 6 ms to open the library in the first one, 10 ms when a gamepad was plugged in, and 7 ms when it was removed. Each of these times is one question, up to its answer and before the gate and the update of the frame, in one run on one machine. They say what was seen, and set no bound for a frame.

## What is known to go wrong

Reports that are open in the tracker of the library for macOS on 2026-12-31: up and down of the left stick turned round (193), wrong buttons on gamepads that its table does not know (204), and single models that do not work, one of them only without a cable (173, 184). So:

- **The corrections are data of the game** (`GamepadLayout`, REQ-INPUT-023): which button is which, and which direction of a stick is turned round. The library takes lines for its table too, but reads its own table after them, so they cannot correct a gamepad that it has wrong. Only the environment variable `SDL_GAMECONTROLLERCONFIG` can, which it reads last, and which a player can set.
- **A missing gamepad is said.** When macOS does not let a program read a device, the library opens as if there were none, and only writes to the log. Its log is ours, both use `log`. When none was found 3 s after the first frame, one line of the log says so, as information and not as an error. Whether macOS asks for a permission for a gamepad alone is not known yet.

- **A trigger can be missing on an unknown gamepad.** A gamepad that is not in the table of the library is read by the codes of the system. On Linux many gamepads report their triggers as the axes Z and RZ. The library does not take these for triggers, since on others they are a stick, and the engine does not guess either: such a gamepad steers and its triggers give nothing. A line for the table in `SDL_GAMECONTROLLERCONFIG` puts it right.
- **A stick that is held when its gamepad is found reads 0 until it moves.** The library gives a value only when one has come.

**Tried so far:** no real gamepad on any system. The way through the library was tried on Linux with a gamepad that the kernel made for the test, with the numbers of a common model: every button, the cross, both sticks and both triggers came through, and it was seen to come and to go.

## Consequences

- A build on Linux needs the development package of `libudev`. The checks install it already.
- A game that matches every variant of `WindowReport` has to add one. A recording with a gamepad cannot be read by an older engine; an older recording can be read by this one.
- In a browser there is no gamepad yet: the library's handles there may not leave their thread, and a resource has to be able to. On phones and tablets the library reads none.
- A game that the editor plays in its Viewport has no window loop, so it gets no gamepad.
- Named actions and the menus of the engine do not know gamepads yet. `InputActions::pressed` takes the keyboard, the mouse and the touches as arguments, so a gamepad there changes calls in every game, and is a step of its own.
