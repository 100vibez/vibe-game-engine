# REQ-DEMO-010: The player climbs the Tower on a stack of boxes that it builds, and the stack stays still

| Field | Value |
|---|---|
| ID | REQ-DEMO-010 |
| Area | Demo |
| Priority | High |
| Status | Verified |
| Source | [Issue #912](https://github.com/100vibez/vibe-game-engine/issues/912), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/912#issuecomment-7897068020) |
| Crates | `vibe-demo` |

## Requirement

The Tower SHALL hold a climb that the player can pass only by stacking the level's boxes, with its own carry, and climbing them. A stack of five of the level's boxes SHALL stay still, also with the player standing on it.

## Rationale

The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md) describes the Tower as climbed "by stacking boxes", to show "stacks of bodies". Issue #912 asks that a stack of boxes that the player builds and climbs stays still, with "no drift or jitter of a stack of five boxes over a minute".

The player carries a box with the demo's `Pickup`, which ADR-0025 leaves to the demo. When the carry lets go of a box, the box keeps the velocity that held it (`demo/game/src/carry.rs`). So a stack built by the carry can start differently from one placed in code, and the two are checked apart. A stack that creeps or shakes would be seen at once by a player standing on it, and it would make the level fail.

The thresholds below come from the issue, with margins over the first measurements on #912. Those measurements are preliminary and are not acceptance.

## Acceptance criteria

1. **A climb that needs a stack.** The Tower has a stage that needs a stack of N of the level's boxes, with N two or more, to reach its ledge.
   - **Without the stack.** Take every support that the player can stand on before the climb of that stage: each walkable surface that it can reach, and each moving platform at every point of its travel. The ledge itself and anything reached only from it do not count. On each such support, put up to N − 1 boxes. The best launch the player can make is from the top of those boxes, with the jump height of its controller, its step height, the size of its collider and its reach. That launch does not reach the ledge.
   - **With the stack.** A stack of N boxes on the stage's intended support does reach the ledge, as the recording of [REQ-DEMO-011](REQ-DEMO-011.md) criterion 4 shows.
   - The level holds enough boxes for every such stage.
2. **Building the stack.** The player builds the stack with the game's own carry and release. No box starts the level stacked.
3. **A stack placed in code stays still.** Five of the level's boxes are put on the Tower's floor one on another, by code, at rest. They are measured from 1 s after the last box, for 60 s. In every fixed step, measured against the poses the boxes had at the start of the measurement:
   - every box has moved no more than 5 mm;
   - every box has turned no more than 1°;
   - no box has fallen off.
4. **A stack built by the carry stays still.** The same holds for five boxes that the demo's player stacks by five releases of its own carry. The measurement starts 1 s after the fifth release.
5. **With the player on top.** Criteria 3 and 4 hold with the player standing on the top box for the whole 60 s. In every fixed step the player is grounded on the top box, and it has moved relative to that box by no more than 0.02 m.
6. **Settling is reported apart.** The first second after a box is placed or released is the settling. Its largest move and turn are reported, but criteria 3 to 5 do not count them.

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels/climb.rs` reads `Tower.vscene`. For each stage that needs a stack, it bounds the best launch from every support that can be reached before the climb, without the ledge, with up to N − 1 boxes on it. Check every possible launch position along each moving platform’s full route. The bound uses the jump height, the step height, the size of the collider and the reach of the player's controller, and the test checks that it falls short of the ledge. It also counts the boxes. The recording of REQ-DEMO-011 criterion 4 shows that N boxes succeed |
| 2 | `levels/climb.rs` checks that no box starts on another |
| 3, 5, 6 | `req_demo_010_*` in `demo/game/tests/pieces/stack.rs`: a stack placed in code |
| 4, 5, 6 | `req_demo_010_*` in `demo/game/tests/pieces/stack.rs`: five releases of the demo player's own carry |

The tests in `pieces/stack.rs` report the largest move and turn of each box, and of the player relative to the top box, in each fixed step.

The recording of [REQ-DEMO-011](REQ-DEMO-011.md) criterion 4 builds a stack and climbs it in play.

## Notes

The bound covers the full route, including launches between stops.

**Where the thresholds come from:**

- **One minute and five boxes:** issue #912.
- **5 mm and 1°:** proposed margins over the first measurements on #912. Five of the demo's crates, placed in code, alone or with a character on top, moved less than 0.5 mm and turned less than 0.001° in the minute after settling. The five-release fixture raises the camera between releases to reach each height. The level recording uses ordinary player input throughout.
- **0.02 m:** the default skin of the character controller (ADR-0025).

**Settling.** The first measurements on #912 settled in 35 to 39 steps (about 0.6 s), by 13 to 16 mm. This included the gaps at which the boxes were placed. Hence the second given to settling in criterion 6.

**Level data.** The Tower uses boxes of 1.1 × 0.8 × 1.1 m. They are the level's content, at their size in metres ([REQ-DEMO-003](REQ-DEMO-003.md)).
