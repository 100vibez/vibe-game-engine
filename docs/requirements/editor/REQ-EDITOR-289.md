# REQ-EDITOR-289: A new scene has a subtly varied ground surface

| Field | Value |
|---|---|
| ID | REQ-EDITOR-289 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #1031, third editor review, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1031#issuecomment-7897071079) |
| Crates | `vibe-editor`, `vibe-scene`, `vibe-renderer` |

## Requirement

The floor of a new daylight scene SHALL show fine, neutral surface variation that leaves the grid, objects and their shadows readable.

## Rationale

The uniform matte grey in `crates/vibe-editor/src/scene/starter.rs` follows REQ-EDITOR-097. With the grid off it offers little sense of distance. Raising the albedo or changing the exposure would also change the contrast of the grid or of the first object placed on the floor.

## Acceptance criteria

1. Every daylight creation route of REQ-EDITOR-097 gets the same surface, including with no project and offline. Detail stays fixed to the floor as the eye moves, persists in the saved scene and is visible in the game with the grid absent. It needs no user-supplied file. Opening an existing uniform floor leaves it uniform. New Empty Scene stays empty (REQ-EDITOR-098).
2. Keep the four entities and defaults of REQ-EDITOR-097 except for the uniform finish. Keep Floor's neutral base colour (0.3 per channel), metallic 0, roughness 1, dimensions, level top, static collider and shadow reception. Detail changes no silhouette or contact. Keep the start view, sun, sky and camera, and all lighting, exposure, close and landing limits in criteria 2–6 of that requirement.
3. In the settled start view without grid or overlays compare the floor with the same view of the original plain material. In each of four equal quadrants of the central half-width of the bottom third, the 95th minus the 5th percentile of the signed green-channel difference is 3 to 6 levels on an 8-bit picture. In each quadrant the mean signed difference in each colour channel is within one level of zero and no channel changes by more than four levels at any pixel. Across the floor, the largest and smallest signed channel differences at each pixel differ by at most two levels, or three on a graphics card that reads the stored colours around the floor's in uneven steps, the largest more than 1.2 times the exact step. In the first ten rows of floor starting two pixels below the horizon no channel changes by more than two levels.
4. Keep REQ-EDITOR-180, including grid coverage to the horizon, motion, axis colours and line strength on the new surface in Start and Top. At each sampled line in both views, the strongest line pixel in the 5 × 5 neighbourhood must stand at least six summed RGB levels apart from every floor colour in the same neighbourhood with the grid off. With the grid off there are no lines marking grid cells or visible tile boundaries. During a tenth-pixel camera turn with the grid off, the change introduced by the detail over the same plain-floor turn must be at most three summed RGB levels per floor pixel, measured on the 0–255 scale before rounding to 8 bits.

## Verification

Tests named `req_editor_289_*` under `crates/vibe-editor/tests/` cover the creation routes in `new_scene.rs`, the grid in `viewport_renderer/grid.rs`, paired pictures in `viewport_renderer/grid_floors/ground.rs` and the unrounded turns in `viewport_renderer/grid_floors/ground/motion.rs`. REQ-EDITOR-097 also checks the material in `crates/vibe-editor/src/scene/starter.rs`.

On an RTX 2080 SUPER the largest turn change was 1.494 at every size of the picture from 640 × 360 to 3840 × 2160, with the floor's triangles divided ([REQ-RND-120](../rendering/REQ-RND-120.md)); with the two triangles of 2000 m it was 6.47 to 11.70. That card reads the stored colours as multiples of 1/512, so its steps are uneven, the largest 1.40 times the exact one (0.99 on the software driver), and the channels of a pixel can be three levels apart: the test of criterion 3 measures the largest step and allows three where it is over 1.2 ([ADR-0198](../../decisions/ADR-0198-long-triangles-of-built-in-shapes-are-divided.md)).

On Apple M5 the four spreads were 5, 4, 5 and 5, with a maximum channel change of 4. The smallest grid margins were 26 in Start and 31 in Top. On the floating-point display target the largest turn changes were 1.121 at 640 × 360 and 1.245 at 1280 × 720. A manual control with `ground_weight` returning 1 gave 15.688 and 14.817 respectively and failed the test. The paired pictures showed no tile boundaries. Repeat as follows.

- **1–2.** Check all creation routes, round trip and an old plain scene. Compare two views of the same floor patch against its world coordinates. Check a game view from the active camera after reopening without network access. Retain the one-metre box tests of REQ-EDITOR-097 at their original sample positions, including the 10% direct-light limit, shadow ratio 0.065–0.33, face contrast and 244/255 ceiling. Retain the fall and character tests.
- **3.** Use the 640 × 360 pixel Viewport test with fresh preferences, the default Lit view, no selection and no added objects. Replace only the control's material with the original plain one. Subtract control from candidate before taking nearest-rank percentiles. Use columns 160–479 and rows 240–359 split at 320 and 300, and rows 92–101 across the picture. A plain copy must fail the lower bound.
- **4.** Keep the existing grid and grid-floor controls and their limits. Repeat with the new material intact. At each `on_lines` point in `grid_floors.rs`, take the pixel with the largest sum of absolute RGB changes between grid on and off, breaking ties in row order from top left. Compare its grid-on RGB with each of the 25 grid-off pixels using the same sum of absolute channel differences. Record the minimum. A bright or dark fleck matching the line elsewhere in that patch must fail even when the change at the line itself passes.
- **4, motion.** Repeat the five poses of `grid.rs` with the grid off, starting both at the default pitch and at 1° down from 17 cm above the floor, at 1× and 2×. Turn by a tenth of a pixel per step. At every pose render the detailed and plain floors with identical settings and settling. At each screen pixel showing floor in both adjacent poses, subtract plain RGB from detailed RGB using signed arithmetic on the 0–255 scale before rounding either image to 8 bits, without clipping. Subtract the preceding pose's residual from the current residual, then sum the absolute values of its three channels. Report the maximum and its location for each turn.
- **4, sensitivity.** Repeat those turns with the same pattern, phase, scale and amplitude deliberately sampled at a single point without surface filtering. This control must exceed three on at least one turn. If it passes all turns, report the test as insensitive and leave criterion 4 unverified. Inspect paired grid-on and grid-off views for seams, pattern and motion.

## Notes

REQ-EDITOR-097 criterion 1 now specifies the detail. REQ-EDITOR-180 retains a plain control using Mesh. Measure motion before rounding so independent rounding of the four samples cannot change the result. Six summed levels reserve a third of the 18-level readable grid effect as separation from nearby detail. Three allow one level per channel on average for a tenth-pixel step, half that separation. A jump between opposite four-level extremes could otherwise change a pixel by 24 summed levels. Verify them with paired pictures at implementation. Grid-on minus grid-off alone can cancel the surface pattern. The extra margin tests the line against nearby detail. It does not replace the 18-level readability minimum for dark and mid floors or the 90% strongest and faintest checks for the plain floor.

ADR-0155 covers the mapping, builds and older readers. The physical sky, aerial perspective and sharp horizon remain unchanged.
