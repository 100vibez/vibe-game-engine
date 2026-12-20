# REQ-DEMO-014: The Archive's lever brings the power back once, and its lamps light one after another

| Field | Value |
|---|---|
| ID | REQ-DEMO-014 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)) |
| Crates | `vibe-demo` |

## Requirement

The demo's `Lever` SHALL turn the power on once, in the fixed step in which the player uses it. Each `PoweredLight` that it powers SHALL light after its own delay, and each door that it powers SHALL open. Before that, none of them SHALL give light or let the player through.

## Rationale

Level 2 of the demo, the Archive, is "indoors and dark": "a lever turns the power on and the lamps light up one after another" ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)). It shows "lights changed by the game". Issue #911 asks for two components of the demo: `Lever`, with the lights or doors that it powers, and `PoweredLight`, with its delay after the power comes on and its light when on. The editor adds both (ADR-0028).

The demo has `Player`, `Pickup`, `PressurePlate`, `Door` and `LevelExit` (`demo/game/src/components.rs`). A plate names its door with an `EntityRef`, and a door opens while every plate that names it is pressed. Nothing in the demo turns a light on or off. The fetched content has a power box for the lever and an industrial wall lamp for the lamps of the Archive (`scripts/fetch_demo_content.json`).

## Acceptance criteria

1. **The data.**
   - A `Lever` is on an entity with a collider that the player's ray for using things can hit.
   - A `PoweredLight` names its lever, and holds its delay in seconds, zero or more.
   - A door that the lever powers names the lever too.
   - Every such name resolves to an entity with a `Lever` in the same scene.
2. **In the editor.** The editor adds `Lever`, `PoweredLight` and what a powered door needs from Add Component (ADR-0028). It shows their fields with their kinds: an entity for a lever, a number for a delay. A scene saved by the editor and opened again has the same values.
3. **Using the lever.** The player uses the lever with the action Use, looking at it within the player's reach. The power comes on in the fixed step that does the use. A use from farther than the reach, or while looking past the lever, does nothing.
4. **Once.** A second use, at any later time, changes nothing and reports nothing. The power stays on until the level is loaded again.
5. **Before the power.** From the first frame of the level until its lamp lights, a lamp that a lever powers gives no light, casts no shadow and shows no glow. Its fixture is seen. A door that a lever powers stays closed until the power comes on.
6. **The order.** Each lamp lights in the first fixed step at or after the power's step plus its delay. It shows its light, its shadow and its glow in the picture of the next frame. Lamps with a longer delay never light before lamps with a shorter one.
7. **The fixed step.** The step in which each lamp lights is the same in two runs: one with frames of exactly one fixed step, and one with frames of 7 to 31 ms.
8. **Powered doors.** A door that the lever powers opens when the power comes on, as a door opens for its plates. With plates as well, it opens while the power is on and every one of its plates is pressed.
9. **Events.** The game reports the lever's use exactly once, in the fixed step in which the power comes on, with the lever entity and its position. It reports each lamp exactly once, in the fixed step in which it lights, with the lamp entity and its position. These are the events that the cues of the lever and of each lamp in REQ-DEMO-006 (proposed under #910), criterion 6, need.
10. **A new start.** Restart level loads the Archive again with the power off: every powered lamp unlit and every powered door closed, as on the first entry. This uses the restart of REQ-DEMO-005 (proposed under #909).

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels.rs` reads each `Lever`, `PoweredLight` and powered door of `Archive.vscene`: the collider of the lever, and that every name resolves to a lever of the scene and every delay is zero or more |
| 2 | A test of the editor that adds the components with the editor's commands, sets the fields, saves, opens the scene again and compares. The pull request that makes the Archive records the commands used |
| 3, 4, 9 | Tests `req_demo_014_*` in `demo/game/tests/pieces.rs` that drive the player with fixed steps: a use within reach, one from too far, one that looks past, and a second use. They read the step of the power and the events that are reported |
| 5, 6 | Tests `req_demo_014_*` with a GPU, which draw a lever and two lamps with different delays. They compare each frame with a control in which the unlit lamp is not there, and the first lit frame with a control in which the lamp was spawned lit |
| 6, 7, 8 | Tests `req_demo_014_*` in `pieces.rs`, with fixed steps and with frames of 7 to 31 ms: the step of each lamp and the opening of a powered door, with and without plates |
| 10 | The restart test of REQ-DEMO-005, once the Archive exists, reads the lamps and doors after the restart |

## Notes

**What #911 needs from #908.** A lamp that is unlit before the lever, and that lights while the game runs, is the case for which REQ-CORE-028 (proposed under #908) was written. Its own Notes leave the gameplay check of an initially inactive lamp, the "Archive power switch", to #908. This requirement does not settle any question of #908. The Archive needs:

- a lamp's light branch that is loaded with the level and is off before its first frame: no light, no shadow work, no glow, no sound and no physics events before the lever (REQ-CORE-028, criteria 1, 3 and 4, initial state);
- each lamp turned on in the step that this requirement gives it, in the picture of the next frame, as the same entity, with its light and shadow and no motion from before (REQ-CORE-028, criteria 1 and 3);
- an unlit lamp that costs no lamp work, so that the dark Archive is not paid for as if lit (REQ-CORE-028, criterion 4);
- the same again after Restart level.

The public interface, whether a branch that is off in the scene file is kept, and the loading decision of #908 are left to #908.

**The fixture stays.** The part that is turned on is the light and what glows, not the lamp's model. If the fetched lamp's glow is part of the material of its whole model, the level gives the lamp a separate glowing part. The pull request that makes the Archive records which.

**How a lamp names its lever.** Issue #911 asks for a `Lever` with a list of the entities it powers. The description of component types has no kind for a list of entities ([ADR-0028](../../decisions/ADR-0028-game-types-in-the-editor.md), "a list of entities ... not kinds yet"). Three ways remain:

- **Each target names its lever (proposed).** The lamp's `PoweredLight` and the powered door each hold one `EntityRef` to the lever, as a `PressurePlate` names its door. The lamps can stay under `Lighting` and the doors under `Gameplay` ([REQ-DEMO-003](REQ-DEMO-003.md)).
- **Children (not proposed).** The lever names one entity whose children are its targets, as the stops of [REQ-DEMO-009](REQ-DEMO-009.md) are. That moves lamps and doors out of the groups of REQ-DEMO-003.
- **A kind for a list of entities (not proposed).** It changes the engine's description of component types, and needs its own decision.

The names of the fields, and whether a powered door is a field of `Door` or a component of its own, are chosen in the design.

**Who does what:**

- The sounds of the lever and the lamps, and the ambience of the Archive, are REQ-DEMO-006 and REQ-DEMO-007 (proposed under #910).
- Restart level and the frame budget of a change of level are REQ-DEMO-005 (proposed under #909).
- The plates before the lever are [REQ-DEMO-015](REQ-DEMO-015.md), and the level as a whole is [REQ-DEMO-016](REQ-DEMO-016.md).
