# REQ-RND-063: The sky below a floor does not light the foot of the walls above it

| Field | Value |
|---|---|
| ID | REQ-RND-063 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #832, found in #763 (pull request #830); REQ-RND-020; `docs/decisions/ADR-0097-every-probe-of-the-cell-counts.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, the floor of a closed room SHALL get no more light from the sky along the foot of its walls than in its middle, also when the floor is a slab half as thick as the distance between probes with open space under it that the sky lights.

## Rationale

In the room of the demo (#827), a sharp, bright line of sky light lay on the floor along the foot of a wall, over its whole length. The floor is a slab 1 m thick, the street under it is open to the sky, and the probes are 2.18 m apart. The line went away only with the sky off, or with a slab so much thicker that the grid of probes changed.

A surface took its light from four of the eight probes around it: one of the six tetrahedra of the cell. Probe layers lie at whole multiples of the spacing, so one layer lies in a floor at height 0; those probes are inside the slab and not used. Next to a wall, the other probes of the tetrahedron could all be on the far side of the wall, where they see the sky. None of them saw the place, and the weights were divided by their sum: the light of probes that the visibility test had rejected came through at full strength. The line ended where the cell ended, which made it sharp. Both the matt light and the brightness of the mirrored sky (`open` in `light_around`) come from the same probes, and both were affected.

## Acceptance criteria

1. In a closed room with walls 1 m thick, on a floor slab 1 m thick, above open ground 3 m below it, under a sky of the same light in every direction and without other light, the floor from 5 cm to 1 m from the two walls that the camera faces is at most 0.01 brighter than the middle of the floor, in units of the sky's light.
2. In the same scene, the middle of the floor gets less than 2 % of the sky's light.

## Verification

Picture test in `crates/vibe-engine/tests/render_features/indirect_light.rs`, on the GPU.

| Criterion | Test |
|---|---|
| 1, 2 | `the_sky_under_a_floor_does_not_light_the_foot_of_its_walls` |

With four probes, the test fails on an Apple M5: the floor 5 cm from a wall gets 0.44 of the sky's light, its middle 0.004. With a matt floor, the floor from 5 cm to 50 cm from the walls got 0.44 to 0.61 with four probes, and less than 0.001 everywhere with eight.

## Notes

The floor is smooth (roughness 0.3), so that the test sees the matt light and the mirrored sky together.

Where none of the eight probes around a place sees it, the light of those that do not see it still comes through, as in DDGI: a wall or a floor much thinner than the distance between probes, with no probe of the cell on its inside, still lets light through, the limit that `docs/rendering/ibl.md` names.

Cost, measured on an Apple M5 at 2560 × 1440 (ADR-0097): 0.85 ms more per frame than four probes in the demo's room, 0.76 ms in Intel Sponza. Against the path tracer, Intel Sponza with sun, sky and bounces: brightness 108.2 % of the reference (106.8 % with four probes), mean difference 18.2 % (18.6 %).
