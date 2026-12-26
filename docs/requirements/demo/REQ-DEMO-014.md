# REQ-DEMO-014: The Archive's lever brings the power back once, and its lamps light one after another

| Field | Value |
|---|---|
| ID | REQ-DEMO-014 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/911#issuecomment-7897068969) |
| Crates | `vibe-demo` |

## Requirement

The demo's `Lever` SHALL turn the power on once, in the fixed step in which the player uses it. Each `PoweredLight` that it powers SHALL light after its own delay. At the demo's fixed step of 1/60 s, with frames of at most 31 ms, each SHALL light in a frame of its own. Each door that it powers SHALL open. Before that, none of them SHALL give light or let the player through.

## Rationale

Level 2 of the demo, the Archive, is "indoors and dark": "a lever turns the power on and the lamps light up one after another" ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)). It shows "lights changed by the game". Issue #911 asks for two components of the demo: `Lever`, with the lights or doors that it powers, and `PoweredLight`, with its delay after the power comes on and its light when on. Both are registered so that the editor adds them (ADR-0028).

Before the Archive the demo had `Player`, `Pickup`, `PressurePlate`, `Door` and `LevelExit` (`demo/game/src/components.rs`). A plate names its door with an `EntityRef`, and a door opens while every plate that names it is pressed. The action Use releases what the player carries, and otherwise picks up the `Pickup` that a ray from the eye hits within reach (`demo/game/src/carry.rs`). At that point nothing in the demo turned a light on or off. The fetched content has a power box for the lever and an industrial wall lamp for the lamps of the Archive (`scripts/fetch_demo_content.json`).

## Acceptance criteria

1. **The data.** (headless)
   - A `Lever` is on an entity with a collider that the player's ray for using things can hit.
   - A `PoweredLight` is on the entity that carries the lamp's `PointLight` or `SpotLight`. It names its lever with one `EntityRef` and holds its delay in seconds, above zero.
   - The light that the lamp gives when lit is that light component, with the values that the editor set: its colour, intensity, range, angles and shadows.
   - A powered door also names its lever with one `EntityRef`.
   - Every such name resolves to an entity with a `Lever` in the same scene.
2. **In the editor.** (headless) The editor adds `Lever`, `PoweredLight` and what a powered door needs from Add Component (ADR-0028). It shows their fields with their kinds: an entity for a lever, a number for a delay. A scene saved by the editor and opened again has the same `Lever`, `PoweredLight` and powered door, the same names of levers and delays, and the same light components on the lamps.
3. **Using the lever.** (headless) The player uses the lever with the action Use, while it carries nothing, when the ray from its eye hits the lever's collider first, within the player's reach. The power comes on in the fixed step that does the use. These do nothing to the lever:
   - a use while the player carries something, which releases what it carries, as today;
   - a use from farther than the reach;
   - a use while something else is hit first.
4. **Once.** (headless) A second use, at any later time, changes nothing and reports nothing. The power stays on until the level is loaded again.
5. **Before the power.** (GPU) From the first frame of the level until its lamp lights, a lamp that a lever powers gives no light, casts no shadow and shows no glow, and its fixture is seen. Compare each frame with a control: the same scene, with the fixture and without the lamp's light and glowing part.
6. **The order.**
   - (headless) Each lamp lights in the first fixed step at or after the power's step plus its delay.
   - (headless) No two lamps of a lever light within two fixed steps of each other. At the demo's fixed step, 1/60 s, the engine's default, a frame of up to 31 ms holds at most two fixed steps, so each lamp lights in a frame of its own. A longer frame can hold more steps, and then REQ-CORE-028, criterion 1, applies the lamps of that frame together. This criterion does not cover frames longer than 31 ms.
   - (GPU) A lamp that lights in a fixed step of frame N is first seen in frame N + 1, with its light and glow, and with its shadow when it has a shadow map (criterion 8). Compare that frame with a control in which the lamp's light and glowing part are spawned lit in the same frame.
7. **The fixed step.** (headless) The lever is used in the same fixed step in two runs: one with frames of exactly one fixed step, and one with frames of 7 to 31 ms. Each lamp lights in the same step in both, and in the same frame order.
8. **Shadows.** (GPU) Every powered lamp is set to cast shadows. Once lit, it has a shadow map when the renderer gives it one: the maps go to the lights nearest the camera, and the other lights shine without shadows (`docs/rendering/shadows.md`). A lamp that has a map shows its shadow.
9. **Powered doors.** (headless) A door that the lever powers starts to open no later than the fixed step after the power's step, as a door opens for its plates. It does not wait for the lamps. It is fully open after its travel at its speed. With plates as well, it opens while the power is on and every one of its plates is pressed.
10. **Events.** (headless) The game reports the lever's use exactly once, in the fixed step in which the power comes on, with the lever entity and its position. It reports each lamp exactly once, in the fixed step in which it lights, with the lamp entity and its position. These are the events that the cues of the lever and of each lamp in REQ-DEMO-006 (proposed under #910), criterion 6, need.
11. **A new start.** (headless) Restart level loads the Archive again with the power off: every powered lamp unlit and every powered door closed, as on the first entry. This uses the restart of REQ-DEMO-005 (proposed under #909).

The checks marked "headless" run without a window, a GPU or fetched content. Those marked "GPU" need a GPU, not fetched content.

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels/archive.rs` reads each `Lever`, `PoweredLight` and powered door of `Archive.vscene`: the collider of the lever, the light component next to each `PoweredLight`, that every name resolves to a lever of the scene, and that every delay is above zero |
| 2 | `crates/vibe-editor/tests/game_components/archive.rs` runs a test that adds the components with the editor's commands, sets the fields and the light, saves, opens the scene again and compares. The pull request that makes the Archive records the commands used |
| 3, 4, 10 | Tests `req_demo_014_*` in `demo/game/tests/power.rs` that drive the player with fixed steps. They cover a use within reach, a use while carrying a box (the box is released, and the power stays off), a use from too far, one with another collider first in the ray, and a second use. They read the step of the power and the events that are reported |
| 5, 6, 8 | Tests `req_demo_014_*` in `demo/game/tests/power_pictures.rs` with a GPU; the workflow `Full tests` runs them on the software driver. They draw a lever, its fixtures and two lamps with different delays, with `IndirectLight::SkyOnly`, temporal anti-aliasing off and a fixed exposure, so that the history of probes does not enter. Each frame is compared with its control of criterion 5 or 6, and each channel of each pixel differs by at most one code value, as the picture controls of REQ-CORE-028 ask. The test reads which lamps have shadow maps |
| 6, 7, 9 | Tests `req_demo_014_*` in `power.rs`, with fixed steps and with frames of 7 to 31 ms, and the use in the same step: the step and the frame of each lamp, and the opening of a powered door, with and without plates |
| 11 | Pending #909. The restart test of REQ-DEMO-005 must read the lamps and doors after the restart |

## Notes

**The Archive and #908.** REQ-CORE-028 and this requirement were accepted together. A branch disabled in the scene file is omitted. A loaded lamp branch instead starts inactive before its first frame. The Archive needs the following behaviour.

- a lamp's light branch that is loaded with the level and is off before its first frame: no light, no shadow work, no glow, no sound and no physics events before the lever (REQ-CORE-028, criteria 1, 3 and 4, initial state);
- each lamp turned on in the step that this requirement gives it, and seen in the next frame, as the same entity, with its light and shadow and no motion from before (REQ-CORE-028, criteria 1 and 3). REQ-CORE-028 applies every request of a frame at the next frame boundary, which is why criterion 6 keeps two lamps two steps apart;
- an unlit lamp that costs no lamp work, so that the dark Archive is not paid for as if lit (REQ-CORE-028, criterion 4, which #908 checks with its counters);
- the same again after Restart level.

The public interface remains a design decision for #908.

**The fixture stays.** The part that is turned on is the light and what glows, not the lamp's model. If the fetched lamp's glow is part of the material of its whole model, the level gives the lamp a separate glowing part. The pull request that makes the Archive records which.

**How a lamp names its lever.** Issue #911 asks for a `Lever` with a list of the entities it powers, and for a `PoweredLight` with "its light when on". The maintainer accepted one reference per target and the light component on the lamp itself.

- The description of component types has no kind for a list of entities ([ADR-0028](../../decisions/ADR-0028-game-types-in-the-editor.md): "a list of entities ... not kinds yet"). So each target names its lever: the lamp's `PoweredLight` and the powered door each hold one `EntityRef` to the lever, as a `PressurePlate` names its door. The lamps can stay under `Lighting` and the doors under `Gameplay` ([REQ-DEMO-003](REQ-DEMO-003.md)).
- The light when on is the lamp's own light component (criterion 1), which the editor already sets. It is not a copy in `PoweredLight`.

The alternatives:

- **Children.** The lever names one entity whose children are its targets, as the stops of [REQ-DEMO-009](REQ-DEMO-009.md) are. That moves lamps and doors out of the groups of REQ-DEMO-003.
- **A kind for a list of entities.** It changes the engine's description of component types, and needs its own decision.

The names of the fields, and whether a powered door is a field of `Door` or a component of its own, are chosen in the design.

**Who does what:**

- The sounds of the lever and the lamps, and the ambience of the Archive, are REQ-DEMO-006 and REQ-DEMO-007 (proposed under #910).
- Restart level and the frame budget of a change of level are REQ-DEMO-005 (proposed under #909).
- The plates before the lever are [REQ-DEMO-015](REQ-DEMO-015.md), and the level as a whole is [REQ-DEMO-016](REQ-DEMO-016.md), which also sets the order of the lamps along the rooms.
