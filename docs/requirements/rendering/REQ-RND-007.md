# REQ-RND-007: Debug views match the picture

| Field | Value |
|---|---|
| ID | REQ-RND-007 |
| Area | Rendering |
| Priority | Low |
| Status | Verified |
| Source | Found while writing the rendering guide (`devlog/status/rendering.md`); criterion 5 from issue #801 |
| Crates | `vibe-renderer` |

## Requirement

Each implemented debug view SHALL show its data at the same screen position as the surface it belongs to.

## Rationale

Before this was implemented, the depth, depth pyramid, shadow cascade and shadow map views were drawn upside down, so they could not be compared with the picture. The overdraw view tested against the finished depth, so it showed one layer everywhere and hid the problem it is meant to reveal.

## Acceptance criteria

1. In the depth and depth pyramid views, an object in the upper half of the picture appears in the upper half.
2. In the cascade view, the ground nearest to the camera has the colour of the first cascade.
3. The shadow map view shows the first cascade in its top left quarter.
4. In the overdraw view, a pixel covered by several objects is brighter than a pixel covered by one, also when the objects hide each other.
5. The cascade view colours each pixel by the finest map of the sun that contains its place in the world, the map that the picture reads there, for a perspective and for an orthographic camera, and grey where no map does. The view of an orthographic camera 400 m back is that of one 40 m back.

## Verification

| Criterion | Test |
|---|---|
| 1 | `depth_views_are_the_right_way_up` in `crates/vibe-engine/tests/render_features/debug_views.rs` |
| 2 | `cascade_view_shows_the_nearest_cascade_at_the_bottom` |
| 3 | `shadow_map_view_shows_the_casters` |
| 4 | `overdraw_view_counts_hidden_surfaces` |
| 5 | `req_rnd_007_the_view_of_the_cascades_follows_an_orthographic_camera` in `crates/vibe-engine/tests/render_features/orthographic_view.rs`: red in the middle of the view, where the cascades of an orthographic camera are centred (REQ-RND-006, criterion 5), and another colour 35 m away; the pictures from 40 m and 400 m back are the same |
| 1, at a render size smaller than the display | `debug_views_are_shown_when_the_render_size_is_smaller`: the depth view at half the render size matches the one at full size (pull request #315) |

## Notes

The cascade view chose the map by the distance from the camera, which it took from the depth with the formula of a perspective camera, and compared with the reach of each map. With an orthographic camera that distance was wrong, and since #814 the maps of such a camera are not centred on its position (issue #801). It now finds the place of the pixel in the world and asks the maps as `sun_reaches` in `surface/sun_cascades.wgsl` does. The sky is beyond every map, so it is grey, where it had the colour of the last map before.
