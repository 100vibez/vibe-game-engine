# REQ-DEMO-015: In the Archive, two plates need two boxes to open the way to the lever

| Field | Value |
|---|---|
| ID | REQ-DEMO-015 |
| Area | Demo |
| Priority | High |
| Status | Verified |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/911#issuecomment-7897068969) |
| Crates | `vibe-demo` |

## Requirement

The Archive SHALL keep the way to its lever behind a door that two pressure plates open, and that the player passes with a box resting on each plate. A player who stands on one plate, with a box on the other, SHALL NOT get through the doorway by leaving the plate and going for the door.

## Rationale

The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md) describes the Archive's puzzle as "two plates need two boxes". Issue #911 asks for "two plates and two boxes that open the way to the lever".

The demo has the pieces already (`demo/game/src/components.rs`, `demo/game/src/puzzle.rs`, `demo/game/src/lib.rs`):

- A `PressurePlate` is pressed while any collider that is not a sensor is on its top: a box, a carried box, or the player.
- A `Door` opens while every plate that names it is pressed, and closes when one is not, at its speed. In each fixed step the doors move before the plates are felt again, so a door follows its plates one fixed step late.

So the player standing on one plate presses it as well as a box does. A level that lets the player stand on one plate, with a box on the other, and still get into the doorway before the door closes needs only one box. That would make the puzzle the Courtyard's again. This requirement says what makes the second box necessary.

## Acceptance criteria

1. **The pieces.** (headless)
   - Between the entrance of the Archive and its lever there is one door, with exactly two plates that name it.
   - Before that door there are at least two boxes with a `Pickup`, and they can be carried onto the plates.
   - No box starts on a plate.
   - The plates, the boxes and the door are under `Gameplay`, with colliders of primitive shapes ([REQ-DEMO-003](REQ-DEMO-003.md)).
2. **A door that blocks.** (headless) The door's open offset is straight down, so that it rises into the doorway as it closes. At every height on its way, its collider spans the width of the doorway and leaves no gap at its sides or under it that the player's collider fits through. So, once its top is higher than the player can clear, it blocks the doorway until it is closed.
3. **No way round.** (headless) The lever can be reached from the entrance only through that doorway. Take the player's jump, the step height of its controller and the size of its collider, from the floor or from the top of any box placed anywhere before the door. No route past a wall, over the door frame or over the closed door is in reach.
4. **One box is not enough: the bound.** (headless) Take a box on one plate and the player pressing the other, and let the player leave in fixed step *s*.
   - The door begins to close no earlier than step *s* + 1, the step late of the Rationale.
   - It is blocked (criterion 2) from the first step in which its top is higher than the player can clear. That height is the highest of:
     - a jump from the floor;
     - a jump from the top of the second box, placed anywhere within reach of the doorway;
     - the step height of the controller.
   - The earliest step in which the player's collider can touch the doorway's near face is reached by the fastest approach: walking or jumping, from any point at which the player presses the plate, at the player's largest horizontal speed.
   - That earliest step is later than the step in which the door is blocked. The same holds with the two plates swapped.
5. **One box is not enough: played.** (headless) With one box on one plate, the player presses the other and then goes for the doorway. In each of these cases, the player's collider does not enter the doorway before the door is blocked:
   - walking straight at full speed;
   - jumping at full speed;
   - stepping onto the second box, placed in front of the doorway, and jumping from it.

   Each case is tested from each plate.
6. **Two boxes.** (headless) With a box on each plate, and the player on neither, the door opens and stays open, and the player walks through it to the lever.
7. **Boxes that stay.** (headless) A box released at rest on a plate stays on it, and the plate stays pressed, for at least 10 s with nothing else moving. The plates are level, and nothing in the level pushes a box off them.

## Verification

| Criterion | Test or check |
|---|---|
| 1, 2, 3, 4 | `demo/game/tests/archive_plates/geometry.rs` reads `Archive.vscene`: the door and its two plates, the boxes before the door and that none starts on a plate, the groups and colliders, and the heights of the walls and of the door frame. For criterion 2 it reads the door's offset and compares the door's collider with the doorway. For criterion 4 it computes, for each plate, the earliest step of contact with the doorway's near face and the step in which the door is blocked, from the player's controller and the door's speed and offset, and checks the order |
| 5 | Tests `req_demo_015_one_box_does_not_open_the_way_*` in `demo/game/tests/archive_plates.rs`: the three approaches from each plate, driven with fixed steps. Each reads, in every step, whether the player's collider has entered the doorway and whether the door is blocked |
| 6 | Test `req_demo_015_two_boxes_open_the_way` in `archive_plates.rs`, and the recording of [REQ-DEMO-016](REQ-DEMO-016.md), criterion 7 |
| 7 | Test `req_demo_015_boxes_stay_on_the_plates` in `archive_plates.rs`, which releases a box on each plate and reads the plates for 10 s |

The checks marked "headless" run without a window, a GPU or fetched content: the plates, the boxes and the door have colliders of primitives.

## Notes

**Why criterion 4 is a bound.** A playthrough shows only the routes that someone thought of. The bound in `levels.rs` covers every start on the plate and the fastest approach, as REQ-DEMO-010, criterion 1, does for the climb of the Tower.

**What this does not cover.** A box that is knocked off a plate, while the player is already in the doorway, closes the door as any plate does. The door then pushes what is in its way, as it does in the Courtyard. Criterion 7 keeps boxes at rest on the plates. The bound of criterion 4 is about the player leaving a plate, the shortcut that would make one box enough.

**What presses a plate.** The game does not record how a box came onto a plate, and this requirement does not ask it to. A plate is pressed by whatever is on it. The recording of REQ-DEMO-016 shows two boxes carried there with the carry. Its checks read which boxes are on the plates.

**Not decided here:** where the plates and the door are, how far apart, and the speed and offset of the door. The level chooses them, and criteria 2 and 4 say what they have to give.

**A plate and an inactive body.** REQ-CORE-028 (#908) notes that a pressure plate in #911 must ignore an occupant that is turned off. Nothing on the Archive's plates is turned off by this requirement. If the level turns off an entity that can rest on a plate, the plate follows the decision of #908.

**Related.** The lever behind the door is [REQ-DEMO-014](REQ-DEMO-014.md).
