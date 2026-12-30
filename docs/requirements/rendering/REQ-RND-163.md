# REQ-RND-163: Still water shows how deep it is

| Field | Value |
|---|---|
| ID | REQ-RND-163 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1711, from a pond that looked like a painted sheet with a hard line for its shore |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-scene` |

## Requirement

A scene SHALL be able to say for level water how much light it takes on each metre, by colour, how deep it is, and where. The bed SHALL then be seen through the water, the less of it the deeper the water is, and the water SHALL begin at its shore without a line. Water that says nothing SHALL keep its picture.

## Rationale

`LevelWater` alone is one opaque mirror with one colour (REQ-RND-093). A viewer cannot tell a puddle from a lake, and the edge of the sheet is a hard line on the ground. The mesh of a flat sheet is too coarse to hold the depth: a pond of 110 × 75 m has 125 vertices. So the depth is a picture that a script makes ahead from the ground under the water.

## Acceptance criteria

1. `WaterDepth` on the entity of a `LevelWater` has the loss on each metre for red, green and blue, the greatest depth, and optionally a map: a picture, the place of its first point and its size, in the space of the entity, and the height of the highest ground beside the water. Without a map, or until it is loaded, the water is as deep as its greatest depth everywhere. Where the depth is zero there is no water: the ground is as it is without it, with its reflections. A `LevelWater` without the component gives the picture that it gave before, also after the component was there and was taken away.
2. After a depth `d`, light has gone `d` metres down and the way to the eye that the surface bends (1.333), and `exp(-loss × way)` of it is left. The colour of the water is that of its material, which the scene lights (REQ-RND-093, criterion 5); it comes in with the depth, each of red, green and blue by its own loss. With `WaterBed::FromPicture` the bed loses each colour by its own share; with `Blended` it has one share for all three, the mean of theirs. Both are less what the surface mirrors. At depths of 0.5, 1 and 2 m both are within 0.01 of this.
3. Between the points of the map the depth is mixed, and not what the map stores. On dry ground, also where the sheet is tucked into the bank, there is no water. The shore lies where the ground meets the water between two points, also where the bank is higher than the water is deep. From there the water begins over the first 3 cm of depth: half of it is there at 1.5 cm, and all of it at 3 cm.
4. The bed is lit as if there were no water: the sheet throws no shadow on it, and is in no depth, in no reflection probe, in no bounced light and in no ray of a lamp. What is no water in the same mesh, as a second height, stays in all of them (REQ-RND-093, criterion 1). Bounced light meets it as finely as it would in a mesh of that size without water, so what is small beside the whole mesh can be missing there (see [Limits](#limits)).
5. The water is drawn after the solid surfaces and before the reflections on the screen. A shiny wall beside it mirrors the water with the bed in it. A shiny stone under the water sends no ray, so that no reflection lies on top of the water; the same stone above the water has its reflection. Glass, sprites and with them smoke and particles take as much light from it as from ground. It has the fog of a surface at its own distance.
6. `RenderConfig::water_reflection` is `MirroredView`, as before, `CoarseMirroredView`, which draws less of the same view (REQ-RND-093, criterion 7), or `SkyAndProbes`, which the levels from Low to High have: the water mirrors the sky and the reflection probes as every other surface does, has the highlights of the sun and of lamps, and draws no view of the scene.
7. `scripts/water_depth.py` makes the map from a grid of heights. It refuses water without a bed, a bank that is lower than the water beside its outline, a grid that does not cover the outline, and a file of heights that is not the one named. A sheet that is tucked into the bank is no fault. A map with one point for each 0.25 m has less than 0.5 MB for a pond of 110 × 75 m.
8. The map holds numbers and no colours. It is read without the curve of sRGB, has one size and is never compressed in blocks, whatever the settings beside its file say. A colour that is made from the same file together with it keeps its own settings.
9. A camera below the surface gets a picture without broken pixels.
10. `RenderConfig::water_bed` is a choice of its own. With `Blended`, which the level Low has, the water is blended over its bed in one pass, without a copy of the picture or of the depth, and reads neither. With `FromPicture`, the default, which the levels from Medium on have, it reads the bed from a copy of the picture, and:
    - the depth of each pixel is that of the thing seen there, so the top of a stone 20 cm below the surface of deep water is as clear as a bed at 20 cm, within 2 %. The map still says where water is;
    - the ripples bend the way to the bed, and nothing that stands before or above the water comes into it, also not at its edges, and also not a thing that lies 2 mm above it.
11. The picture is copied only in a frame that has such water in it.
12. In clear water 15 cm deep, the shadow of a wide lamp by rays has the soft edge that it has on the bare bed, within 5 % of the light, on every level. The colour of the water itself has the shadow of the shadow maps.
13. A project chooses both in its settings, each apart from the other.

## The levels of quality

| Level | The bed (`WaterBed::of`) | What the water mirrors (`WaterReflection::of`) |
|---|---|---|
| Low | `Blended` | `SkyAndProbes` |
| Medium, High | `FromPicture` | `SkyAndProbes` |
| Ultra | `FromPicture` | `MirroredView`, yet without terrain (issue #1620) |

## What a viewer misses

- **With `SkyAndProbes` (Low, Medium, High):** the bank and what stands in the water are not mirrored unless a reflection probe holds them.
- **With `Blended` (Low):** the bed does not waver with the ripples. It fades evenly, instead of losing its red first; the colour of the water, which comes in by depth, still turns deep water green or brown. What stands in the water has the depth of the bed around it, and not its own. Clear water over a bright bed is grey-brown here, where the levels above are green.
- **With `MirroredView` (Ultra):** terrain is not drawn in the view yet (issue #1620). Beside such ground the water mirrors the models and the sky, and not the hillsides.
- **With `FromPicture`:** the bed is what the picture has. Where the ripples would show a part of it that a thing hides or that lies outside of the picture, the water shows the part straight below instead.
- **On every level:** the bed lies where it is drawn. A look into real water lifts it, by about a quarter of its depth from above.

## Limits

- **One body.** As with `LevelWater`, one body of water in a scene is drawn this way.
- **Size.** A map of 0.25 m a point is for ponds, pools and reaches of a river. For a sea or a long river the depth has to come at a coarser spacing or from the height field of the ground (#1620). The shader asks for the depth in one place, `shaders/surface/water_depth.wgsl`, so that a second source does not touch the look.
- **Small things in a large mesh.** The simplified copy of a mesh that bounced light meets joins the corners in each cell of a grid. The size of the cells comes from the whole mesh, its water included. What fits into one cell is in no level of the copy: a deck of 1 m in one mesh with 100 × 90 m of water can bounce no light, depending on where the borders of the cells lie, which start at the local origin of the mesh. The rays of a lamp meet it. In a mesh without water it is the same (#1743). A deck that is a mesh of its own, or has a material of its own in the model, bounces light.
- **Under water.** A look from below the surface is not part of this. The camera sees the sheet from below in the colour of its material, lit and without a look through it, and no water between itself and the scene.
- **Things under water.** A sprite or a pane that is below the surface is drawn over the water, as if it were before it. The blur of a lens and the smoothing over time take the distance and the motion of the bed.

## Precision of the map

The picture has 8 bits for each of three numbers:

| Channel | What it holds |
|---|---|
| Red | The square root of the depth over the greatest depth |
| Green | The distance to the nearest dry point, up to a reach of 8 m by default. Nothing reads it yet; it is for calmer ripples and a wet bank |
| Blue | On dry ground the square root of the height above the water, over that of the highest point beside a wet one. What is higher farther away has the greatest number |

The square root gives shallow water the finest steps. In a pond of 4.68 m, one step is 2.4 mm at a depth of 2 cm and 3.7 cm at the deepest point.

The mean of two square roots is not the square root of the mean. On a bank of 1 : 3, halfway between the dry point and one that is 83 mm deep, a sampler that mixes what is stored would give 21 mm in place of 42. So the shader reads the four points around a place, turns each into metres and mixes those. What is left is the rounding: at a depth of 2 cm at most 1.2 mm.

Blue puts the shore where the ground meets the water. With dry points at zero it would lie at the last dry point, up to one spacing too far out, and the water would already have some depth where the ground comes out of it. It has a scale of its own, `highest`. Counted from the greatest depth, a bank of 30 cm beside water of 5 cm was cut to 5 cm, and the shore lay 9 cm too far out, where the water is 36 mm deep and no longer fades. A map without `highest` is still read that way.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_163_water_without_a_depth_is_as_it_was` and `req_rnd_163_the_map_says_the_depth_between_its_points` in `crates/vibe-engine/tests/render_features/level_water_depth.rs`, `the_map_lies_where_the_entity_puts_it` in `crates/vibe-renderer/src/water/depth.rs`, `req_rnd_163_a_scene_gives_the_depth_of_water` in `crates/vibe-scene/tests/spawner_registry.rs`, `req_rnd_163_water_without_a_depth_of_its_own_is_no_water` in `level_water_depth_order.rs`; `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 2 | `req_rnd_163_the_bed_and_the_colour_follow_the_law_of_loss_at_known_depths`, with a formula of its own, for both ways to light a surface with both values of criterion 6. The bed and the colour are first compared with ordinary ground |
| 3 | `req_rnd_163_the_map_says_the_depth_between_its_points`, `req_rnd_163_the_water_begins_without_a_line`; `req_rnd_163_the_shore_lies_between_the_points_of_the_map`, which draws two points that `scripts/test_water_depth.py` finds in a map of the script |
| 4 | The test of criterion 2, which has the shadows of the sun; in `level_water_plane.rs` `req_rnd_163_a_second_height_keeps_its_light_its_depth_and_its_shadow` and `req_rnd_163_a_sheet_that_is_turned_is_what_it_is_from_the_start`; `req_rnd_163_a_reflection_probe_sees_the_bed_and_no_sheet` in `level_water_depth_order.rs`; `req_rnd_163_the_rays_of_a_lamp_go_through_water_with_a_depth` in `crates/vibe-engine/src/render/state/scene_objects/ray_tests.rs`, and `req_rnd_163_rays_meet_what_is_no_water_in_a_mesh_with_water` and the two tests `req_rnd_163_bounced_light_…` in `ray_tests/two_heights.rs` beside it, on hardware with rays; one of them goes through sizes from 1 m to 1 km. `req_rnd_163_a_copy_of_some_pieces_has_only_their_corners_at_every_size` in `crates/vibe-renderer/src/gi/proxy/pieces/tests.rs` compares each level of the simplified copy with one that is made from the triangles of its pieces alone, and `req_rnd_163_a_copy_of_some_of_eight_pieces_has_only_their_corners` beside it does so for a mesh of eight pieces |
| 5 | In `level_water_depth_order.rs`: `req_rnd_163_a_mirror_beside_the_water_shows_the_bed_in_the_colour_of_the_water`, `req_rnd_163_a_polished_stone_under_water_lays_no_reflection_on_top_of_it`, `req_rnd_163_the_same_stone_above_the_water_has_its_reflection`, `req_rnd_163_glass_and_sprites_stand_before_the_water`, `req_rnd_163_the_water_has_the_fog_of_its_own_distance` |
| 6 | `req_rnd_163_the_lowest_level_mirrors_the_sky_and_draws_no_view_for_it` |
| 7 | `scripts/test_water_depth.py`, one test for each thing that the script refuses |
| 8 | `numbers_are_kept_as_they_are_whatever_the_settings_say` in `crates/vibe-assets/src/gpu_texture/importer/tests.rs` |
| 9 | `req_rnd_163_a_camera_below_the_water_gets_a_picture` |
| 10 | In `level_water_bed.rs`: `req_rnd_163_what_stands_in_the_water_has_its_own_depth`, `req_rnd_163_ripples_move_the_bed_and_not_what_stands_before_the_water`, `req_rnd_163_what_lies_just_above_the_water_does_not_come_into_its_ripples` |
| 12 | `req_rnd_163_a_wide_lamps_shadow_has_its_soft_edge_in_clear_shallow_water` in `level_water_levels.rs`, which also asks that the water takes some of the light |

The shadow of a wide lamp across clear shallow water is shown on the levels side by side when the middle level is there (#1711).
