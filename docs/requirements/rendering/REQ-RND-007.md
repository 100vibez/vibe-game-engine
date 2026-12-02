# REQ-RND-007: Debug views match the picture

| Field | Value |
|---|---|
| ID | REQ-RND-007 |
| Area | Rendering |
| Priority | Low |
| Status | Accepted |
| Source | Found while writing the rendering guide (`devlog/status/rendering.md`) |
| Crates | `vibe-renderer` |

## Requirement

Each implemented debug view SHALL show its data at the same screen position as the surface it belongs to.

## Rationale

The depth, depth pyramid and shadow cascade views are drawn upside down, so they cannot be compared with the picture. The shadow map view is upside down too. The overdraw view tests against the finished depth, so it shows one layer everywhere and hides the problem it is meant to reveal.

## Acceptance criteria

1. In the depth and depth pyramid views, an object in the upper half of the picture appears in the upper half.
2. In the cascade view, the ground nearest to the camera has the colour of the first cascade.
3. The shadow map view shows the first cascade in its top left quarter.
4. In the overdraw view, a pixel covered by several objects is brighter than a pixel covered by one, also when the objects hide each other.

## Verification

One rendering feature test for each criterion.
