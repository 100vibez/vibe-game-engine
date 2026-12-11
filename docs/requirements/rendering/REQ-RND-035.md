# REQ-RND-035: A frame of a scene that does not change creates no GPU objects

| Field | Value |
|---|---|
| ID | REQ-RND-035 |
| Area | Rendering |
| Priority | Medium |
| Status | Accepted |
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
| 1, 2 | `vibe-benchmark counts --check tools/benchmark/counts.json`, in CI |
| 3, 4 | Tests that draw without a window in `crates/vibe-engine/tests/frame_counts.rs`. `later_frames_make_no_buffers` checks criterion 3 for the buffers, with a lamp that casts a shadow. `buffers_are_made_again_only_in_the_frame_after_a_change` checks criterion 4 for the buffers. Bind groups have no such test yet |
| 5 | `scripts/same_pictures.sh`, reported in each pull request |
| 6 | `vibe-benchmark`, run by hand and reported in the pull request |

## Notes

REQ-RND-013 gives the counts with which this is checked.

Issue #382 does the work in three pull requests: the buffers of the view and the scene, the parameter buffers of the passes, and the bind groups. The first two are merged (#387 and #403): frames after the first make no buffer. The bind groups are not done yet. `tools/benchmark/counts.json` has 2,081 bind groups over the 30 frames of each scene, about 69 in each frame, so criterion 1 is not met. Issue #382 stays open for them. The uploaded bytes already meet criterion 2: about 11,345 bytes in each frame for `objects-2500` and `materials-64`, and 87,009 for `lights-64`.

The second half of the target of the design, that such a frame "uploads only the data of its views", is not part of this requirement. It stays a candidate in `devlog/roadmap/rendering-backlog.md`.

Accepted by the maintainer on 2026-12-12 (#471).
