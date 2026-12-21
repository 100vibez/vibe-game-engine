# REQ-DEMO-009: The Tower's platform travels between its stops and carries the player

| Field | Value |
|---|---|
| ID | REQ-DEMO-009 |
| Area | Demo |
| Priority | High |
| Status | Accepted |
| Source | [Issue #912](https://github.com/100vibez/vibe-game-engine/issues/912), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/912#issuecomment-7897068020) |
| Crates | `vibe-demo` |

## Requirement

The demo's `MovingPlatform` SHALL move a kinematic body in the fixed step along its stops, at its speed, with its wait at each stop. A player standing on the platform SHALL ride it from stop to stop without sliding off or sinking in.

## Rationale

Level 3 of the demo, the Tower, is climbed partly by riding a moving platform. The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md) lists `MovingPlatform` (its stops) among the demo's components and "a kinematic platform" among what the level shows. Issue #912 asks for:

- the platform's stops, speed and wait;
- a player who rides it "up, down and sideways, without sliding off or sinking in".

[ADR-0025](../../decisions/ADR-0025-character-controller.md) leaves moving platforms undecided. The thresholds below come from the engine's defaults and from first measurements on #912. Those measurements are preliminary and are not acceptance.

## Acceptance criteria

1. **The platform.** A `MovingPlatform` is on an entity with a body that is kinematic by position and a collider that the player can stand on. It is not on any other entity.
2. **The data.** A `MovingPlatform` holds:
   - its stops: an `EntityRef` to an entity whose children, in their order, are the stops, at their positions in the world;
   - its speed in metres per second, above zero;
   - its wait at each stop in seconds, zero or more.

   It has at least two stops, every stop resolves to an entity of the scene, no two stops in a row are at the same place, and its wait is not negative.
3. **In the editor.** The stops, the speed and the wait are set in the editor: the fields in the Inspector, and the stops as children in the Hierarchy. The scene is saved by the editor. When the editor opens the scene again, they have the same values and the same order.
4. **The route.** The platform goes from its first stop to its last in order, then back in reverse order, and repeats. It travels in a straight line at its speed between two stops, and waits at each stop, including the first and the last.
5. **The stops.** At each stop, the platform's position is within 1 mm of the stop. It stays there for its wait, give or take one fixed step.
6. **The fixed step.** The platform moves only in the fixed step. At any fixed step its position is the same within 1 µm in two runs, one with frames of exactly one fixed step and one with frames of 7 to 31 ms.
7. **Departures.** The game reports each departure from a stop exactly once, in the fixed step in which the platform leaves the stop, with the platform entity and the stop. A wait, continued motion and an arrival report no departure. This is the event that the platform's sound of REQ-DEMO-006 (proposed under #910) criterion 6 needs.
8. **Riding while standing.** Each of these is a case of its own: a platform that goes up, one that goes down and one that goes sideways. A player who stands on it without input from one stop to the next meets all of these in every fixed step:
   - it is grounded, on the platform's collider;
   - its horizontal position relative to the platform changes by no more than 0.02 m over the trip;
   - the gap between the bottom of its collider and the top of the platform's collider stays between 0 and 0.05 m.
9. **Riding while walking.** A player walks with nothing in its way on a platform that moves (up, down and sideways, each a case). In every fixed step, take the player's horizontal displacement minus the platform's horizontal displacement. It differs from `CharacterMotion::walk` × the step, as a vector, by no more than 5 % of the walking speed × the step. The player stays grounded on the platform's collider until its own collider leaves the top of the platform.
10. **The speed.** The Tower's platforms travel at no more than 1.0 m/s.

## Verification

| Criterion | Test or check |
|---|---|
| 1, 2, 10 | `demo/game/tests/levels.rs` reads each `MovingPlatform` of `Tower.vscene`: its body type and collider, its stops resolved to entities, their count and places, its speed and that its wait is not negative |
| 3 | A test of the editor that sets the fields and the stops with the editor's commands, saves, opens the scene again and compares. The pull request that makes the Tower records the commands used |
| 4–7 | Tests `req_demo_009_*` in `demo/game/tests/pieces.rs`. They drive a platform with fixed steps and with frames of 7 to 31 ms, and read its position, its waits and the departures that are reported |
| 8–9 | Tests `req_demo_009_*` in `demo/game/tests/pieces.rs`, one for each direction, standing and walking. Each step they check the state of the player's controller, its position relative to the platform and the gap between the colliders. For walking, they compare the player's horizontal displacement minus the platform's against `CharacterMotion::walk` × the step |

## Notes

**Before implementation.** The engine's character controller must carry a character on moving kinematic ground. That capability is a separate issue, #1143, and it is not part of this requirement.

**The stops as children.** The description of component types ([ADR-0028](../../decisions/ADR-0028-game-types-in-the-editor.md)) has a kind for one entity, one vector or a list of numbers, but none for a list of entities or a list of points. Two ways remain:

- **Children (proposed).** The stops are the children of one entity that a single `EntityRef` names. The editor shows and orders them in the Hierarchy today.
- **List kinds (not proposed).** A kind for a list of entities or of points would change the engine's description of component types, and it needs its own decision.

**Where the thresholds come from:**

- **0.02 m** is the default skin of the character controller (ADR-0025).
- **0.05 m** is the skin plus the one fixed step (1/60 s) that the character trails a platform moving at 1 m/s, which is 0.0167 m, rounded up. The first measurements on #912 for rising and falling platforms at 1 m/s gave gaps of 0.0033 to 0.0367 m.
- **1.0 m/s:** above about 1.2 m/s at 60 Hz, the same measurements showed the character overlapping a rising platform.
- **5 %** is a proposed margin.

**Alternative route.** The route could go round in a loop instead of back and forth. The route goes back and forth because a stop at each end needs no return path.

**Related.** The change of scene at the top is [REQ-DEMO-011](REQ-DEMO-011.md).
