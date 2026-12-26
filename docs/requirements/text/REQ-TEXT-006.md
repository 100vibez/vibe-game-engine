# REQ-TEXT-006: A game can place text in the world

| Field | Value |
|---|---|
| ID | REQ-TEXT-006 |
| Area | Text |
| Priority | Medium |
| Status | Verified |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-scene`, `vibe-text` |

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

Tests named `req_text_006_<criterion>_*`. Most draw a white text that shines in a black world and read the light before tone mapping, so that each pixel has as much light as the part of it that the text covers. Each rendering test of a criterion, and the one of the field, was seen to fail with the behaviour that it checks broken.

| Criterion | Tests in `crates/vibe-engine/tests/render_features/` |
|---|---|
| 1 | `text_in_world.rs`: moved, nearer, scaled, turned and lying on its side; a child has the same picture as an entity with the transforms of both, and follows its parent; the point of the text that is at the entity. `crates/vibe-engine/src/render/text/world/tests.rs`: the matrices |
| 2 | `text_in_world.rs`: the same picture from three sides; the same edges at distances of 0.5, 5 and 300, which are those of the same text on the screen, and twice the size at a display scale of 2 |
| 3 | `text_in_world/sharpness.rs`: the width of the edges of letters as high as the picture, with and without temporal anti-aliasing; the light of small text in 16 frames of a moving camera, against pictures with 16 times as many pixels. `crates/vibe-text/src/field/tests.rs`: the edge of a field against a picture of 1024 pixels |
| 4 | `text_in_world/look.rs`: a cube hides the half of a text that is behind it, and nothing of a text in front of it or of one over objects; texts hide each other |
| 5 | `text_in_world/look.rs`: light that follows the strength of the sun, as bright as a wall of the same colour, dark in a shadow; a shining text that the sun does not change |
| 6 | `text_in_world/look.rs`: the pixels of each colour against the same text on the screen, for an outline, a shadow and both; the glyphs stay in front |
| 7 | `text_in_world/motion.rs`: the light behind a moving text and the light that it lacks, against the same text standing still, when the text moves or turns and when the camera moves; also for texts that face the camera or keep their size. Without the motion that the pass draws, 19 to 34 percent of the light is lost, and with it at most 7. Measured from each of the 16 places in a round of the samples at which the motion can start. How much light the text has in all in one frame depends on that place: up to 11 percent more than at rest (#1464) |

Beyond the criteria: `text_in_world/cost.rs` checks that a world without a text has the same work and the same passes as before, and that a text that stands still sends nothing and makes no GPU object. `crates/vibe-engine/tests/frame_counts.rs` has texts in the scene whose later frames make no GPU objects, with every version of every slot. `crates/vibe-engine/tests/world_text_scene.rs` checks scene files, runtime scenes and the font as an asset.

## Notes

Depends on REQ-TEXT-001, REQ-TEXT-003 and REQ-TEXT-004, and on the frame graph of the renderer (step 5 of the renderer design, in `crates/vibe-renderer/src/graph`), which exists.

**As built (issue #485).** The component is `TextInWorld` in `crates/vibe-renderer/src/text/world_component.rs`. `crates/vibe-engine/src/render/text/world.rs` chooses the order and the places, and `crates/vibe-renderer/src/pass/world_text_pass.rs` draws. `docs/decisions/ADR-0021-text-in-the-world.md` has the choices and what was measured.

Not covered: transparent objects in front of a text do not tint it, a text casts no shadow, and when one letter fills the picture, its corners are round and its curves a little uneven.
