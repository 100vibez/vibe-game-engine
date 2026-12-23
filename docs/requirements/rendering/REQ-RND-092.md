# REQ-RND-092: Keep the maps of a still lamp

| Field | Value |
|---|---|
| ID | REQ-RND-092 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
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
