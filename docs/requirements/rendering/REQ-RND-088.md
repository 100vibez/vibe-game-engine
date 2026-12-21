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

A scene without a decal SHALL be drawn as before, and the time that decals add to a frame SHALL depend on the decals in the views of that frame and the pixels they cover, not on the decals elsewhere in the scene.

## Rationale

A level uses many decals, and most of them are out of view at any time: the dirt along every wall of a street, the stains of every room. The design asks that "the cost of a frame follows what is visible and what has changed, not the size of the world", and that removing a feature removes all of its cost (`docs/rendering/design.md`, "Goal" and "Features"). The same rules hold for reflection probes and volumes of probes (REQ-RND-062, REQ-RND-073): no cost without them, and a time that is measured.

ADR-0007 asks that the limits of time and memory come from a study of what published techniques and shipped engines reach, before the code. So this requirement says what is measured, how, and against what. The study of #818 proposes the numbers (`devlog/research/study-decals.md`); its sources gave none.

## Acceptance criteria

A view here is one that draws solid surfaces with their materials: the camera, and the capture of a reflection probe (REQ-RND-087, criterion 12). The rays of the probes of indirect light are not views.

1. In a scene without a decal, the pictures are the same as before decals, byte for byte, and the frame has no pass and no shader variant for decals. (GPU)
2. A frame of a still scene with decals creates no GPU objects and uploads no data of decals (REQ-RND-035). (GPU, counters)
3. A decal whose box is outside a view adds no work to any pixel of that view. (GPU, time) The test compares two scenes that are the same except for the decals out of view:
   - A has 100 decals in view;
   - B has the same 100 in view and 9,900 more outside it.

   The statistic is the difference between the medians of B and of A, from 300 frames of each, drawn frame by frame in turn after a warm-up. It is taken in 8 rounds. The margin is the largest such difference, in absolute value, of 8 rounds of A against a second renderer of A itself, in the same run. The null is that B costs what A costs. Criterion 3 holds when the median of the 8 differences of B against A is no larger than the margin.
4. Up to 1,000 decals in a view are all drawn. (GPU) A test with 1,000 decals in view shows each of them. With more than the renderer can take in a view, the decals that are drawn are chosen in a stated order, and the excess is written to the log once. A test with that number plus one shows which one is left out, and the log line.
5. The demo's level with decals added (Verification) adds at most this time per frame over the same level without them. The frames are measured whole by the clock, B (with decals) against A (without) as in criterion 3: 300 frames of each, 8 rounds, the difference of the medians in each round. Criterion 5 holds when the median of the 8 differences is no larger than the limit, with the camera still and with the camera moving along a fixed path. A run whose largest round is more than twice its median round is repeated. (GPU, time)
   - on an NVIDIA GeForce RTX 2080 SUPER (Vulkan): 0.25 ms at 1920 × 1080 and 1.0 ms at 3840 × 2160;
   - on an Apple M5 at 2560 × 1440: open, until the study measures it on the Mac.
6. The passes that draw the material of the solid surfaces of the corridor of the study (`devlog/research/study-decals.md`, Appendix A, with its level set and the decal textures of Appendix B) take at most 0.2 ms longer at 1920 × 1080 and 0.8 ms longer at 3840 × 2160 than the same passes without decals, on the RTX 2080 SUPER. With `Surface::Deferred` this is the G-buffer pass. With `Surface::Forward` and ambient occlusion on, it is the G-buffer pass and the forward pass of the solid surfaces, their times added. The time of a pass runs from the timestamp at its start to the one at its end. The statistic is the median of the differences paired within each frame, from 400 frames after 40 of warm-up, the two ways drawn in each frame in turns. (GPU, time)
7. The memory of decals stays within these limits, counted as the bytes allocated in the GPU buffers that hold the rows and lists of decals for one view: at most 160 bytes of row for each decal in view, and at most 256 KiB in all with 1,000 decals in view. Each view, such as the capture of a reflection probe, is counted alone. No target of the surfaces is copied for decals. The textures of their materials are counted with the other textures (REQ-RND-025), not here. (CPU: inspection of the sizes, and a unit test of the memory of one decal and of the largest list)

## Verification

| Criterion | Check |
|---|---|
| 1 | `scripts/same_pictures.sh`, which compares the pictures of `vibe-benchmark pictures`, and a test `req_rnd_088_a_scene_without_a_decal_has_no_decal_pass` in `crates/vibe-engine/tests/render_features/decals.rs` for the frame |
| 2 | A test `req_rnd_088_a_still_scene_with_decals_creates_no_gpu_objects`, with the counters of REQ-RND-035 |
| 3, 5 | Measured with `vibe-benchmark` on the RTX 2080 SUPER, and on the M5 once its limit is set. The rounds, the medians and the margin go into the notes of this file |
| 4 | Tests `req_rnd_088_a_thousand_decals_in_view_are_all_drawn` and `req_rnd_088_more_decals_than_the_limit_are_chosen_and_reported` |
| 6 | A pass-time measurement of the corridor of the study (Appendices A and B), ported to the engine, with the timestamps of the passes, deferred and forward with ambient occlusion |
| 7 | Inspection of the sizes, and unit tests of the memory |

The scene of criterion 5 is the level of the demo with decals. Its fixture is open: the placements of the decals, the path of the camera, the render settings, and how the frames are paced and presented are fixed by the maintainer before the code (ADR-0007, decision 1). The level set of the study (Appendix A) is the model for the placements: dirt at the base of the walls, stains, wear along the walk and cracks, about 100 in view.

## Notes

The times of criteria 5 and 6 and the memory of criterion 7 are proposed by the study of #818 (`devlog/research/study-decals.md`, section 5), as are the limits of quality and of the trail of REQ-RND-087. The numbers are chosen, not measured on the engine: its prototype's G-buffer-like pass took 0.105 ms at 1920 × 1080 and 0.41 ms at 3840 × 2160 with the level set, and kept 144 bytes for each decal and 193 KB for 1,000 decals in view; the frame of criterion 5 is not measured until the demo has decals. The requirement stays `Proposed` until the maintainer accepts the limits. The code begins after that (ADR-0005, ADR-0007).

The 1,000 decals in view of criterion 4 are an analogy with the target of 1,000 lights that reach the visible area (`docs/rendering/design.md`, "Targets"). They are not evidence of what a level of decals needs. The study did not count the decals of shipped levels: no source it read gives such a count. The maintainer may set another number with its limits.

The study of #818 did not measure shipped engines with the same scene on the same machine; that is open. Such results are kept outside of this repository (ADR-0007, REQ-RND-015).

The margin of criterion 3 comes from the same run, so it holds the noise of that machine at that time. No number is set ahead for it. A noisy round of A against A would widen the margin and could hide a slowdown, so the study also checks that the runs are steady: it states the spread of the 8 rounds of A against A, repeats a run whose largest round is more than twice its median round, and says how many runs were repeated.
