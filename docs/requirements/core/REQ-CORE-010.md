# REQ-CORE-010: A frame is a fixed list of phases, and every system runs in one of them

| Field | Value |
|---|---|
| ID | REQ-CORE-010 |
| Area | Core runtime |
| Priority | High |
| Status | Implemented |
| Source | Issue #252; decision 3 of `docs/decisions/ADR-0012-ecs-border.md`, and the first line of its order; section 2.4 of `devlog/research/study-ecs.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

The engine SHALL run each frame as a fixed list of named phases, in a fixed order, and every system SHALL be added to one phase.

## Rationale

`App` has one schedule for the frame. Nothing says where in the frame a system runs, so a part of the engine cannot say "after the game logic" or "before the picture is drawn". The work of the renderer is not in the schedule at all: it is a callback that the window loop calls afterwards. The requirements that need an order ([REQ-CORE-001](REQ-CORE-001.md), [REQ-CORE-002](REQ-CORE-002.md), REQ-PHYS-001, REQ-PHYS-003) all wait for this.

## Acceptance criteria

1. A frame has these phases, in this order:

   | # | Phase | What runs in it |
   |---|---|---|
   | 1 | `Input` | The clock, what the window reported, the state of keys, mouse and touch |
   | 2 | `FixedStep` | Work at a fixed rate, such as physics. Zero or more times in a frame (REQ-CORE-002) |
   | 3 | `Update` | The logic of the game |
   | 4 | `Derive` | Values that are computed from others: world transforms, bounds, what is visible |
   | 5 | `Collect` | The copy of what the renderer needs |
   | 6 | `Draw` | The picture |

2. The two phases that run once, before the first frame, stay: the one of the engine, which loads the first scene, and the one of the game ([REQ-CORE-003](REQ-CORE-003.md)).
3. A system is added to a phase by naming the phase. A system that is added without one runs in `Update`, as today.
4. Every system of a phase has finished before a system of the next phase starts.
5. A change that a system asks for through commands is in the world before the next phase starts.
6. The picture is drawn by a system of `Draw`. `App::set_render_callback` does not exist.
7. One call of `App::update` runs every phase once, in order (`FixedStep` zero or more times). A frame of a window is one such call, and nothing else.
8. The app can list its phases and the names of the systems of each, in the order in which they run.
9. A game cannot add a phase. A phase is added by a requirement.
10. The systems of the engine are in their phases: the transforms in `Derive` (REQ-CORE-001), the fly camera in `Update`, the drawing in `Draw`.

## Verification

Tests named `req_core_010_*` in `crates/vibe-core/tests/frame.rs`: one system in each phase writes its name to a list, and the list is in the order of criterion 1 after one update (criteria 1, 3, 4, 7); a system spawns with commands and a system of the next phase reads the entity (criterion 5); the list of criterion 8 is compared with what was added. Criterion 6 holds when the workspace compiles without the callback, and the picture tests of the renderer pass. Criterion 10 is a test in `crates/vibe-engine/tests/frame.rs` that reads the list of criterion 8.

## Notes

**Implemented, not yet verified.** Two things are open. The second half of criterion 7 waits for [REQ-CORE-013](REQ-CORE-013.md): the window loop still writes the clock and the input state around `App::update`. And `FixedStep` runs once in each frame until [REQ-CORE-002](REQ-CORE-002.md) gives it its own rate. The other criteria have their tests.

A system is added to a phase with `App::add_system_in(phase, system)`. `App::systems` is the list of criterion 8.

**The names are a choice for the maintainer** (decision 13 of ADR-0012). They are plain words for what happens in the phase. Other words that fit: `Start` for 1, `Step` for 2, `Compute` or `AfterUpdate` for 4, `Copy` for 5, `Render` for 6.

**No phase at the end of the frame.** What is cleared once per frame, such as "pressed in this frame", is cleared by the system of `Input` that writes the new state. A last phase can be added when something asks for it.

`Collect` has no system of its own after this requirement. The renderer copies what it needs inside its drawing system, as today, until the work on the copy step (line 5 of the order of ADR-0012).

Systems still run one after another, on one thread. Running the systems of a phase on several threads is not decided here.

This changes `crates/vibe-engine/src/render/setup.rs` and the example that draws by itself, by a few lines each. It is done in agreement with the rendering work.
