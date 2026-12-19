# REQ-RND-080: A change of the colour or glow of still surfaces changes the indirect light without a flash

| Field | Value |
|---|---|
| ID | REQ-RND-080 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #950, found in #920; REQ-RND-071; REQ-RND-020; `docs/decisions/ADR-0138-probes-begin-anew-when-the-scene-changes.md` |
| Crates | `vibe-renderer` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, when only the colour or the glow of still surfaces changes, the indirect light SHALL go from its value before the change to its value after it without becoming brighter than both on the way.

## Rationale

A user tunes a material by changing its colour in small steps, in the editor while the game plays (#920) or from a game. Each step flashes. In the Courtyard, about 8 frames after the ground was recoloured, the picture brightened sharply and then settled over about half a second (#950).

A change of the colour or the glow of a surface moves no surface. The places of the probes and the depths they measured stay right; only their light changes. Since ADR-0138 (#916), every change of the scene that the rays of the probes go through makes each probe begin anew at its next measurement: it forgets its place, its light and its depths. That change is detected in `pass/indirect_light_pass.rs`, and a change of colour or glow counts as one (`surfaces_changed`, `objects/changes.rs`). ADR-0138 chose this for content that arrives in the first frames (REQ-RND-071). A probe that begins anew is back at the centre of its cell. It is switched off while it is moved out of walls again, and the probes around it take its weight. Before #916, a change of the scene kept what the probes had measured, as a change of the light still does (REQ-RND-071, criterion 2).

Measured on `develop` at c2b3431b, on an NVIDIA GeForce RTX 2080 SUPER (Vulkan), at 480 × 270 pixels. The values are the linear luminance before exposure, as the mean of regions of 9 × 9 pixels. The scene is a closed room of 6 × 3 × 6 m with probes 0.5 m apart. A spot lamp lights only the middle of the floor, so the walls and the ceiling get bounced light only. The runs are the same to the bit in five runs out of five. The floor changes from red (0.6, 0.25, 0.15) to grey 0.6, through the edit of the scene that the editor sends during Play:

- The new scene of the rays arrives 2 frames after the edit, and the probes begin anew.
- A region low on a wall that only the floor lights rises from 0.042 to 0.101 by frame 26. That is 10.1 % above its value at rest after the change (0.092), and it stays above it for about 20 frames.
- The mean of the whole picture does not overshoot.
- The same change of colour made through the lamp instead (a change of the light alone) is never brighter in any region than both its value before and its value at rest after.
- Adding a cube, which is a change of the geometry, makes the same region rise 19.5 % above its value at rest after, and the whole picture 4.8 %.

In an open yard of 16 × 16 m under the sky, the same recolour gave no region above both values by more than 1.7 %. The flash depends on how the probes sit against the walls of the scene. The scene of the Courtyard has not been measured yet.

## Acceptance criteria

The scene: a closed room of 6 × 3 × 6 m with walls, floor and ceiling 0.5 m thick, and probes 0.5 m apart. A spot lamp lights only the middle of the floor. Regions of the walls and the ceiling that the lamp does not reach are sampled as the mean linear luminance before exposure. "At rest" means the probes rest, as `IndirectLightPass::rests` tells.

1. Once the probes rest, the colour of the floor changes from red (0.6, 0.25, 0.15) to grey 0.6, and in another run from grey to red. In each of the 120 frames after the change, the luminance of each sampled region is at most 3 % above the larger of its value before the change and its value at rest after it.
2. The same as criterion 1 when the glow of a panel on the floor changes, from none to a glow of the strength of the lamp's light on the floor, and back.
3. After the changes of criteria 1 and 2, at least 40 % of the change of the mean luminance of the whole picture has happened after 15 frames.
4. Once the probes rest again after a change of criterion 1, at most 0.5 % of the pixels differ by more than one step of 8 bits from the picture of a run in which the floor had the new colour from the first frame.
5. A still object is added, and in another run moved, in the same frame as a change of the colour of criterion 1, and in a third run 1 frame after it. Once the probes rest, the picture meets the limit of REQ-RND-071, criterion 1, against a run in which the object and the new colour were there from the first frame.

## Verification

| Criterion | Test |
|---|---|
| 1 to 4 | Picture tests on the GPU in `crates/vibe-engine/tests/render_features/probe_material.rs`, which record the sampled regions in every frame after the change |
| 5 | A picture test in the same file, and the test of REQ-RND-071, criterion 1, `req_rnd_071_the_probes_end_the_same_whenever_the_content_arrived` in `crates/vibe-engine/tests/render_features/probe_history.rs` |

## Notes

The limit of 3 % in criteria 1 and 2 is not set by noise: the runs on the GPU are the same to the bit. The limit lies between what a change of the light alone gives today (never above both values) and what makes the probes begin anew (10.1 % and 19.5 % in the scene of the criteria). A limit for the mean of the whole picture would not tell them apart, since the whole picture does not overshoot when the colour of the floor changes.

Criterion 2 has not been measured on `develop` yet.

Criterion 3 asks of a change of a surface what REQ-RND-020, criterion 4, asks of a lamp. A change of the lamp's colour reached 67 % to 74 % of its change of the whole picture after 15 frames in the scene of the criteria.

Out of scope:

- A change that the rays do not see: roughness, metalness and normal maps. The rays take one average colour and glow for each object.
- The colour of objects that move, which are not part of the scene of the rays.
- A change of a masked material that moves its holes, and a texture that arrives late. These change where the surfaces are, or count as such today, and stay with REQ-RND-071.
- The reflection probes.

How the probes keep their places and depths when only colours change departs from ADR-0138, which makes them begin anew for any change of the scene of the rays, and so needs a decision record of its own (G3). The number ADR-0140 is reserved for it on #950.
