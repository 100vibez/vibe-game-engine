# REQ-RND-143: Bounced light follows a change within two seconds

| Field | Value |
|---|---|
| ID | REQ-RND-143 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1580 |
| Crates | `vibe-renderer` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, the bounced light of a scene whose light was at rest SHALL be near its new end within two seconds of any change of a light, the sun, an object or the camera, and SHALL stay near the light of the moment while the change goes on.

## Rationale

Every change makes all probes measure their light again. In a hall of 108 m a lamp that is switched on needs 849 frames until 19 of 20 parts of the picture are within 10 % of their end, and 1,029 for 5 %: 14 and 17 seconds. The light behind a torch that is carried is 19 to 35 % wrong for the whole walk, and it flickers all the time.

## Acceptance criteria

The three scenes are the room, the hall and the street of the measuring tool (`cargo run -p vibe-benchmark -- light-curve`). A part is a square of 24 × 24 pixels. "Within 10 %" means that 19 of 20 parts are within 10 % of their light at rest after the change. Frames are counted at 60 a second.

1. With 1,024 probes a frame: when a lamp is switched on or off, a door opens, the sun jumps by 10°, or the camera is set 60 m away, the bounced light is within 10 % after 30 frames and within 5 % after 120, in all three scenes.
2. While a torch is carried through a scene at 1.5 m/s, the bounced light at each of eight places of the walk is within 5 % of the light at rest with the torch at that place.
3. While the light changes, no part changes by more than REQ-RND-105 allows, and what was measured apart goes into the light at rest without any step: at most 0.05 of 255 in that frame.
4. After 60 lamps were switched off and on again, 19 of 20 parts are within 2 % of the light at rest before.
5. Measuring takes at most 3 ms a frame more than at rest on an Apple M5 at 2560 × 1440 while a torch is carried, and nothing once the probes rest.

## Verification

Each criterion gets a test in `crates/vibe-engine/tests/render_features/` with the code that meets it. The trials on #1580 measured the method on an Apple M5, with local switches. The code had faults that the picture tests found later (ADR-0213). Criteria 1, 2 and 5 were measured again with the repairs; 3 and 4 are measured again with the code:

| Criterion | Measured |
|---|---|
| 1 | Met by lamps, doors and the camera in all three scenes. The camera in the street needs 22 and 58 frames. **The sun misses 10 % in the hall by a little: 36 frames.** It is within 5 % after 79 |
| 2 | 0.5 to 3.2 %, **but 6.4 % at one place in the hall** |
| 3 | No step when the light goes over (0.000 of 255) |
| 4 | After 61 times: 1.5 % in the room, 0.5 % in the hall, 0.2 % in the street |
| 5 | 1.4 to 1.7 ms in the passes of the GPU, with the shadow of the torch. In the trial, by the clock, 2.2 to 3.0 ms |

**Built so far:** step 1 of ADR-0213. A probe that comes into the grid with the camera no longer waits for those that know their light: `req_rnd_143_probes_that_know_their_light_do_not_take_the_turn_of_new_ones` in `crates/vibe-renderer/src/gi/probes/choose/tests.rs`, on the GPU. It brings the camera in the street to 31 and 59 frames.

Step 2 measures lamps and suns that changed in layers of their own. Measured with this code on an Apple M5:

| Criterion | State with steps 1 and 2 |
|---|---|
| 1 | Met by lamps in all three scenes: at most 9 and 12 frames. The sun meets it in the room and the street and **misses 10 % in the hall: 35 frames**; step 4 is for that. Doors come with step 3. The camera in the street needs 29 to 31 and 59 |
| 2 | Met: at most 3.0 % in the room, 2.0 % in the hall, 2.1 % in the street |
| 3 | Met by what goes into the light at rest: the sum stays as it was, bit for bit in the test. The largest steps of the curves are those of REQ-RND-105 and of the light that falls straight |
| 4 | A lamp that was dimmed to half and back 60 times leaves the light of a small room within 0.1 %. Not measured again in the three scenes |
| 5 | Met: 1.7 ms in the hall and 1.4 ms in the street for all passes of the GPU |

| Test | What it shows |
|---|---|
| `req_rnd_143_a_small_change_of_a_lamp_does_not_disturb_the_light` | A lamp dimmed by 2 % moves no more than 2 % of the light on the way. Before: 5 % |
| `req_rnd_143_a_lamp_that_is_switched_often_comes_back_to_its_light` | After ten switches the light is back within 2 %. Before: 2.4 % |
| `req_rnd_143_layers_that_are_added_to_others_leave_the_sum_as_it_was` | Criterion 3, on the GPU |

The limits in frames are measured by the measuring tool in its three large scenes and have no test of their own yet: they come with the last step.

## Notes

- A level that is loaded, and the first scene of a game, have no light at rest yet. REQ-RND-105, criterion 6, says how long they wait unseen. #1598 stores the light at rest with the level.
- A scene that is made during play and shown at once is not covered: the hall takes 387 frames to 10 % there ([ADR-0213](../../decisions/ADR-0213-changed-light-is-measured-apart.md)).
- A weak GPU measures 256 probes a frame. Lamps and doors keep the limits of criterion 1 there; the hall's sun and the street's camera do not.
- How near the light at rest is to the true one is not part of this: see REQ-RND-110 and #1569.
