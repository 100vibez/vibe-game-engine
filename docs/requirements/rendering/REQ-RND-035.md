# REQ-RND-035: A frame of a scene that does not change creates no GPU objects

| Field | Value |
|---|---|
| ID | REQ-RND-035 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #382; step 3 of the Renderer Design, `docs/rendering/design.md`, "Render scene" |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

After the first frame of a scene, a frame SHALL create no buffer, texture, bind group or pipeline, unless the size of the picture or a setting changed since the frame before. A camera that moves is not such a change.

## Rationale

On `develop` at 78c35c8, every frame after the first created 23 buffers and about 69 bind groups, in every scene of the benchmark, with a camera that moves and with one that stands still. Their number does not grow with objects, lights or materials: it is a fixed cost of each frame of one view. Each lamp shadow layer adds one buffer and one bind group, up to 24 layers. All of these objects hold data or bindings that did not change, or that could be written into an object that already exists.

Creating and destroying them took 0.16 to 0.19 ms per frame on an RTX 2080 Super, 17% to 21% of the CPU time of the renderer in these scenes, and about 9% of the 2 ms of CPU that the design gives for 10,000 visible objects ("Targets"). The cost grows with each view and each lamp shadow layer. In a browser, each create call goes to another process and leaves an object for the garbage collector.

The design asks for it in step 3: "A frame in which nothing moves creates no GPU object and uploads only the data of its views".

## Acceptance criteria

1. `vibe-benchmark counts` gives, for `objects-2500`, `lights-64` and `materials-64`, over the 30 frames after the first: 0 buffers, 0 bind groups, 0 textures and 0 pipelines. `tools/benchmark/counts.json` holds these numbers and `counts --check` passes.
2. In the same frames, the draw calls and triangles are those of `counts.json` before the change, and the uploaded bytes are not higher than then: 41,243 bytes per frame for `objects-2500` and `materials-64`, 93,122 bytes for `lights-64`.
3. A scene with a lamp that casts a shadow creates no buffer and no bind group in its second and later frames, with a camera that stands still and with one that moves.
4. After a resize or a change of a setting, the next frame may create objects; the frame after it creates none.
5. `scripts/same_pictures.sh` reports every picture as equal in every byte for each change made to meet this requirement (REQ-RND-031).
6. A frame is not slower, measured as REQ-RND-031, criterion 5, says.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `vibe-benchmark counts --check tools/benchmark/counts.json`, in CI. Criterion 2 was checked at each change: after #505 the draw calls (933, and 7,776 for `materials-64`) and the triangles (36,475,858) were those before #387. Later fixes of the renderer (#936, #1044) drew more, and `counts.json` holds their numbers. On `develop` at the time of verification the uploaded bytes are 16,297 per frame for `objects-2500` and `materials-64` and 91,961 for `lights-64` |
| 3, 4 | Tests that draw without a window in `crates/vibe-engine/tests/frame_counts.rs`, with lamps that cast shadows and a pane of glass, over the default frame, all features, forward lighting, half the size and each debug view. `later_frames_make_no_gpu_objects` checks criterion 3 for buffers, textures, bind groups and pipelines: the camera turns until it sees the scene, stands still, and then the objects move. `gpu_objects_are_made_again_only_in_the_frame_after_a_change` checks criterion 4 for the same four: sizes, settings and more lamps. `a_camera_that_moves_to_other_lamps_makes_no_shadow_maps` checks criterion 3 for a scene with more lamps than shadow maps |
| 4 | What a change leaves behind is dropped: `a_run_drops_what_it_did_not_ask_for` in `crates/vibe-renderer/src/pass/kept_bind_groups/tests.rs` |
| 5 | `scripts/same_pictures.sh`, reported in each pull request: #387 and #403 found 28 pictures equal in every byte, without Sponza; #505 found 29 equal in every byte, with Sponza |
| 6 | `vibe-benchmark`, run by hand and reported in the pull request. Missed on 2026-12-12 in one scene: `objects-10000` was 4.4% slower on an RTX 2080 Super, where REQ-RND-031 allows 3%. Measured on 2026-12-20 with a reconstructed pair of commits: within the limit in every scene on an Apple M5, the machine that REQ-RND-031 names, and on the RTX 2080 Super (see the notes). The maintainer accepted these measurements for this criterion on 2026-12-20 (#382), with the miss of 2026-12-12 kept in the record |

## Notes

REQ-RND-013 gives the counts with which this is checked.

Issue #382 did the work in three pull requests: the buffers of the view and the scene (#387), the parameter buffers of the passes (#403), and the bind groups. The last one took the bind groups of the 30 frames from 2,081 to 0 in each of the three scenes. The uploaded bytes of criterion 2 are about 11,345 in each frame for `objects-2500` and `materials-64`, and 87,009 for `lights-64`.

**How a pass keeps its bind groups.** Each pass has a `KeptBindGroups` (`crates/vibe-renderer/src/pass/kept_bind_groups.rs`), which finds a bind group again by its layout and the objects that it binds. A pass asks in every run for each bind group that depends on the frame, also when it then finds nothing to draw, and what it did not ask for is dropped at the end of the run. The key is the objects and not their handles in the graph, because the graph may give a handle another texture in the next frame. `ResourcePool` therefore hands its textures out in the same order in every frame. When the size or a setting changes, the frame is put together again and all kept bind groups go.

**Sizes that depend on the place of the camera.** When the shadow maps of lamps do not suffice for all lamps, the camera decides which lamps get one, and so how many maps are used. The maps (`layers_to_keep` in `crates/vibe-renderer/src/local_shadows.rs`) and the list of visible rows are therefore made for the most that another place can need. The lists of lamps have room for 64 lamps in every block of the view from the start (1 MiB).

**What is not covered.** In a scene with more than 64 lamps, a camera that moves to a place where more than 64 of them reach a block on average makes the buffer of the lists larger, once, with room to grow. A feature of a game (`GameFeature`) that makes bind groups in its `run` makes them in every frame.

**Speed.** Measured on 2026-12-12 on an RTX 2080 Super as REQ-RND-031, criterion 5, says, against 62f80be: median of five runs, in two rounds, the second with the other version first. `objects-10000` came out 2.9% and 5.9% slower, so the mean misses the limit. The other scenes are within it: `sponza` +1.5% and +1.9%, `objects-2500` -2.9% and -3.9%, `lights-64` -2.5% and -3.5%, `lights-1024` -0.6% and -0.7%, `materials-64` -0.9% and +1.2%, `materials-1024` -6.1% and -9.1%.

In `objects-10000` the CPU part of a frame is not slower. The GPU takes up to 2 ms longer in about 50 of the 300 frames, always around the same place of the camera, for the same draw calls and the same pictures. The time comes back to that of the old version when some of the bind groups are made in every frame again, also ones that have nothing to do with each other, such as those of bloom, tone mapping, exposure and the sky together. The order of the textures in the pool and textures made beforehand do not change it. In the old version, light on solid objects took as long or longer near the same place when the passes were measured one by one. This looks like an effect of the driver or the GPU, but the cause is not known. No other GPU was measured then.

**Speed, measured on 2026-12-20** (issue #382) as REQ-RND-031, criterion 5, says. The pair is a reconstruction:
- The text of #505 names only the old version, 62f80be.
- The new version is taken as 05ea023, the last change to the renderer before be40f563, which wrote down the measurement and changed only documents.
- Two subsequent merges, including the final commit of #505, changed benchmark sources.

So it is not proven that the 2026-12-12 run used the same new version. Both machines measured the identical pair, built from `git archive` exports. Round 1 had the new version first. Round 2, with the old version first, was run as well, also where the rule does not need it.

- **Apple M5, Metal.** Every scene is within the limit, and none reached 2% in round 1. Round 1 and round 2: `sponza` -0.1% and -0.8%, `objects-2500` -0.8% and -0.2%, `objects-10000` -1.4% and -1.8%, `lights-64` -0.8% and -0.5%, `lights-1024` -0.8% and -0.6%, `materials-64` -0.1% and -0.8%, `materials-1024` -0.1% and -1.1%. A difference below 2% is not a finding (REQ-RND-031), so these show neither a slowdown nor a speed-up. Before the start, CPU idle had to be at least 80% in every interval and 85% in the median, with the GPU at no more than 5% in each sample. Observed: a median of 89.8%, and the GPU at 0% in the samples before the start. The GPU was not watched during the series. At the checks before and after each run, the display was asleep and did not change, the machine ran on mains power, and no other build or benchmark ran.
- **RTX 2080 Super, driver 615.78.08.** Every scene is within the limit by round 1. `objects-10000` came out -0.6% and +1.4%. In round 2 alone, `lights-1024` came out +5.9% and `materials-64` +3.9%, against -2.5% and -3.2% in round 1. The rule does not use round 2 when round 1 is below 2%.

Two further measurements were made on `develop` at 7e714a48, on the RTX 2080 Super. They are not measurements of this change and do not decide this criterion, and no cause is drawn from them:
- Against a version that makes every kept bind group anew, `lights-1024` was 4.0% and 4.4% slower with the kept groups. The other scenes are within the limit.
- In a follow-up with matched controls, one version measured against itself differed by up to 4.0% in a single round. Keeping all bind groups was more than 3% slower in `lights-1024` and `materials-64` than making only one unrelated bind group anew. Against the version that makes all of them anew, keeping them was +1.3% in `lights-1024` in round 1, within the limit, and +4.1% in round 2.

The details are in the milestones of 2026-12-20 on #382.

The second half of the target of the design, that such a frame "uploads only the data of its views", is not part of this requirement. It stays a candidate in `devlog/roadmap/rendering-backlog.md`.

Accepted by the maintainer on 2026-12-12 (#471). Verified on 2026-12-20 (#382).
