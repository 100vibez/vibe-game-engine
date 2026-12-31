# REQ-RND-174: A near body does not take the reflection away from the surface under it

| Field | Value |
|---|---|
| ID | REQ-RND-174 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1753, found from the driver's seat on the mountain road (#1589) |
| Crates | `vibe-renderer` |

## Requirement

A body that is much nearer to the camera than what a surface mirrors SHALL NOT change the reflection of that surface only because the rays pass behind the body on the screen:

- Where a ray goes behind such a body and comes out on the far side of a surface that lies farther away than the ray was when it went into hiding, the search SHALL count that surface as hit.
- A ray that such a body hides to its end has no answer. It SHALL count as if it had not been sent, and the rays beside it on the same surface answer for it. Where none of those has an answer either, the surface keeps the reflection of the sky or of its probe.
- The light at a hit SHALL NOT be read so wide that such a body is read with it.

A ray that comes out in front of everything goes on as before, and one that comes out before the sky brings back nothing.

## Rationale

The search follows a ray over the screen and compares it with the one surface that the camera sees at each place. Behind a near body it sees nothing of the ray. A road at a flat angle mirrors the wood behind it and is dark. From the driver's seat the door mirror, the pillar and the roof of the car stand on the screen above that road: most of its rays went behind them and never came out, counted as rays that had reached the open sky, and left the road as bright as the sky. The part of the road whose rays pass between the bodies had its right, dark reflection, which looked like a smear beside the door mirror. Next to the bodies it was darker still, because their dark surface was read with the light at the hits.

## Acceptance criteria

A metal floor of roughness 0.35 before a wall, with a dark body one metre before the camera, at 960 by 540. The light is compared along a row of the floor under the body, from 160 pixels left of its middle to 160 pixels right, with the picture without the body, in parts of what the wall gives when it glows.

1. A body of 0.35 m by 0.35 m, behind which the rays come out: a difference of less than 15 %, at the medium and at the high level. (Before, at the medium level: 94 %. Measured: 9 % at both.)
2. A pillar 0.1 m wide that goes out of the picture at the top, so that the rays behind it never come out: less than 15 %, at both levels. (Before, with the first of the three rules alone: 74 % at the medium level. Measured: 4 % and 3 %.)
3. Both before a wall that does not glow, at the medium level: less than 2 %. The sky does not show through. (Before, for the pillar: 3 %.)
4. The criteria of REQ-RND-079 and REQ-RND-153 keep passing.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_174_a_near_body_keeps_no_reflection_from_the_floor_under_it` in `crates/vibe-engine/tests/render_features/reflection_behind_bodies.rs` |
| 2 | `req_rnd_174_a_pillar_keeps_no_reflection_from_the_floor_under_it` |
| 3 | `req_rnd_174_a_near_body_adds_no_light_to_the_floor_under_it` |
| 4 | `req_rnd_079_*` and `req_rnd_153_*` |

## Notes

What a hidden ray met has no light on the screen. The place that is mirrored instead is beside the outline of the body, by twice the width that the light at a hit is read with. So under a near body a smooth floor shows the surroundings of the outline drawn out.

"Much nearer" is less than half as far as the ray where it goes into hiding, or as the hit. A ray that stays hidden behind something farther, such as a tree, still counts as one that reached the sky. A body between that and the hit is still read with the light.

The lowest level has no picture of the reflection (REQ-RND-153): there the four nearest rays answer for a lost one, and no others.
