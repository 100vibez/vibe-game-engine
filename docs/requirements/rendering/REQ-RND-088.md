# REQ-RND-088: A scene without decals draws as before, and the cost of decals follows those in view

| Field | Value |
|---|---|
| ID | REQ-RND-088 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #818; the targets and step 11 of `docs/rendering/design.md`; ADR-0007 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A scene without a decal SHALL be drawn as before, and the time that decals add to a frame SHALL depend on the decals in view and the pixels they cover, not on the decals elsewhere in the scene.

## Rationale

A level uses many decals, and most of them are out of view at any time: the dirt along every wall of a street, the stains of every room. The design asks that "the cost of a frame follows what is visible and what has changed, not the size of the world", and that removing a feature removes all of its cost (`docs/rendering/design.md`, "Goal" and "Features"). The same rules hold for reflection probes and volumes of probes (REQ-RND-062, REQ-RND-073): no cost without them, and a time that is measured.

ADR-0007 asks that the limits of time come from a study of what published techniques and shipped engines reach, before the code. They are not known yet, so this requirement says what is measured and how. The study of REQ-RND-087 sets the numbers.

## Acceptance criteria

1. In a scene without a decal, `scripts/same_pictures.sh` finds every byte of the pictures equal to those before decals, and the frame has no pass and no shader variant for decals.
2. A frame of a still scene with decals creates no GPU objects and uploads no data of decals (REQ-RND-035).
3. A decal whose box is outside the view adds no work for any pixel. A scene with 10,000 decals, of which the same 100 are in view, takes the same time per frame as the scene with only those 100, within the noise of the measurement.
4. Up to 1,000 decals in view are all drawn. Beyond the limit that the renderer sets, the decals that are drawn are chosen in a stated order, and the excess is written to the log once.
5. Measured on an Apple M5 at 2560 × 1440, whole frames by the clock, the demo's level with decals added (Verification) takes at most the time per frame that the study of REQ-RND-087 sets, over the same level without them.
6. The memory that decals take is stated: for each decal, and for the textures of their materials, which are the textures of other materials (REQ-RND-025).

## Verification

| Criterion | Check |
|---|---|
| 1 | `scripts/same_pictures.sh` on the picture tests, and a test `req_rnd_088_a_scene_without_a_decal_has_no_decal_pass` in `crates/vibe-engine/tests/render_features/decals.rs` |
| 2 | A test `req_rnd_088_a_still_scene_with_decals_creates_no_gpu_objects`, with the counters of REQ-RND-035 |
| 3, 5 | Measured with `vibe-benchmark` on the M5, as REQ-RND-062 measures: two renderers of the same view, with and without the decals, draw frame by frame in turn after a warm-up, and each line is the median of 300 frames. The numbers go into the notes of this file |
| 4 | A test with more decals in view than the limit, and the log line |
| 6 | Inspection of the sizes, and a unit test of the memory of one decal |

The scene of criterion 5 is part of the study: the level of the demo, with decals placed as a level of a shipped game places them at the base of walls, under lamps and along paths. The study states the number of decals and how much of the screen they cover.

## Notes

The 1,000 decals in view of criterion 4 follow the target of 1,000 lights that reach the visible area (`docs/rendering/design.md`, "Targets"). The maintainer may set another number with the limits of the study.

The study also measures shipped engines with the same scene on the same machine. Their results are kept outside of this repository (ADR-0007, REQ-RND-015).

The noise of criterion 3 is that of the measurement of REQ-RND-062: frames drawn in turn, medians of 300.
