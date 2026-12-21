# REQ-CORE-028: A game can turn a live entity and its descendants off and on

| Field | Value |
|---|---|
| ID | REQ-CORE-028 |
| Area | Core |
| Priority | High |
| Status | Accepted |
| Source | [Issue #908](https://github.com/100vibez/vibe-game-engine/issues/908), demo milestone M3, gap G13, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/908#issuecomment-7897068653) |
| Crates | `vibe-core`, `vibe-engine`, `vibe-scene`, `vibe-renderer`, `vibe-physics`, `vibe-physics-2d`, `vibe-audio`, `vibe-editor` |

## Requirement

A game SHALL be able to suspend and reactivate a live entity and its descendants
on the next frame, preserving their identity and state across the interruption.

## Rationale

The Archive needs to turn lamps on in sequence and make a passage usable with its
visible geometry. Setting intensity to zero leaves the lamp in the collection in
`crates/vibe-engine/src/render/extraction.rs`. Removing the branch loses game state.
A switch outside the branch needs to find it again while it is off.

## Acceptance criteria

1. **Time and identity.** An ordinary request during frame N leaves both local
   and effective state unchanged for the rest of N, including later systems in
   Update, Derive, Collect and Draw. Apply it before Input of N+1. Requests
   between frames, including startup before the first frame, take effect before
   the next Input. The last request
   in execution order wins, even with zero or several fixed steps
   ([frame phases](REQ-CORE-010.md)). Repeating a state has no effect.
   Entity handles, scene IDs where present, parent links and component values
   survive both changes. A stale request cannot affect a replacement entity.

   Initial state is separate. A newly spawned branch can start off before its first
   participation, including a scene loaded during Input. Initial state applies
   before the first active query, physics step, sound or picture. An ordinary
   request in Update would be too late to prevent a flash.
2. **Hierarchy and queries.** Each live entity starts locally on unless initialized
   off. It is active only when it and every ancestor are locally on. Existing
   unfiltered game queries still include inactive entities. A game can opt into
   active-only results, inspect both states and edit a suspended entity.
   Turning a parent on preserves independent child choices, including changes
   made while the parent was off. A new child inherits the effective state of
   its parent immediately, subject to its own local choice. An existing child
   moved during a frame keeps its effective state through that frame. Use its
   new ancestry at the next frame boundary. Game edits made while off survive.
   No missed simulation time is replayed.
3. **Picture.** An inactive branch supplies no visible geometry, sprite, camera,
   shadow caster or lighting, including directional, point and spot lights, indirect
   lighting inputs and reflections. No inactive lamp takes a cluster entry or shadow
   slot. Its old shadow cannot affect the picture. With identical prior frames,
   compare suspension with removing the branch, including normal temporal history
   and the default light when no lights remain. Compare reactivation with a fresh
   spawn using the current local transform under the current parent and the
   current settings. The first active picture must carry
   no motion from the last pose before suspension.
4. **Lamp work.** In steady frames an inactive lamp costs no per-lamp rendering
   work from extraction onward. With half the lamps off, the renderer visits, uploads, assigns to clusters,
   shades and considers for shadow maps only the same lamps as in a scene containing
   the active half alone. Changing an inactive lamp does not invalidate active shadows.
5. **Physics.** In 3D and 2D the inactive branch has no bodies, colliders or sensors
   in simulation or spatial queries, even before the next fixed step. It neither
   pushes neighbours nor produces new collision, sensor or impact events, including
   synthetic exits on suspension. Previously delivered events are unaffected.
   On return, spatial queries see the body and colliders before the first step.
   Use the retained local pose under the current parent transform and the saved
   world velocities unless edited. Resume on the first available step, with
   a continuing overlap treated as a fresh contact once.
6. **Audio.** An inactive source contributes no new samples and its playhead does
   not advance. An inactive listener does not affect the mix. An existing voice
   counts against the [voice limit](../audio/REQ-AUDIO-012.md) like a paused
   voice and remains subject to displacement. A displaced play does not resume.
   A pending load takes no voice. Hold its success or failure until return.

   A play or stop requested while off stays pending. At the first audio update
   after return, process the latest request before old load results or cleanup.
   A pending stop prevents even a brief restart. Otherwise resume a retained voice at its saved position, start a
   ready sound from the beginning or report its failure. Preserve explicit
   pause. Stopped and finished plays stay ended. Suspension itself never ends
   a play or schedules removal. Under REQ-AUDIO-013
   ([#948](https://github.com/100vibez/vibe-game-engine/issues/948)),
   distinguish displacement from natural completion. Defer opt-in removal until
   the outcome has been readable for a full active Update after return.
7. **Existing editor and scene behaviour.** Unchecking Enabled in the Inspector excludes that branch
   from the next editing viewport picture. Checking it restores only enabled descendants.
   Undo, Redo and save/reopen preserve the authored choices. Runtime switching alone
   never edits the document. Keep [scene omission](../scene/REQ-SCENE-004.md),
   [packed scenes](../scene/REQ-SCENE-026.md) and [Play edits](REQ-CORE-022.md)
   with their [scene changes](../scene/REQ-SCENE-048.md).
   A branch omitted at spawn has no live handle to reactivate. Turning an authored
   branch off in Play remains a removal, with no promise of retained runtime state.

## Verification

Planned tests use the prefix `req_core_028_`. For each subsystem compare the last
active frame, the first and a later inactive frame, and the first reactivated frame.
Keep an unrelated active sibling as a control.

| Criteria | Test and observations |
|---|---|
| 1–2 | `activation` in `crates/vibe-engine/tests/activation.rs`. Spawn a scene and add a child in code. Record IDs, local and effective states, a game counter and query membership in each phase. Compare a moving parent and the child’s world transform on return. Check startup, between-frame requests and an Input scene load initialized off. Request off and then, in a later frame, on during Update. In each case assert unchanged local and effective states and query membership later in Update, Derive, Collect and Draw, then the new states at the next Input. Contrast initial off. Compare default and active-only queries. Exercise a disabled grandchild, opposing requests, reparenting, edits while off, despawn and slot reuse. Run with zero, one and several fixed steps. |
| 3 | `picture` in `crates/vibe-engine/tests/render_features/activation.rs`. Require a GPU. Compare opaque and transparent meshes, sprites, world text, sky, probes and each light kind with the controls below. Check collected cameras and lamps in `crates/vibe-engine/src/render/extraction/tests.rs`. Inspect indirect inputs, reflection draws, cluster lists and shadow owners at their consumers. Include switching off the last lamp. |
| 4 | `lamp_work` in the same rendering tests. Run the measurement below and retain the counts and timings. |
| 5 | `physics` in `crates/vibe-engine/tests/activation.rs`. Repeat with 3D and the `physics-2d` feature. Inspect body and collider counts, rays, overlaps, neighbours, velocities and both participants' event streams. Include a child sensor, a moving body, a parent moved while off, a hit and an overlap across the switch. Query before a step on both transitions. For an overlapping pressure plate expect no `CollisionStopped` on suspension and one fresh `CollisionStarted` on return. |
| 6 | `sound` in `crates/vibe-audio/tests/activation.rs`. Use offline output with distinct sample sequences. Check silence, cursor, listener, looping, explicit pause and stop, a load completed while off and a natural end after return. Fill the voice limit, displace a suspended effect and verify no restart. Exercise failed loads, replay before cleanup and stop while off with no samples on return. If #948 lands, inspect outcomes and removal across inactive and active updates. |
| 7 | `inspector` in `crates/vibe-editor/tests/session/activation.rs`. Toggle the parent of a mesh and light with another child disabled. Compare viewport pictures, history and document round trips. Check missing `enabled` defaults to true. Repeat the scene and packed spawn omission tests and the Play add/remove tests. |

### Picture controls

Run paired scenes on the same GPU with fixed time, exposure, seed and camera.
For direct colour and shadow checks disable temporal effects. Require each RGBA8
channel to differ from its control by at most one code value per pixel. Require
a visible difference above that tolerance when the test object or lamp is active.
Keep a zero-intensity sun active for the dark control. Separately remove the
last light and check the same fallback sun in both worlds. Move a suspended
mesh before reactivation and compare its motion vectors with a fresh spawn
under a stationary camera. Both must encode zero motion. With temporal effects
on, match the prior frame sequence and compare the same removal and spawn
controls, allowing the same one-code-value tolerance.

### Lamp measurement

Use a fixed camera, receiver, sun and 1,024 small local lights at 1920×1080.
Alternate active and inactive pairs of one point and one spot light. Include
shadow requests on both sides. Compare all on, half off and only the identical
512 active lights present, with matching transforms, settings and order.
Use the same release build, device and backend. Warm each case for 120 frames.
Record 300 frames per case in three rotated orders, separating transition frames.

Use test counters at the point where work begins, before filtering or culling.
Record per-frame lamp visits during extraction, lamp records uploaded, cluster
memberships, light lists used for shading, shadow candidates, allocations and
draws. Attribute work by lamp, including rejected candidates. Require zero work
for each off lamp and identical counts for the two 512-active cases. Verify that
the all-on control visits all 1,024. Change an off lamp and check the active maps
again. Report CPU collection and GPU pass times with medians and ranges to expose
unexpected scaling. Timing noise alone cannot establish zero work. Keep the fixture,
commands, revision, device, raw counts and timings together under
`devlog/measurements/` and link the record here when verifying criterion 4.

## Notes

The Archive depends on this behaviour.
No new interface is available from this proposal. The public API and how to
skip inactive lamps before per-lamp extraction work are G3 decisions.

Suspension removes the pair from simulation without physical separation, as
with [collider removal](../physics/REQ-PHYS-014.md). A pressure plate in #911
must ignore inactive occupants without waiting for an exit event. A fresh start
on return lets it detect the overlap again.

The [loading scope decision](https://github.com/100vibez/vibe-game-engine/issues/908#issuecomment-7880871243)
keeps branches disabled in the scene file out of the world. The initial inactive
state of a loaded branch is distinct from later requests. It prevents even a single lit frame before power.

Before finalizing the design, check the [Archive power switch](https://github.com/100vibez/vibe-game-engine/issues/911).
Start an already loaded lamp branch off before its first frame.
Trace the first load and a level entered during play. Check for light or shadow work,
sound samples and physics events before the lever is used. Then check that the lamps
return in sequence with their original identities. Compare memory use, first-frame
behaviour and identity with an optional policy that retains initially disabled branches.
Revisit the loading decision if the gameplay check exposes a gap.
