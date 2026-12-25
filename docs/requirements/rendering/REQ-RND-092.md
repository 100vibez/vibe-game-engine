# REQ-RND-092: Keep the maps of a still lamp

| Field | Value |
|---|---|
| ID | REQ-RND-092 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1293 |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

Each point-light face or spot-light shadow map SHALL retain its depth between frames while its projection, ownership, exclusions and caster depths remain valid. A change affecting its depth SHALL be visible on the first frame that uses the change.

## Rationale

In the measured game scene a second lamp added 0.80 ms on the Apple M5 even when the lamp and its casters were still. Keeping depth avoids that draw work while preserving the game picture.

## Acceptance criteria

1. After warm-up a still scene records zero lamp-map depth passes. Count each redraw by its reason. Pictures match a fresh redraw bit for bit.
2. Movement and animation, spawn, despawn, hide/show, changes of mesh or cutout, including a late or reloaded texture, update all affected faces in the same frame. Check both the former and current bounds. Moving a caster excluded from a lamp leaves its maps alone.
3. Reassignment of a physical layer, a different projection including near plane or spot angle, changed exclusions, resolution or device invalidate affected depth. Views and worlds sharing a renderer cannot inherit incorrect depths.
4. A recording that was never submitted or whose submission was refused cannot validate a layer. Missing an interval of caster changes invalidates retained depth.
5. Compared with develop in the same 24-face workload with many movers, retaining maps does not measurably slow a fully changing scene. Report the cost of a single mover amongst still casters, including the number of faces redrawn.

## Verification

Run the `req_rnd_092` tests in the renderer and engine libraries and in `render_features`. The timing fixture `measure_req_rnd_092_lamp_map_cost` takes `VIBE_MOVERS=0`, `1` or `512`. It reports per-frame CPU recording, GPU lamp-map time and elapsed frame time after warm-up.

## Notes

The current depth shader reads mesh vertices and the object's model matrix. Transform animation uses the same old and new bounds as ordinary movement. Replacing mesh data changes the GPU buffers. A future skinning, morphing or other in-place mesh producer must invalidate its changed caster bounds before using retained layers.

The array belongs to the shadow pass and its layers are stored for later sampling. A new device creates its own pass and array. On a backend where a submission cannot be confirmed the renderer conservatively redraws the layer.

Built with #1301. Nine tests name this requirement. In `crates/vibe-engine/tests/render_features/kept_lamp_maps.rs`: `req_rnd_092_moved_hidden_replaced_and_removed_casters_match_fresh_maps`, `req_rnd_092_excluded_motion_and_lamp_projection_match_fresh_maps`, `req_rnd_092_spot_and_caster_leaving_reach_update_on_first_frame`, `req_rnd_092_face_counts_with_one_or_many_movers` and `req_rnd_092_stationary_cutout_changes_only_its_cutoff`. In `crates/vibe-engine/src/render/state/scene_objects/reload_tests.rs`: `req_rnd_092_kept_shadow_updates_when_cutout_arrives_and_reloads`. In `crates/vibe-renderer/src/pass/local_shadow_pass/tests.rs`: `req_rnd_092_unsubmitted_world_and_missed_changes_redraw` and `req_rnd_092_untracked_frames_redraw_in_place_until_retention_resumes`. In `crates/vibe-renderer/src/graph/imports.rs`: `req_rnd_092_destroyed_device_does_not_confirm_a_recording`. Two more are measurements, ignored by default: `measure_req_rnd_092_lamp_map_cost` and `measure_req_rnd_092_still_neighbour`.

Left for `Verified`: no test replaces the device of a renderer or draws two views with one renderer (criterion 3), and none animates a caster (criterion 2; the first paragraph above says why movement stands for it). The measurement of criterion 5 is in #1301 only, on the RTX 2080 Super: with 512 movers the median CPU time of recording rose by 0.003 to 0.048 ms, and one mover redrew 9 of 24 faces.
