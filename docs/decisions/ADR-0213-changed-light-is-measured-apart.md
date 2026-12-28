# ADR-0213: Light that changes is measured apart from the light at rest

| Field | Value |
|---|---|
| Status | Proposed. The maintainer chose the method on 2026-12-27, on issue #1580 |
| Date | 2026-12-27 |
| Serves | [REQ-RND-143](../requirements/rendering/REQ-RND-143.md), [REQ-RND-105](../requirements/rendering/REQ-RND-105.md), issue #1580 |
| Changes | [ADR-0184](ADR-0184-bounced-light-changes-in-small-steps.md): after a change the probes measure the change, and no longer all light again |

## Context

Each change of a lamp, the sun or an object makes all probes measure all light again. A probe forgets most of what it knew, and a large scene has 11,616 probes, of which 1,024 are measured in a frame. In a hall of 108 m, 19 of 20 parts of the picture are within 10 % of their end only after 849 frames when a lamp is switched on. A torch that is carried keeps the light 19 to 35 % wrong and flickering.

Most of the light does not change when a lamp is switched. It is measured again only because it is kept together with the light that does.

## Decision

**The light at rest stays. What a change adds or takes away is measured in a layer of its own, and the picture shows the sum.**

- **Layers.** Each probe has up to five. Two are for changes that stay: a lamp switched, an object set elsewhere or in another colour. One is for lamps that move and one for suns that move. The fifth takes the older changes until they are known well.
- **What a layer holds.** The light after the change less the light before it, so it can be negative. The same rays measure both, so what does not change cancels out, with its noise. When an object moves, the rays go into the new scene, and the layer holds how its light differs from the light at rest.
- **What moves** keeps a short average, so the light stays near the lamp. A light counts as moving until it was still for 8 frames.
- **Folding.** Once a layer has arrived, it goes into the light at rest. The picture does not change by this: the sum is the same. Then the light at rest is **renewed** where the change was noticeable, at a tenth of the light of a probe and more: the old average gives way evenly to new measurements, so the noise of the difference leaves it again. Renewed everywhere, the hall would miss 5 % for 535 frames, because new noise takes the place of the old also where nothing changed. A probe that lost nearly all its light starts over, because what it knows is only the noise of what went.
- **Rays by need.** Probes that rest are not measured. A probe that has not seen a change yet comes first, and one that the change hardly reaches waits longer.
- **What is neither a lamp, a sun nor an object**, above all the sky, changes all light. It is measured as before this decision, for now.
- **A new scene** has nothing at rest. It is measured as before, unseen for the time that REQ-RND-105 allows, or it brings its light with it (#1598).

### Levels

A game runs on very different hardware, so the method has levels. All of them read the light through the same functions, and no scene may need the highest one.

| Level | For | Method |
|---|---|---|
| (a) | A phone, a tablet, a browser, a weak GPU | This method with a quarter of the probes a frame (256), and stored light |
| (b) | The middle: Apple M5, RTX 2080 SUPER | This method |
| (c) | Hardware rays or a stronger card | **Open.** Rays at the pixel over this method are a candidate, see trial 4 |

**Level (a) does not keep all limits.** With 256 probes a frame, lamps and doors keep them. The sun's jump in the hall takes 94 frames for 10 % and 1,093 for 5 %, and the camera set 60 m away in the street 89 and 194. This was measured on the M5; no phone, tablet or browser was measured.

## What others write

The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-changing-bounced-light.md) compares the published methods source by source. Two ideas are taken from them: light is kept in layers that are added (Seyb et al. 2020 for stored light), and rays go where the light is uncertain. No source was found that measures a change of the light as a difference over probes at rest.

## The four trials

All on an Apple M5, in a room, a hall and a street. The limits: within 10 % after 30 frames, within 5 % after 120, at most 3 ms.

| Trial | Question | Result |
|---|---|---|
| [1 and 2](https://github.com/100vibez/vibe-game-engine/issues/1580#issuecomment-8122053152) | Where is the time lost, and does a difference alone arrive sooner? | Yes: a lamp in the hall arrives after 0 frames in place of 849 |
| [3](https://github.com/100vibez/vibe-game-engine/issues/1580#issuecomment-8124045306) | The layers inside the engine | Limits kept for every change but one: the sun's jump of 10° in the hall takes 135 frames for 5 %. The camera set 60 m away in the street is on the edge for 10 %: 21 to 30 frames in three runs |
| [Loading](https://github.com/100vibez/vibe-game-engine/issues/1580#issuecomment-8124608268) | A level without light at rest | Stored light: right in the first picture. 80 rounds unseen: right after 2 s |
| [4](https://github.com/100vibez/vibe-game-engine/issues/1580#issuecomment-8126819776) | Rays at the pixel over the layers | Much nearer to the path-traced light, but 3.2 to 7.2 ms more, and less steady when the camera turns |

| Frames to 10 % / 5 % | Before | Trial | With the repairs below |
|---|---|---|---|
| Hall, lamp on | 849 / 1,029 | 0 / 10 | 1 / 11 |
| Hall, door | 602 / 979 | 0 / 0 | 0 / 0 |
| Hall, sun by 10° | 561 / 911 | 16 / 135 | 36 / 79 |
| Room, lamp off | 66 / 281 | 9 / 11 | 9 / 12 |
| Room, door | 0 / 185 | 0 / 3 | 0 / 5 |
| Street, camera 60 m away | 35 / 63 | 29 / 64 | 22 / 58 |

Limits: 30 / 120. The sun in the hall is on the edge of both: each form of the method misses one of them by a little.

| Walk with a torch | Before | With layers |
|---|---|---|
| Distance from the light at rest: room, hall, street | up to 12.8, 34.5, 4.0 % | up to 3.4, 1.8, 2.0 % |
| Flicker of a pixel, in steps of 255 | 0.186, 0.264, 0.054 | 0.083, 0.022, 0.036 |

### What the picture tests found after the trials

The trials filmed three grey scenes. All 646 picture tests, run with the code of trial 3 on an Apple M5, found 15 failures and with them faults that the films did not show:

| Fault in the code of the trial | Repair, tried on a branch |
|---|---|
| A changed colour or glow had no effect on the bounced light | A ray compares the colour and the glow too, not only the distance |
| Where an object changed, the light "before" was computed with the scene "after" | Both scenes lie in one list, and a ray starts at the first box of its scene. It also saves two bindings |
| A change of the sky, or of a glow that comes and goes with a lamp, was not followed | Such a change measures all light |
| A strong lamp that went off left its noise behind, up to a white picture after light of 1,000 times white | The renewal above |

**With the repairs all 646 pass.** The floor that changes its colour then ends as a fresh start does, pixel for pixel.

The numbers of the trials for doors and other objects came from code with a fault. The single changes were measured again, see the last column above: doors keep the limits. The probes rest after 536 to 737 frames in the room and 1,108 to 1,563 in the hall. 

The walk with the torch was measured again too. The light is 1.6 to 3.2 % from its rest in the room, 0.5 to 2.2 % in the street and 1.0 to 2.3 % in the hall, **but 6.4 % at one of the eight places in the hall**, where the trial had at most 1.8 %. The cause is not known yet. The flicker is as in the trial. The passes of the GPU take 1.4 to 1.7 ms more than at rest, with the shadow of the torch.

**Not measured again yet:** many switches in a row.

### How it is built

In four steps, each a pull request that keeps the engine whole:

| Step | What | State |
|---|---|---|
| 1 | **Rays by need**: the GPU lists the probes that still have to be measured, and each probe counts its own measurements | Built |
| 2 | Layers for lamps and suns, with the folding and the renewal | Built |
| 3 | A layer for doors and other objects, with the older scene of the rays | – |
| 4 | A second turn for a change that is new | – |

**Step 1.** The list lies at the head of the buffer of the rays, and the counts lie behind the states of the probes, so no stage needs another storage buffer: the rays read eight already, as many as WebGPU promises. Measured on an Apple M5 at 640 × 360:

| Street | Before: frames to 10 / 5 / 2 % | With step 1 |
|---|---|---|
| Camera set 60 m away | 35 / 63 / 83 | 31 / 59 / 73 |

While the camera walks through the street at 2560 × 1440, the pass of the bounced light takes 0.67 to 0.69 ms of the GPU, before 0.73 to 0.81 (median, two runs each). The time of the whole frame does not differ by more than its spread.

With step 1 alone a lamp, the sun or a door still made all probes due: in the hall a lamp took 695 to 899 frames to 10 %, before 849 and 851.

**Step 2.** The program keeps the list of lights that the light at rest was measured with, and one for each of five layers (`gi/layers.rs`): one that is on its way into the light at rest, two for changes that stay, one for lamps that move and one for suns that move. A frame hands the GPU the steps to take, and a pass of its own adds one layer to another (`shaders/probe_layers.wgsl`). Measured on an Apple M5 at 640 × 360, in frames until 19 of 20 parts are within 10 / 5 % of the light at rest:

| Change | Room | Hall | Street | Limit |
|---|---|---|---|---|
| Lamp off | 9 / 12 | 3 / 11 | 0 / 2 | 30 / 120 |
| Lamp on | 9 / 12 | 1 / 11 | 0 / 1 | 30 / 120 |
| Sun, by 10° | 0 / 16 | **35** / 66 | 0 / 2 | 30 / 120 |
| Door | 0 / **187** | **609** / **837** | – | 30 / 120, step 3 |

- **The sun in the hall misses the first limit by 5 frames.** Step 4 is for that: with it the trial needed 15 frames.
- **A torch that is carried** is at most 3.0 % from its light at rest in the room, 2.0 % in the hall and 2.1 % in the street, at each of the eight places. The 6.4 % that the trial had at one place in the hall are gone.
- **All passes of the GPU** take 1.7 ms more than at rest in the hall and 1.4 ms in the street, at 2560 × 1440, with the shadow of the torch.
- **A lamp that only changes its strength is one lamp with the difference.** The trials put it into a layer twice, once with less than no light. A ray looks at one of the two by chance and brings the whole light of either: a lamp that was dimmed by 2 % put a part of a small room 23 % off. Now it is 1.7 %. A lamp that flickers is measured in the same way until it is carried away.
- **Memory: 8,960 bytes more for each probe**, 106 MB with the 11,840 probes that a large scene has at most, and 8 MB for the rays. The trial took 12,800 bytes. It is used in every scene with probes, also when no light changes.
- **More than 64 lights that change at the same time** measure all light anew, as before this decision. So do a change of the sky and of what glows.

## Consequences

- **Memory.** 8,960 bytes more for each probe, beside 6,752 before; the trial needed 12,800. It has to get smaller for level (a).
- **Bindings.** No stage uses more than the 8 storage buffers that WebGPU promises. The trial did.
- **Time.** 0.6 to 1.2 ms a frame more than before while a torch is carried.
- **Noise added up** with each folding in the trial: after 61 switches the light was within 1.5 % of where it began. The renewal is there to end this where a change is noticeable; it is not measured yet.
- **The light at rest is no truer than before.** In the hall 19 of 20 parts are within 32 % of the path-traced light, as before.
- **The sun's jump** can change a part by 9.2 of 255 in one frame in the hall; before it was 5.4. A sun that moves like a day does not jump.
- **Not measured:** a phone, a tablet, a browser, the RTX 2080 SUPER, scenes with many moving things, hours of play.

## Left open: S, an entry for each cell and side of a surface

**S stays open only for scenes that are made during play and shown at once.** Neither a store nor a wait helps those. Elsewhere R, a store or a wait keeps the limits, with one exception: the sun's jump of 10° in the hall takes 135 frames for 5 % (limit 120). A second cache for that alone is not worth it.

| New scene in the hall, shown at once | Frames to 10 % | 5 % | 2 % |
|---|---|---|---|
| Limit | 30 | 120 | – |
| Engine before this decision, measured | 563 | 980 | 1,240 |
| R, measured | 387 | 557 | 770 |
| R with 4 turns a frame, measured; frames of up to 33 ms | 98 | 137 | 190 |
| With the light stored, measured | 0 | 0 | 2 |
| After 80 rounds unseen, measured | 0 | 0 | 69 |
| S, **calculated**, in turns: noise of the rays only | 34 | 138 | 840 |

In the same calculation R needs 101 / 397 / 2,540 turns. So S would be about three times as fast and would still just miss both limits. Room and street: R takes 35 / 199 and 67 / 89 frames there, so both miss the limits a little.

**What would open it again:** a game that builds its scenes during play and shows them at once.
