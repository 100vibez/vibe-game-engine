# REQ-DEMO-015: In the Archive, two plates need two boxes to open the way to the lever

| Field | Value |
|---|---|
| ID | REQ-DEMO-015 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)) |
| Crates | `vibe-demo` |

## Requirement

The Archive SHALL keep the way to its lever behind a door that two pressure plates open. The player SHALL be able to pass that door only while a box lies on each plate, carried there with its own carry.

## Rationale

The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md) describes the Archive's puzzle as "two plates need two boxes". Issue #911 asks for "two plates and two boxes that open the way to the lever".

The demo has the pieces already (`demo/game/src/components.rs`, `demo/game/src/puzzle.rs`):

- A `PressurePlate` is pressed while a body or the player is on it, and names its door.
- A `Door` opens while every plate that names it is pressed, and closes when one is not, at its speed.

So the player standing on one plate presses it as well as a box does. A level that lets the player stand on one plate, with a box on the other, and still reach the door before it closes needs only one box. That would make the puzzle the Courtyard's again. This requirement says what makes the second box necessary.

## Acceptance criteria

1. **The pieces.**
   - Between the entrance of the Archive and its lever there is one door, with exactly two plates that name it.
   - Before that door there are at least two boxes with a `Pickup`, and they can be carried onto the plates.
   - No box starts on a plate.
   - The plates, the boxes and the door are under `Gameplay`, with colliders of primitive shapes ([REQ-DEMO-003](REQ-DEMO-003.md)).
2. **No way round.** The lever can be reached from the entrance only through that door. No route past a wall, over the door frame or over the closed door is in reach of the player's jump, the step height of its controller and the size of its collider.
3. **One box is not enough.** Take a box on one plate and the player on the other, then the player leaving that plate. Shortest path means the shortest walk from any point where the player presses the plate to the far side of the doorway. The time of that walk at the player's walking speed is longer than the time the door takes to rise, from open, to the height that the player can reach with a jump from the floor. The same holds with the two plates swapped.
4. **One box, played.** With one box on one plate, a player who presses the other plate and then walks straight to the door at full speed does not reach the far side of the doorway. The door is closed, or above the player's jump, when the player gets there. This is tested from each plate.
5. **Two boxes.** With a box on each plate, the door opens, stays open, and the player walks through it to the lever.
6. **Boxes that the player carries.** Both boxes are carried onto the plates with the game's own carry and release. A box that the player still carries is not what keeps a plate pressed when the player passes the door.

## Verification

| Criterion | Test or check |
|---|---|
| 1, 2, 3 | `demo/game/tests/levels.rs` reads `Archive.vscene`: the door and its two plates, the boxes before the door and that none starts on a plate, the groups and colliders. For criterion 3 it bounds the shortest walk from each plate to the far side of the doorway, with the player's walking speed, and compares it with the time the door takes to rise to the player's jump height at its speed. For criterion 2 it checks the heights of the walls and of the door frame against the player's jump and step |
| 4 | Tests `req_demo_015_one_box_does_not_open_the_way_*` in `demo/game/tests/pieces.rs`, one for each plate. They drive the player with fixed steps and read where it is when the door has risen above its jump |
| 5, 6 | The recording of [REQ-DEMO-016](REQ-DEMO-016.md), criterion 6, which carries both boxes onto the plates with the carry and passes the door. Its checks read both plates as pressed by boxes while the player is in the doorway |

## Notes

**Why criterion 3 is a bound.** A playthrough shows only the routes that someone thought of. The bound in `levels.rs` covers every start on the plate, as REQ-DEMO-010, criterion 1, does for the climb of the Tower.

**Not decided here:** where the plates and the door are, how far apart, and the speed of the door. The level chooses them, and criterion 3 says what they have to give.

**A plate and an inactive body.** REQ-CORE-028 (proposed under #908) notes that a pressure plate in #911 must ignore an occupant that is turned off. Nothing on the Archive's plates is turned off by this requirement. If the level turns an entity off that can rest on a plate, the plate follows the decision of #908.

**Related.** The lever behind the door is [REQ-DEMO-014](REQ-DEMO-014.md).
