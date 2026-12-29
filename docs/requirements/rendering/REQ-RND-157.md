# REQ-RND-157: An object can be told to cast no shadow, or only to cast one

| Field | Value |
|---|---|
| ID | REQ-RND-157 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1313, from water that drifts among lamps, from the far backing of a wood under a low sun, and from far trees whose drawn shape cannot cast the outline of their crowns |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-scene`, `vibe-editor` |

## Requirement

An object SHALL be able to say that it casts no shadow, and that it only casts a shadow and is not seen. The sun and every lamp SHALL honour both. A scene file SHALL be able to say it for an entity and a model file for a node. An object that says nothing SHALL be seen and cast its shadow as before.

## Rationale

Some things are seen and must not shade. The far backing of a wood closes the view, and under a low sun its shadow would lie across the whole road. A sheet of water throws a shadow that nobody sees, and when it drifts, every lamp around it draws its shadow maps again in each frame. Until now only a lamp could leave out entities, each lamp by a list of its own, and the sun could not.

Other things shade and must not be seen. A tree far away is drawn as two crossed planes, which cannot cast the outline of its crown, while its shadow still falls on a road that is near. One square that faces the sun casts that outline, if it is in no picture.

## Acceptance criteria

1. `Mesh::shadow` of an entity is `casts`, `none` or `only`. It is `casts` when a scene file does not have it, and a scene file does not get it when it is `casts`; a scene with another value is not read. The bytes of a scene in a pack always have it. With `none` nothing of the entity is drawn into a shadow map of the sun or of a lamp, and the traced shadow of a lamp does not find it; the entity is drawn and lit as before, and shadows of other things fall on it. With `only` the entity casts in all of these as with `casts`.
2. A node of a model file with `"extras": {"shadow": "none"}` or `"only"` says the same for itself and everything that hangs on it. No value casts and is seen, and so does any other value, which is reported when the model is read. A pack has it, and refuses a value that is none of the three. A part of a model is seen if its node, every node above it and the entity that shows the model let it be seen, and casts if all of them let it cast; parts that differ in this are drawn apart, also where they share a material.
3. A scene and a model without the field give the pictures that they gave before.
4. An object that casts no shadow has no shadow map drawn again when it moves, appears or goes: not a kept map of a lamp, and not a map of the sun that stays where it is placed. The maps of the sun are placed by every object, also by one that casts none, because it takes the shadows of others (see the notes): an object that changes where they are placed has them drawn again, as a camera that moves has. An object that stops or begins to cast has the maps that see it drawn again once. An object that stops or begins to be seen and casts as before has no shadow map drawn again.
5. The field is honoured by the sun alone and by a lamp alone. It is asked where the objects of a shadow map and of a view are chosen, so it costs the same on every level of hardware and has no level of its own.
6. What only casts is in no view that shows the scene: not in the picture of the camera in either way to light a surface, not in the depth of the camera, not in the glow that a body beside the picture sends into it, not in the motion of objects, not in a reflection probe, not in the mirror of level water, and bounced light does not meet it. Level water on it is not drawn. A picture that is kept from frame to frame, as that of a reflection probe, is made again when an object stops or begins to be seen. A list of objects for a view leaves it out unless the list is asked for what casts.
7. The viewport of the editor shows what only casts in one colour while a scene is edited, whatever its material is and with the holes that a masked material has, so that an author finds it, and a click selects it by its triangles as every other mesh. In play, and in a game, it is never drawn, and a click in the viewport goes through it to what is drawn behind it: a game says no place for an entity whose mesh only casts (REQ-CORE-027), and the editor leaves out the nodes of a model that only cast. The switch for it, `RenderConfig::debug.shadow_only_shown`, is off unless the viewport of an editor sets it.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_157_a_scene_says_what_a_mesh_does_about_shadows` in `crates/vibe-renderer/src/mesh/component.rs`, `req_rnd_157_the_shadow_of_a_mesh_is_kept_in_text_and_in_bytes` in `crates/vibe-scene/tests/encoding.rs`, `req_rnd_157_what_casts_no_shadow_darkens_nothing_under_the_sun_or_a_lamp` in `crates/vibe-engine/tests/render_features/no_shadow.rs` (also `only`, whose shadow is that of `casts`), `req_rnd_157_what_casts_no_shadow_is_not_among_the_rays_of_a_lamp` in `crates/vibe-engine/src/render/state/scene_objects/ray_tests.rs` |
| 2 | `req_rnd_157_a_node_says_what_it_does_about_shadows` in `crates/vibe-assets/tests/model_nodes.rs`, `req_rnd_157_a_pack_keeps_what_a_node_says_about_shadows` and `req_rnd_157_a_pack_with_another_value_for_a_shadow_is_refused` in `crates/vibe-assets/src/model/tests.rs`, `req_rnd_157_what_differs_in_being_seen_or_casting_is_meshes_apart` in `crates/vibe-engine/src/render/mesh_cache.rs`, `req_rnd_157_a_node_of_a_model_says_what_it_does_about_shadows` in `no_shadow.rs` |
| 3 | `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 4 | `req_rnd_157_what_casts_no_shadow_and_moves_has_no_shadow_map_drawn_again` in `no_shadow.rs`; in `no_shadow/maps.rs`, each with a sun and a lamp whose maps are counted apart, `req_rnd_157_what_casts_no_shadow_comes_and_goes_without_a_shadow_map_drawn_again`, `req_rnd_157_shadow_maps_are_drawn_again_once_when_casting_stops_or_begins`, `req_rnd_157_no_shadow_map_is_drawn_again_when_only_being_seen_changes` and `req_rnd_157_what_casts_no_shadow_still_places_the_maps_of_the_sun` |
| 5 | The GPU test of criterion 1, which has the sun alone and a lamp alone |
| 6 | One test for each kind of view in `crates/vibe-engine/tests/render_features/shadow_only.rs`: `req_rnd_157_what_only_casts_is_not_in_the_picture_of_the_camera`, `..._is_not_in_the_depth_of_the_camera`, `..._does_not_glow_into_the_picture`, `..._moves_nothing_in_the_picture`, `..._is_not_in_a_reflection_probe`, `..._is_not_mirrored_in_water`, `..._bounces_no_light`; in `shadow_only/other_views.rs`, `req_rnd_157_level_water_on_what_only_casts_is_not_drawn` and `req_rnd_157_a_kept_reflection_follows_what_is_seen`, which changes one cube on a renderer that runs and compares what stays in a mirror with what stays of a cube that is removed. Each of the first seven takes the picture without the thing, with it as it only casts and with it as it is seen: the third has a trace of the thing in that view, the second has none of it, and the shadow lies on the floor. The picture of the camera is tested in both ways to light a surface |
| 7 | `req_rnd_157_an_editor_shows_what_only_casts_in_one_colour` in `shadow_only.rs`, `req_rnd_157_an_editor_shows_one_colour_whatever_the_material_is` in `shadow_only/other_views.rs`, `req_rnd_157_what_only_casts_is_shown_while_a_scene_is_edited_and_not_in_play` in `crates/vibe-editor/src/session/rendering.rs`, `req_rnd_157_a_click_in_play_goes_through_what_only_casts` in `crates/vibe-editor/src/session/game_sight.rs` (the same ray in both modes), `req_rnd_157_a_node_that_only_casts_is_met_only_where_it_is_shown` in `crates/vibe-editor/src/shapes.rs`, `req_rnd_157_a_game_says_no_place_for_a_mesh_that_only_casts` in `crates/vibe-engine/src/editor_channel/sight_tests.rs`. The holes of a masked material in the one colour are kept by leaving its base picture and its alpha as they are, and have no test of their own |

## Notes

Not covered for `none`: shadows at a contact that are found in the picture, ambient occlusion, bounced light and reflections still see the object, because it is there. Not covered for `only`: effects that work on the picture cannot see it, so it has no contact shadow and no ambient occlusion of its own; a reflection probe is still drawn again when it moves. A reflection probe that is drawn again for a thing that goes or stops being seen keeps a rest of it in its mirrors until it is drawn the next time, as it does for every thing that goes. There is no value for the sun alone. The reach of the shadow maps of the sun, the boxes of models and colliders count every object as before. The list of entities that one lamp leaves out (REQ-RND-092) stays as it is. The inspector of the editor has no row for the field yet; the editor keeps a value that a scene file has.
