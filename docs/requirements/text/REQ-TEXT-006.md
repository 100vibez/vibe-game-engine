# REQ-TEXT-006: A game can place text in the world

| Field | Value |
|---|---|
| ID | REQ-TEXT-006 |
| Area | Text |
| Priority | Medium |
| Status | Proposed |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

A game SHALL be able to show text at an entity in the 3D world, sharp from near and from far.

## Rationale

Signs, names above characters and damage numbers are part of many games. The drawing that is used today places glyphs on whole pixels of the screen and cannot do it.

## Acceptance criteria

1. The text follows the position, rotation and scale of its entity and its parents.
2. It can face the camera instead, and can keep the same size on the screen at every distance.
3. Its edges are sharp when the camera is close, and it does not shimmer when the camera is far away.
4. Objects in front of it hide it, unless the text asks to be always visible.
5. It can be lit by the scene or shine on its own.
6. Outline and shadow work as in REQ-TEXT-005.
7. Temporal anti-aliasing leaves no trail behind text that moves.

## Verification

Rendering feature tests for criteria 1 to 6. Criterion 7 by a rendering test that uses the motion vectors of objects (`crates/vibe-renderer/src/pass/motion_vectors_pass.rs`).

## Notes

Depends on REQ-TEXT-001, REQ-TEXT-003 and REQ-TEXT-004, and on the frame graph of the renderer (step 5 of the renderer design, in `crates/vibe-renderer/src/graph`), which exists.
