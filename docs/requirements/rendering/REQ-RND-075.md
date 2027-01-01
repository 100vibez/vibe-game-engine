# REQ-RND-075: A region far brighter than middle grey keeps its detail

| Field | Value |
|---|---|
| ID | REQ-RND-075 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #967, also seen in #894 and #963; issue #999; `docs/decisions/ADR-0125-local-exposure-from-a-bilateral-grid.md` |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

With `local_exposure` set to `LocalExposure::BilateralGrid`, the renderer SHALL give each region of the picture that is far brighter than middle grey a lower exposure of its own, so that the tone curve does not turn it into a flat white area, SHALL keep apart the lit and the shaded parts inside such a region, and SHALL leave the detail inside such a region, and every part of the picture that is not far brighter than middle grey, as it is.

## Rationale

From inside the demo's Room, exposed for its lamps at EV100 7.2, the daylit house that the window shows has a light of 2.4 to 3.6 after the exposure, 3.7 to 4.3 stops above middle grey (measured in the light before the tone curve; the wall beside the window has 0.04). The ACES curve maps that range to 245 to 250 of 255: a lower right pane of the window had 6 levels, with a spread (standard deviation) of 1.1 levels. One exposure cannot show both the room and the street; a camera cannot either, but the eye and shipped renderers keep the outside visible by an exposure that differs across the picture.

With a street of houses in the sun outside the window (#992), the first form of local exposure, which compressed every region above the start by the same ratio, made the street pale and milky (#999). Measured in the light before the tone curve, from (0.5, 1.6, 2.0): sunlit plaster 6.4 stops above middle grey, shaded plaster 4.3, dark glass 1.6. Each of them is a region of its own in the grid, so all three were compressed to a fifth of each stop above the start: sun and shade came out 9 levels of 255 apart, the glass 37 levels below the plaster, and the sun sat on the shoulder of the curve. A street seen from a room must stay a street in sun and shade: the region as a whole may be darker, but the differences inside it may not vanish. A bright fringe along the window's frame and mullion was the glow (bloom) of the street's light before local exposure, which stayed as it was over the dark wood while local exposure darkened the street by 4 stops: on the mullion, 12 levels without bloom and 111 with it, from 1 m inside the window.

The issue also showed a white area with a jagged glare beside it in the editor's view of #963. Switching one thing off at a time showed what that is: the camera of that view sits 0.7 m below and 0.6 m in front of the Room's ceiling lamp. The white area is the lamp's shade (2,500 cd/m², 14 after the exposure, 6.3 stops above middle grey), filling the upper left of the view, and the glare is the brass arms of the lamp, 0.3 m from its light of 900 cd. With the lamp off both are gone; bloom, the reflections on the screen and the probes do not make them.

## Acceptance criteria

1. In a picture of a wall with a light of 0.05 and a window in it of stripes of 2.0 and 2.83, about 5 pixels wide, the window spreads from its 10th to its 90th percentile over at least 12 levels of 255 with local exposure, and over at least twice as many as without it.
2. Less than 1 % of the pixels of that window are white in all channels, and the window stays brighter than the wall by more than 0.4. A small lamp of 50 stays white.
3. The wall at least 1.5 m from the window changes by at most 1 level.
4. A picture in which nothing is more than half a stop above middle grey is the same to the byte with and without local exposure.
5. `RenderConfig::default()` has no local exposure; the render settings of a project choose it with `"local_exposure": true`, and a new project has it.
6. In the demo's Room, seen toward the window from (0.5, 1.6, 2.0), the lower right pane of the window is no longer at the shoulder of the curve: its mean is below 225 of 255 and it has more than 6 levels.
7. In a picture of a wall with a light of 0.05 and a window in it through which a street shows in bands 0.6 m wide of sunlit (16.3) and shaded (3.6) wall, 6.5 and 4.3 stops above middle grey, a sunlit band is at least 30 levels of 255 brighter than the shaded band beside it with local exposure, the shaded band is more than 60 levels brighter than the wall, and less than 1 % of the street's pixels are white in all channels.
8. With bloom, a dark frame 0.4 m wide across a window of 16.3 is at least 80 levels darker than the window with local exposure, and still lighter than without bloom by more than 20 levels: it keeps a glow, but not one brighter than the window.
9. In the demo's Room with the street of #992, seen from (0.5, 1.6, 2.0) toward (5.5, 1.7, −1.0), sunlit and shaded plaster are at least 20 levels apart, the dark glass of a window of the facade at least 50 levels below the plaster around it, and nothing of the street is white.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_rnd_075_a_bright_window_keeps_its_detail`, `req_rnd_075_a_small_lamp_stays_white` in `crates/vibe-engine/tests/render_features/local_exposure.rs`, on the GPU |
| 3 | `req_rnd_075_the_wall_away_from_the_window_stays` in the same file |
| 4 | `req_rnd_075_a_picture_without_such_light_stays_the_same` in the same file |
| 5 | `req_rnd_075_local_exposure_is_a_choice_of_new_projects` in `crates/vibe-renderer/src/render_choices/tests.rs` |
| 6 | Inspection: pictures of the demo before and after, listed in the pull request of #967 |
| 7 | `req_rnd_075_sun_and_shade_through_a_window_stay_apart` in `crates/vibe-engine/tests/render_features/local_exposure.rs`, on the GPU |
| 8 | `req_rnd_075_glow_does_not_light_up_a_dark_frame` in the same file |
| 9 | Inspection: pictures of the demo before and after, with their measurements, listed in the pull request of #999 |

## Notes

Before #992, the view through the Room's window was a plain wall in the shade, 12 m away, with 0.4 stops between its 10th and 90th percentile in the light before the tone curve; criterion 6 was measured on that view.

Sun and shade keep their contrast when they lie within a few cells of the grid of each other (about a twentieth of the width of the picture), as on a facade with shadows across it. The contrast kept inside a bright region darkens a lit surface of the room right next to it, smoothly, by up to 1.8 stops (ADR-0125, addition of issue #999). Two large areas of sun and of shade far apart in the picture are two regions, each compressed by itself, as before (ADR-0125, addition of issue #999).
