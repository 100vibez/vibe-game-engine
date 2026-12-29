# REQ-RND-157: An object can be told to cast no shadow

| Field | Value |
|---|---|
| ID | REQ-RND-157 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1313, from water that drifts among lamps and from the far backing of a wood under a low sun |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-scene` |

## Requirement

An object SHALL be able to say that it casts no shadow. The sun and every lamp SHALL honour it. A scene file SHALL be able to say it for an entity and a model file for a node. An object that says nothing SHALL cast its shadow as before.

## Rationale

Some things are seen and must not shade. The far backing of a wood closes the view, and under a low sun its shadow would lie across the whole road. A sheet of water throws a shadow that nobody sees, and when it drifts, every lamp around it draws its shadow maps again in each frame. Until now only a lamp could leave out entities, each lamp by a list of its own, and the sun could not.

## Acceptance criteria

1. `Mesh::cast_shadows` of an entity says whether it casts a shadow. It is `true` when a scene file does not have it, and it is not written when it is `true`. With `false` nothing of the entity is drawn into a shadow map of the sun or of a lamp, and the traced shadow of a lamp does not find it. The entity is drawn and lit as before, and shadows of other things fall on it.
2. A node of a model file with `"extras": {"cast_shadows": false}` casts no shadow, with everything that hangs on it. Any other value, and no value, casts. A pack has it. A part of a model casts if its node and the entity that shows the model both say so; what casts and what does not is drawn apart, also where it shares a material.
3. A scene and a model without the switch give the pictures that they gave before.
4. An object that casts no shadow has no shadow map drawn again when it moves, appears or goes: not a kept map of a lamp, and not a map of the sun. An object that stops or begins to cast has the maps that see it drawn again once.
5. The switch is honoured by the sun alone and by a lamp alone. It is asked where the objects of a shadow map are chosen, so it costs the same on every level of hardware and has no level of its own.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_157_a_mesh_casts_a_shadow_unless_the_scene_says_no` in `crates/vibe-renderer/src/mesh/component.rs`, `req_rnd_157_what_casts_no_shadow_darkens_nothing_under_the_sun_or_a_lamp` in `crates/vibe-engine/tests/render_features/no_shadow.rs`, `req_rnd_157_what_casts_no_shadow_is_not_among_the_rays_of_a_lamp` in `crates/vibe-engine/src/render/state/scene_objects/ray_tests.rs` |
| 2 | `req_rnd_157_a_node_says_that_it_casts_no_shadow` in `crates/vibe-assets/tests/model_nodes.rs`, `req_rnd_157_a_pack_keeps_what_casts_no_shadow` in `crates/vibe-assets/src/model/tests.rs`, `req_rnd_157_what_casts_and_what_does_not_are_meshes_apart` in `crates/vibe-engine/src/render/mesh_cache.rs`, `req_rnd_157_a_node_of_a_model_says_that_it_casts_no_shadow` in `no_shadow.rs` |
| 3 | `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 4 | `req_rnd_157_what_casts_no_shadow_and_moves_has_no_shadow_map_drawn_again` in `no_shadow.rs` |
| 5 | The first test of criterion 1, which has the sun alone and a lamp alone |

## Notes

Not covered: shadows at a contact that are found in the picture, ambient occlusion, bounced light and reflections still see the object, because it is there. The reach of the shadow maps of the sun counts every object as before. The list of entities that one lamp leaves out (REQ-RND-092) stays as it is. The editor has no row for the switch yet; it keeps a value that a scene file has.
