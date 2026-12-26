# REQ-RND-069: The floor of a new scene is even under the light of probes, and the foot of what stands on it has no dark band

| Field | Value |
|---|---|
| ID | REQ-RND-069 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #843, found in #838 (pull request #842); REQ-RND-020, REQ-EDITOR-097; `docs/decisions/ADR-0107-a-probe-on-a-face-is-moved-out-through-it.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, the floor of a new scene of the editor SHALL be as even as with the light of the sky alone where nothing stands near it, and the foot of an object on it SHALL get no darker band than the contact shade of the ambient occlusion, seen from the ground and from high above.

## Rationale

Every new scene of the editor has a floor slab of 2000 × 0.1 × 2000 m, albedo 0.3, with its top at height 0 (#823). Under the light of probes it showed soft blotches, and along the foot of every box a dark, wavy band about a hand high whose wave followed the grid of probes, 2.5 m apart. It is the first thing a user sees.

One layer of probes lies at height 0, in the top face of the floor. The rays of the probes did not find a face at distance 0 (`trace` in `probe_trace.wgsl` asked for a distance greater than 0), so those probes did not see the face that they lay on. They saw the bottom of the slab from inside in half of all directions, counted as inside, and were moved out through the closest back face they saw: the bottom, 0.1 m below. Under the slab, the next step moved them away from the slab by half a metre in a direction that the random turn of the rays chose. The floor and the foot of each box then took part of their light from probes under the floor, which see the dark underside and the sky below the horizon. The test of their depths cannot reject them where they look at the floor at a slant: a slab of 0.1 m is much thinner than what the depths of one texel of a probe spread over there.

## Acceptance criteria

The scene is the floor of a new scene with a pillar of 4 × 6 × 4 m on it, albedo 0.6, under the sun of a new scene (100 000 lux) and the sky, with the ambient occlusion of the demo (medium tier) and without the air between the camera and the floor.

1. On the shaded side of the pillar, seen from 4 m away, the light 3 cm to 20 cm above the floor, as a part of the light 0.6 m above it, is within 25 % of the path-traced part, both ways, at every place along the side. This light is measured under an even sky of 5,000 cd/m².
2. The open floor, farther than 6 m from the pillar and from the box that its shadow falls in, seen from 1.7 m above the floor, and farther than 8 m seen straight down from 60 m above, departs by less than one step of the 8-bit picture from the closest smooth surface (a quadratic in x and z, fitted by least squares to samples every 0.5 m).

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | Picture test `req_rnd_069_a_thin_floor_is_even_and_the_foot_of_a_pillar_has_no_band` in `crates/vibe-engine/tests/render_features/thin_floor.rs`, on the GPU |

Before the change, the test fails on an Apple M5: the foot of the pillar has 0.729 of the light of the sky alone, and the floor seen from the ground departs by 4.27 steps. After it: 0.961, and 0.73 steps from the ground and 0.18 from above. With the light of the sky alone the floor departs by 0.56 and 0.05 steps.

Criterion 1 was changed on 27 December 2026 with [ADR-0191](../../decisions/ADR-0191-probes-at-the-surfaces-around-the-camera.md). It asked for at least 92 % of the part that the light of the sky alone has, a stand-in for the right light. The path tracer gives 88 % of that at the worst place, so correct light could not pass. Now the test has the path-traced parts (`thin_floor/path_traced.rs`, made by `thin_floor/path_traced.py`). The picture has 78 to 113 % of them. With the fault of #843 put back by hand, the grid of probes alone has 48 % and the floor departs by 3.95 steps: both fail. With the probes at surfaces, which this scene now has, the same fault no longer shows in this scene, and five other picture tests fail with it.

## Notes

The open floor begins 6 m and 8 m from the pillar because the light that bounces from its sunlit sides is real: on the floor 0.5 m to 4 m from the sunlit side it adds 14 % to 3 % of the light, as a hand calculation of the light from that side gives (ADR-0107).

A slab much thinner than the distance between probes, with open space below it, whose top lies between two layers of probes still lets some of the dark below through at the foot of walls: with its top 0.3 m above a layer, the foot gets 0.86 of the light of the sky alone; 0.7 m above, 0.91; 1.25 m above, 0.96. That is the limit "walls need a thickness" of `docs/rendering/ibl.md`. The floor of a new scene lies on a layer and is not affected.
