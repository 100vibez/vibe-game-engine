# REQ-CORE-012: An event that a system sends reaches every reader once, and is then dropped

| Field | Value |
|---|---|
| ID | REQ-CORE-012 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Issue #252; decisions 3 and 4 of `docs/decisions/ADR-0012-ecs-border.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

The engine SHALL let a crate or a game add an event type to the app, SHALL deliver each event that a system sends to every system that reads the type, once, and SHALL drop it afterwards.

## Rationale

Parts of the engine are to meet through data (decision 4), and an event is the data for "this happened". `App` has no way to add an event type. The physics plugin creates the lists of its three event types by hand and nothing ever empties them (REQ-PHYS-014). A game has no events at all.

## Acceptance criteria

1. An event type is added to the app with one call, and from a `Game`. Adding it twice is the same as adding it once.
2. A system that reads the type in every frame gets each event once, whether it runs before or after the system that sends, and in whichever phase each of them is.
3. An event is dropped at most two frames after it was sent, counting the frames in which the fixed step ran. After 1000 such frames with events, the memory of the list is below a bound that does not depend on the number of frames.
4. An event that is sent in `FixedStep` reaches a reader in `Update` when the fixed step ran several times in the frame, and when it ran zero times in the frames after.
5. A reader in `FixedStep` gets each event once, whether the fixed step runs zero, one or several times in a frame.
6. A system that reads or writes an event type that was not added fails at the first update, with an error that names the type and the call of criterion 1.
7. The three event types of physics are added in this way.

## Verification

Tests named `req_core_012_*` in `crates/vibe-core/tests/events.rs`, with systems that record what they read over several frames, and with the length of each frame set by the test. Criterion 7 is a test of the same name in `crates/vibe-physics/src/plugin.rs`. The half of criterion 1 about `Game` is `Game::event`, which calls the same method.

## Notes

REQ-PHYS-014 asks the same for the events of physics. It is verified by the tests of this requirement together with its own.

Criterion 5 is the hard one: a list that is emptied once per frame loses events for a reader that did not run in that frame. It is met in this way: the lists are emptied at the start of a frame only when the fixed step has run since the last time. Criterion 3 was changed for it when this was implemented: it first said "two frames" with no condition, which cannot hold together with criterion 5. The cost: while the fixed step does not run, events are kept.

Criterion 6 is checked when the order of the systems of a phase is worked out, from what each system says it reads and writes.

An event is for many readers and for the next frames. A reaction that has to run at once, when a component is added or removed, is another thing, and no requirement asks for it yet.
