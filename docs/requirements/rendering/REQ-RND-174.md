# REQ-RND-174: A near body does not take the reflection away from the surface under it

| Field | Value |
|---|---|
| ID | REQ-RND-174 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1753, found from the driver's seat on the mountain road (#1589) |
| Crates | `vibe-renderer` |

## Requirement

Where a ray of the reflections on the screen goes behind a body that is nearer to the camera, and comes out from behind it on the far side of a surface that lies farther away than the ray was when it went into hiding, the search SHALL count that surface as hit. A ray that comes out in front of everything SHALL go on as before, and one that comes out before the sky SHALL bring back nothing.

## Rationale

The search follows a ray over the screen and compares it with the one surface that the camera sees at each place. Behind a near body it sees nothing of the ray. A road at a flat angle mirrors the wood behind it, and is dark; where the door mirror of a car stood on the screen above the road, the rays of the road under it went behind the mirror in front of the wood and came out behind the wood. No step took them from in front of the wood to behind it, so they counted as rays that reached the open sky, and the road under the mirror was as bright as the sky. The right, dark reflection between the bodies then looked like a smear beside them.

## Acceptance criteria

1. A metal floor of roughness 0.35 before a wall that glows, with a dark body of 0.35 m one metre before the camera, at 960 by 540: along a row of the floor under the body, from 160 pixels left of its middle to 160 pixels right, the light differs from the picture without the body by less than 15 % of what the wall gives, at the medium and at the high level. (Before, at the medium level: 94 %. Measured: 14 % at both.)
2. The same with a wall that does not glow: by less than 2 % of what the glowing wall gives.
3. The criteria of REQ-RND-079 and REQ-RND-153 keep passing.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_174_a_near_body_keeps_no_reflection_from_the_floor_under_it` in `crates/vibe-engine/tests/render_features/reflection_behind_bodies.rs` |
| 2 | `req_rnd_174_a_near_body_adds_no_light_to_the_floor_under_it` |
| 3 | `req_rnd_079_*` and `req_rnd_153_*` |

## Notes

The place that is mirrored is beside the outline of the body, by twice the width that the light at a hit is read with (at the outline itself half of what is read is the body: 50 % were lost), not where the ray met the surface: that place is hidden, and nobody has its light. So under a near body a smooth floor shows the outline's surroundings drawn out, and a wood that ends behind the body is mirrored as if it went on.
