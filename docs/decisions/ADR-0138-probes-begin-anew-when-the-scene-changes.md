# ADR-0138: Probes begin anew when the scene of their rays changes, and turn their rays by their own measurements

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#916) was merged, which this record named as the maintainer's acceptance. [Amendment for objects that hardly move](#amendment-of-2026-12-22-an-object-that-hardly-moves-stays): accepted with the merge of #1285 on 2026-12-22 |
| Date | 2026-12-15 |
| Serves | REQ-RND-071, REQ-RND-020. Issue #892, found in #854 (pull request #891) |

## Context

Checked on `develop` at f0ad9a85:

- `IndirectLightPass` (`pass/indirect_light_pass.rs`) builds the scene of the rays on the first frame, and later on another thread whenever still objects appear, disappear or change their colour. A finished scene arrives in the frame in which the thread is done. A new scene, or a change of the lamps, the sun or the sky, calls `Schedule::restart`, which raises the epoch and measures every probe again, 1024 in a frame.
- A probe that was measured in an older epoch goes on from at most 4 of its measurements (`valid_samples`, `probe_update.wgsl`).
- `update_state` moves a probe out of walls in its first five measurements only (Majercik et al. 2021, section 5: at most five iterations), and keeps that place until its cell changes.
- All rays of a frame are turned by one rotation, a function of the number of the frame (`Schedule::rotation`), and the lamps that a ray looks at are chosen by a number made of the frame.

The demo loads its models and textures on other threads. In the Room of #854 the scene of the rays changed 14 to 15 times in the first 22 frames, at other frames in each run (932 triangles, then 6 893, 12 749, … 105 971). By then every probe had been measured about six times: its place out of the walls was chosen in scenes without most of the furniture, and its light began from those scenes. Two runs of the same program differed by up to 15 of 255 along the cornice at frame 900, in smooth patches the size of a cell of probes.

Measured in the scene of the test of REQ-RND-071 (a room with a ceiling 20 cm thick under an even sky, three objects that arrive late), against the picture with all objects there from the first frame, once the probes rest: the largest difference of the luminance of a pixel, as a part of it.

| Objects arrive after | Before | Forget only | Turns from 0 only | Both | This decision |
|---|---|---|---|---|---|
| 2 frames | 4.2 % | 26.7 % | 31.5 % | 0 | 0.1 % |
| 5 frames | 5.0 % | 24.9 % | 10.5 % | 0 | 0.2 % |
| 11 frames | 14.6 % | 32.1 % | 14.4 % | 0 | 0.3 % |
| 23 frames | 14.2 % | 32.8 % | 14.2 % | 0 | 5.3 % |

"Forget only" cleared the states of all probes when the scene changed; "turns from 0 only" started the order of the probes and the turns of the rays from frame 0 again; "both" did the two, and gave pictures equal to the byte. Neither alone helped: the light of a probe at rest is the average of about a hundred measurements, and which turns of the rays they had matters as much as what the probe measured before. In 8 bits, before, 3.2 % of the pixels differed by more than one step after 11 frames, by up to 10 steps; with this decision none did after 2, 5 and 11 frames, and 0.04 % after 23 frames, by up to 4 steps.

## Options

1. **A probe begins anew when the scene changes, at its next measurement, and the turn of its rays follows its own measurements** (chosen). The epoch in which the scene changed last goes to the shaders (`scene_epoch`, in place of a padding of the grid's uniform). A probe whose state is of an older epoch counts as never measured: it forgets its place, its light and its depths, and is moved out of walls in the scene as it is. Its rays are turned by the number of its measurement since the scene changed, which is 0 when it begins, and its lamps are chosen by that number and by the probe, not by the frame. The probes of a scene then end with the same rays whenever it arrived.
2. **Clear the states of all probes and start the order and the turns from 0 when the scene changes.** Equal to the byte in the test. But every probe is switched off until it is measured again, so the indirect light disappears for up to four frames at each change, and a game whose still objects change more often than every four frames, such as an open world that loads cells as the player walks, never measures probes past the first thousands.
3. **Move the probes out of walls again after a change, from the place they have.** Places chosen in an incomplete scene stay where they are still free, and the turns stay those of the frames: the light stays different.
4. **Wait with measuring until the content has arrived.** The renderer does not know when a game has finished loading, a game may never finish (open worlds), and a level without probes would be lit by the sky alone until then.

## Decision

Option 1:

- `Schedule::begin_anew` raises the epoch and makes it the epoch of the scene; `IndirectLightPass` calls it when the scene of the rays changed. A change of the light alone calls `Schedule::restart` as before: the probes go on from at most four measurements, so that a lamp that is switched on shows within a few frames.
- `begins_anew` and `valid_samples` (`probe_common.wgsl`) decide for the trace and the three update passes alike, from the state that the probe had before the frame. The epoch is kept in 28 bits, and a state counts as older when it lies less than 2²⁷ epochs behind.
- The uniform carries the number of probes measured since the scene changed (`measured`) and the first of them (`scene_first`). The probes are measured in turn from that one on, so `measurement` (`probe_common.wgsl`) knows how often each probe was measured since the change, without memory of its own and whatever the frame of the change was.
- `ray_turn` turns the rays of measurement *n* by Roberts' irrational steps of *n* (Roberts 2018), the same steps that the frames used before, computed in whole numbers so that they stay exact for any *n*. The rotation of the frame leaves the uniform, which shrinks from 112 to 64 bytes.
- The count of measurements is not the count of the hysteresis. A first version turned the rays by the latter, which stops at four while the light changes in every frame, as it does while the camera moves (the clusters of the lamps and the exposure are part of the light): the rays then took five turns only, and in the features picture of `scripts/same_pictures.sh` the small glowing sphere threw a warm patch on the floor that the converged picture does not have.

## Consequences

- The light of a scene at rest is the same whenever its content arrived, within one step of 8 bits where the light that bounces from neighbouring probes still holds some of their older measurements (REQ-RND-071). The leak along the cornice of a thin ceiling (#893) is the same in every run.
- After a change of still objects, every probe is moved out of walls in the new scene. Before, a wall placed over a probe after its first five measurements left it inside, switched off.
- The demo looks different where a model arrived on a probe. In the Room, the probe at (4.36, 0, −4.36) lies in the barrel in the corner beside the window. Before, it was moved in the scene of the walls alone, the barrel arrived later, and the probe stayed in it, switched off; the corner then took the cold light of probes that see the window, the grey patch of #854. Now it is moved out of the barrel, and the corner is warm. Without the barrel, both show the cold patch. In the Room of #854 with its thin ceiling, at frame 900, two runs of the same program now differ by at most 5 of 255 along the cornice (before up to 15), and by more than one step at 0.0001 % to 0.03 % of the pixels (before 0.17 % to 5.5 %); the program built with and without `vibe-editor` gives the same picture.
- While the probes begin anew after a change, a probe next to a wall may be switched off for one round (about four frames) before it is moved out again, and the light of each probe starts from one measurement instead of four. The demo's levels change their scene only while they load.
- The pictures of `scripts/same_pictures.sh` with probes differ from those before, because the rays of each probe are turned by other rotations: 28 of 31 differ, by 0.06 % to 0.11 % on average and by up to 43 of 255 at single pixels, after 40 frames in which the probes have not converged; the three without probes are equal to the byte.
- Cost: the shaders compute the count and the turn once for each thread, a division and six sines and cosines; the uniform is 48 bytes smaller.
- The investigation of #892: the features of `vibe-renderer`, `vibe-engine`, `wgpu`, `wgpu-core`, `wgpu-hal`, `naga`, `glam`, `image` and `half` are the same in `cargo build -p vibe-demo` and with `-p vibe-editor`. The demo without the leak in #854 was a copy built while an experiment left the upper layer of probes out (`used && probe.y < 4.0` in `probes.wgsl`), found in its bytes. Built either way from the same source, the demo shows the leak.

## References

- Majercik, Marrs, Spjut, McGuire 2021, "Scaling Probe-Based Real-Time Dynamic Global Illumination for Production", JCGT 10(2): section 5, relocation, at most five iterations.
- Roberts 2018, "The Unreasonable Effectiveness of Quasirandom Sequences": additive recurrences with irrational steps.

## Amendment of 2026-12-22: an object that hardly moves stays

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1285 on 2026-12-22 |
| Serves | REQ-RND-020 and REQ-RND-071, whose criteria do not change. Issue #1259 |

### Why

An object that moved at all left the scene of the rays, and came back when it had been still for 30 frames. Both are changes of the scene, so all probes began anew. In the demo's levels one to five boxes fall or sink by up to a centimetre when the physics begins. About a second into the level the light of all probes was measured again, and the picture showed it. In the Courtyard a second cause came to it: the mesh of the crate reached the GPU after the crate had begun to move, so the crate was left out and added 30 frames later.

Mean difference from the settled picture, the largest from frame 45 after the change of level on (RTX 2080S, 640 × 360, one run each):

| Change to | Before | With this amendment |
|---|---|---|
| Courtyard | 10.4 % | 1.5 % |
| Tower | 18.6 % | 1.5 % (18.5 % with a limit of 1 cm) |
| Archive | 7.9 % | 4.3 %, light that is still settling from the change of level |

### Decision

- The table of objects keeps, for each object, its place in the scene of the rays. The object leaves that scene when a corner of the box around its mesh is more than 2 cm from where it is there. The corners cover a move, a turn and another scale with one rule.
- The limit is 2 cm because probes are at least 25 cm apart and their rays meet a simplified mesh, so they do not resolve it, and because 1 cm is not enough: the Tower's boxes are placed 1 cm above the floor, and with the tilt of landing their farthest corner moves 1.03 cm.
- The distance is taken from the place in the scene of the rays, never from the place in the frame before, so small moves add up. The place is kept when the table is made again.
- An object that has left comes back at its new place when it has been still for 30 frames, as before.
- An object whose mesh arrives late is met where it is, also while it moves. It leaves again if it goes farther than the limit. An object that has left stays out when it gets another mesh.
- A change of the objects builds the scene of the rays again only when a mesh, a place or a light in it is another one. A change that the rays cannot see, such as another roughness or a pane of glass, no longer makes the probes begin anew.
- Only the rays of the probes use these places (`ObjectTable::trace_objects`). Shadow maps, reflection probes and the exact scene for hardware rays (ADR-0170) go on using the true places.

### Consequences

- The light may come from a surface up to 2 cm from the drawn one. A thin thing such as a door that opens by less than 2 cm lets no light through for the probes. The other way round, a lid that is placed open by less than 2 cm and falls shut keeps its gap for them until it moves farther.
- An object that trembles within 2 cm of its place stays in the scene of the rays, if it has not left it. Before, it was left out for as long as it trembled.
- An object that moves farther still makes the probes begin anew twice: when it leaves and when it rests.
