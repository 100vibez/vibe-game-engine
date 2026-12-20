# REQ-DEMO-006: The player hears each action where it happens

| Field | Value |
|---|---|
| ID | REQ-DEMO-006 |
| Area | Demo |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #910, demo roadmap M3 |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL give each successful action below one sound cue, placed at the action in the world or independent of the listener for menu feedback.

## Rationale

The demo changes the world without a sound. A player looking at the box on a plate should hear the gate move behind them. The fetched content test starts the files together and checks the mix. It cannot tell whether opening the gate plays its sound.

## Acceptance criteria

Check audibility with the sounds ready, an output, a listener in range, audible levels and free voices. Count cues independently of whether a voice can play.

1. Give a step per stride the player walks relative to the supporting surface. Standing, riding still, pushing without advancing and moving in air give none. The first step after a crossing sounds like the exposed surface underfoot, including thin finishes over a shared collider. Use the surface key below.
2. Sound a jump on actual takeoff and a landing on first support after a jump or fall. A fall without a jump must lose support for at least two consecutive physics steps and descend more than the controller's ground snap distance. Initial placement, rejected jumps, traversing a curb within snap distance and one-step loss of ground give no landing.
3. Sound a successful pickup, drop (including forced release) or throw at the box. A throw gives no drop cue. A missed grab or disappearance gives none.
4. Report impacts for every movable box (REQ-PHYS-032). Sound a contact only when the normal impulse rises from at most 0.5 N·s to above it and the surfaces approach along the normal faster than 0.1 m/s before the step, against ground, walls, platforms, plates, gates, doors, props or other boxes. Resting support and sliding across a flush seam give no hit, even on a new collider pair above the impulse threshold. Sensors and release alone are silent. A plate can also sound its own press.
5. For each unordered pair group hits in the 30 ms of simulation time from the first hit. Keep the strongest, ties earliest. A hit at 30 ms or later starts a new group. Start one cue at the winning contact point in the first audio update after the window closes. An edge and face inside the window give one hit, a later bounce can sound again. Choose the variant by the other surface (wood for two wooden boxes), independent of collider order. Distinguish wood, masonry, metal and soft furnishings. For fixed playback conditions the level grows with impulse up to saturation. Keep the range from 1 N·s through an ordinary carry-height drop unsaturated.
6. Sound a plate on press and release, a gate or door when starting to open or close (including a reversal), a lever on actuation, each lamp when it lights after its delay and the platform on each departure from a stop. A held state or continued motion gives no repeat.
7. World cues start at the acting entity (at contact for hits). The listener is at the player. Distance and side follow REQ-AUDIO-003. Menu cues are non-spatial. All these cues use Effects. REQ-DEMO-007 covers provenance, voice limits and scene changes.
8. On the title, pause, loading and failure screens, give one move cue per user focus change reported by `MenuFocusMoved` (REQ-UI-009). Initial or restored focus, repeated hover and moving away and back within one frame are silent. Give one selection per accepted `MenuPressed`, even when focus moves in that frame. Cover Start, Resume, Restart level, Main menu, Retry and Quit wherever offered. Volume buttons follow criterion 9 instead. Loading accepts only Quit. Ignored requests, held keys and cancelled clicks give no selection.
9. Opening pause by Escape, middle press or scrolling down gives one opening cue. Escape in pause sounds once like Resume. Escape on the title, loading or failure screen does nothing and is silent. Losing or regaining window focus alone gives no cue. Volume adjustments follow REQ-DEMO-008 without a second selection cue.
10. Quit cancels outstanding work immediately. When audible, play a short selection that ends or fades to silence within 100 ms. End the game after the cue, with a ceiling of 150 ms from acceptance. Keep processing frames and never wait for a read. If muted, unavailable or without an output, exit immediately.

### Surface key

Classify every walkable support in every level, including the moving platform by its deck. At the foot position use the uppermost walkable finish on that support, even without its own collider. At a shared edge take the surface entered. For a box hit use the face struck.

| Step sound | Examples | Box hit |
|---|---|---|
| Cobbles | Exposed Courtyard Ground | Masonry |
| Sandstone | WalkMiddle and other stone paths, PassagePaving, GateThreshold, ArcadeStep, curbs, WellRing, exposed stone of Ledge | Masonry |
| Tile | ArcadeFloor, ceramic pots | Masonry |
| Boards | LedgeTop planks over Ledge, Room Floorboards, boxes, crates, barrels, wooden tables, shelving and cabinets | Wood |
| Metal | Plate, iron gate, metal furniture and metal decking | Metal |
| Upholstery | Sofa and armchair seats | Soft |

Classify remaining plaster and stone as masonry (sandstone step), wood as boards and fabric as upholstery. Record any new kind and its distinct sound before verifying a level.

## Verification

Plan `req_demo_006_*` tests under `demo/game/tests` with offline output.

- For 1–3 and 6, drive controls and fixed steps. Count starts across multiple steps per frame and frames without a step. Inventory all supports and test each kind. Cross Ground onto WalkMiddle and PassagePaving without changing colliders, test LedgeTop against the ledge side, ride still, walk on a platform, jump, fall, traverse a curb, lose ground for one step and exercise each release path. Check a reversal, held states, two delayed lamps and two departures.
- For 4–5, feed identical hits except for impulse, fixing the variant, seed, pitch, source and listener. Measure the impulse of the Courtyard box dropped from a level hold onto flat ground as in `pieces.rs` with the drop clear of obstacles. Sweep 1, 4, 8, 16 N·s and the measured impulse in increasing order up to that drop. Require strictly increasing unclipped peaks for each fixed variant. At 1 m/s closing speed check silence at 0.5 N·s and onset just above. At 1 N·s check separating motion, rest, 0.1 m/s and just above it. Rest the Courtyard box at 60 Hz (about 0.96 N·s of support per step), slide it across two flush floor colliders and assert no hit on either support. Then drop it across the seam and check each qualifying pair. Test reversed pairs, ties, different simultaneous pairs, hits at 29 and 30 ms and the update of first playback. Use actual physics on each target in 4, including a moving platform, a box pair, sensors, rest, an edge and a later bounce.
- For 1–7 isolate each cue, check its group, variant and position and require nonzero samples from offline `AudioOutput`. Compare channel energy on opposite sides and near against far with `vibe_audio::heard`. Its `Heard` gives gain and pan only. Check unchanged menu samples after moving the listener.
- For 8–10 drive #909 by keys and pointer. Include window focus loss and regain, simultaneous focus and press, every silent case, loading stalled, failed return, retry and all Quit paths. Check cancellation, audible samples and a return to silence before actual shutdown and elapsed time with ready, muted, missing and stalled audio. Include Quit in the human pass. A request to play alone does not pass.

## Notes

Candidates from `scripts/fetch_demo_content.json`, under `Sounds/` in `Content/Fetched`. Names below omit `.ogg`. These are matches by name pending listening. The generic step names establish no floor match. The fetch list lacks dedicated masonry and metal box impacts, upholstery sounds and floor-specific labels. Add credited CC0 clips through the same script wherever listening fails to establish a match. The 261 ms `metalLatch` cannot play in full for Quit. Use a shorter fetched cue or fade it within criterion 10.

| Cue | Candidate |
|---|---|
| Steps, jump, landing | Kenney_RPG `footstep00` through `footstep09`. Try separate variants for each floor, jump and landing. No named jump or landing clip. |
| Pick up, drop, throw | Kenney_RPG `handleSmallLeather`, `dropLeather` and a variant of the handling sound. No named throw clip. |
| Box hits by surface | rubberduck_wood_metal `wood_falling_01` to `03` and `wood_hit_01` to `02` |
| Plate press and release | Kenney_RPG `metalClick` and `metalLatch` |
| Gate and doors | rubberduck_wood_metal `metal_open_01`, `metal_close_01` or `metal_slam_01`, Kenney_RPG `doorOpen_1` and `doorClose_1` |
| Lever, lamp, platform | rubberduck_wood_metal `lock_open_01`, Kenney_RPG `metalClick` and `creak1` respectively |
| Menu focus and selection | Kenney_RPG `metalClick` and `metalLatch` respectively. Try the selection sound for pause and volume changes. |

The silent Escape on the failure screen is a proposal to coordinate with #909 at acceptance. Include that no-op in the failure controls test.

Before #911 and #912, demonstrate the demo's cue handling with fixtures supplying the action, entity, world position and floor kind, or pair, surface, contact point, time and impulse. Include lever, lamps, platform and menu events. This establishes behavior without fixing an API. The level teams can integrate against that milestone. Final proof follows REQ-DEMO-007.
