# ADR-0140: The picture passes from the old probes to the new ones when the scene of their rays changes

| Field | Value |
|---|---|
| Status | Accepted with #1140. [Amendment for repeated changes](#amendment-of-2026-12-20-repeated-changes-follow-the-edits): accepted with #1177. [Amendment for the exposure and another scene](#amendment-of-2026-12-22-the-exposure-and-another-scene): accepted with the merge of #1283 on 2026-12-22. [Amendment for reading one set](#amendment-of-2026-12-23-surfaces-read-one-set-of-probes): accepted with the merge of #1331 on 2026-12-23 |
| Superseded in part | By [ADR-0184](ADR-0184-bounced-light-changes-in-small-steps.md): that surfaces read what was measured |
| Date | 2026-12-20 |
| Serves | REQ-RND-080, REQ-RND-071. Issue #950, found in #920. Amends ADR-0138 |

## Context

Checked on `develop` at 7e714a48.

**When the scene of the rays changes.** `IndirectLightPass` (`pass/indirect_light_pass.rs`) prepares a new scene on another thread in three cases:

- still objects appear, disappear or move (`ObjectTable::still_changes`);
- objects come to rest (`ObjectTable::settled`);
- the colour or the glow of an object changes (`ObjectTable::surfaces_changed`).

`surfaces_differ` (`objects/changes.rs`) also compares objects that move; only the preparation leaves them out. The colours are part of the scene: `scene_triangles` (`gi/proxy.rs`) copies the average colour and glow of each object into its triangles.

**What happens when the new scene arrives.**

- `run` calls `Schedule::begin_anew` (ADR-0138). A change of the volumes calls it too. Every probe forgets its place, its light and its depths at its next measurement.
- `update_scene` places the grid afresh with `ProbeGrid::for_scene`. A grid that follows the view (ADR-0100) loses its hysteresis.

**What `begin_anew` does not do.**

- It keeps the order of measuring: `scene_first` is the next probe in turn, unless there are volumes.
- Probes of the older scene that are not yet measured again still give their old light to the rays that bounce. `used` in `probes.wgsl` checks only the samples, the flag and the cell.

**When the thread fails.** `update_scene` logs the error and drops the scene. Nothing is marked as outdated again.

**Rest.** `IndirectLightPass::rests` is false while a scene is being prepared, or while something changed after its preparation began. The renderer reads it through `Probes::measure` and `FrameFeatures::measures_light`. Before the pass exists, `Probes::measure` returns `false`, which a caller cannot tell from rest.

**Public reach.**

- `IndirectLightPass` is public: `pass/mod.rs` re-exports it, and `lib.rs` makes `pass` public.
- `Probes` (`pipeline_builder/scene.rs`) is private to the crate.

### Measurements

Measured in the scene of REQ-RND-080 on an NVIDIA GeForce RTX 2080 SUPER (Vulkan, driver 615.78.08), with throwaway changes that are not part of any branch:

- **Runs.** Three runs of each case. They gave the same values to six decimals and the same pictures to the byte.
- **Frames.** The change is made in frame 1, and the new scene of the rays arrives in frame 2. Two protocols were used:
  - **A and C.** The first 150 frames ran at 60 frames a second, and the rest as fast as they rendered. Every frame up to the rest was recorded.
  - **B and D.** An earlier protocol: 90 frames were recorded at 60 frames a second, then 420 frames ran unrecorded, then 10 frames at the end gave the value after. Nothing is claimed for B and D beyond frame 90.
- **Rest.** The scene has 3,179 probes. In A and C, after a change of colour or glow, the probes first rest in frame 401: 400 frames of measuring, counted from the arrival. After a change of the lamp alone, they first rest in frame 400.

The table shows the region of the criteria. Where it has four values, they are for red → grey, glow on, grey → red and glow off, in that order. A dash means none.

| Variant | How it was measured | Criterion 1 (above both) | Criterion 3 at 30 frames | Below both | Criterion 4 |
|---|---|---|---|---|---|
| A. `develop` | rendered | +10.1 %, +7.2 %, —, — | 110 %, 105 %, 85 %, 96 % | at most 0.5 % | 37.1 % of the pixels, up to 2 steps |
| B. A restart, as for a change of the light | rendered, colour only, frames 1 to 90 | none | 55 % to 66 % | — | 92.1 %, up to 9 steps |
| C. Begins anew from probe 0, and older probes give no light to the rays | rendered | +3.4 %, +3.6 %, —, — | 97 % to 103 % | −27.7 % (grey → red) and −33.1 % (glow off), in frame 4 | 0 in all four changes |
| D. C for colours, keeping the places of the probes | rendered, colour only, frames 1 to 90 | none | 85 %, 102 % | dark in frames 2 and 3 | 30.5 %, up to 2 steps |
| E. C, with the picture passing from the old probes in two stages | **computed** from the frames of C, not rendered | +1.5 %, +0.3 %, —, — | 59 %, 62 %, 58 %, 60 % | at most 2.6 % | as C |

**How E was computed.** The light of each frame is `(1 − w) · before + w · C`, with the curve of the decision:

- `w` rises linearly from 0.6/29 in frame 2, the frame of the arrival, to 0.6 in frame 30;
- it then rises linearly to 1 in frame 120.

In the region, E's highest values, +1.5 % and +0.3 %, come after the transition, in frames 237 and 218. They are C's own, and no transition changes them.

**Other places of the walls.** These are not named by the criteria.

- **In C.** They go up to 54 % darker in frame 4. The probes are then measured again at the centres of their cells, and those whose centre lies inside a wall do not count until they have moved out (ADR-0138).
- **In E.**
  - The place on the side wall near the panel rises 2.81 % above both values, in frame 153 after the panel begins to glow. That is after the transition, so it is C's own value.
  - Places dip by up to 5.2 % below both values, in frame 6. The requirement limits only how far the light rises, so this does not breach it.
  - After 30 frames, every place has made at least 38.3 % of its change.

**A single linear transition cannot meet the limits**, even in the computation:

- Over 48 frames (`w` from 1/48 in frame 2 to 1 in frame 49), the side wall rises 3.38 % above both values in frame 76.
- Keeping that place within 3 % needs `w` ≤ 0.9916 in frame 76, which is a transition of at least 76 frames.
- Criterion 3 then fails in the region: grey → red needs at most 70 frames, glow on at most 74.

The two stages give 60 % by frame 30 for criterion 3, and a slower second stage for the side wall.

**What the measurements show.**

- `develop` misses criterion 4 because of the history of its probes: the old light in the rays, and the order of measuring. The comparison is sound, because C reaches equality to the byte.
- A restart keeps too much of the old light. A new measurement counts only `2/(samples+2)` (`new_part`, `probe_update.wgsl`).
- Keeping the places keeps each probe's earliest measurements, which had little bounced light. A probe that begins anew drops those once it moves out of a wall.

### Limitations of the evidence

- **E is a computation, not a rendering.** It equals what a renderer shows only if:
  - the renderer reads the old and the new probes in full, and mixes the two results;
  - the rays of the probes read only the new probes, as in C.
- **Criterion 4 for E is taken from C.** It holds because the mix leaves the rays, and so the light at rest, unchanged.
- **The requirement and the criteria cover different ground.** REQ-RND-080 is stated for the light that any surface receives, but the criteria name one region. In E, the side wall near the panel stays 0.19 points below the limit (+2.81 %). Another scene or surface may exceed it while the criteria pass.
- **The curve was fitted to these frames.** The two stages were chosen by computing them on the frames of C in this scene, with one view and one GPU.
- **One GPU, one scene, one view.**

## Options

1. **Restart for colours only** (B). It fails criterion 4.
2. **Keep the places and forget the light** (D). It fails criterion 4.
3. **Begin anew correctly** (C). It meets criterion 4, but rises 3.4 % and 3.6 % above both values, and darkens in frame 4.
4. **Begin anew correctly, and let the picture pass from the old probes to the new ones** (E, chosen).
5. **Reset the average of every probe once, at a fixed measurement after it moved.** Not measured. It changes the light of every scene, and with it the stored pictures of all scenes with probes. It also leaves the dark frames of C.
6. **Keep two sets of probes at all times, and swap their roles at each change.** It gives the pictures of option 4 with the same memory, which option 4 also keeps at all times. It saves the copy at the start of a transition, up to 20.25 MiB on the GPU. But every pass that measures, traces or reads probes has to know which set is the live one, and the set being measured changes its place in every buffer. Option 4 keeps the measured probes always in the first set, and pays one copy per transition.
7. **Keep things as they are.** Criteria 1 and 4 are not met.

## Decision

Option 4. It has two parts, and a hold for tests.

### 1. Beginning anew is made independent of what came before

**The order of measuring.** Starting every beginning anew from the first probe would starve the others. With 1,024 probes measured in a frame and a scene arriving in every frame, as while content loads, only the first 1,024 would ever be measured: 2,155 of the 3,179 probes of the measured scene would wait for as long as the arrivals go on. The order is therefore kept fair, and made exact once the arrivals stop:

- `Schedule::begin_anew` goes on from the next probe in turn, as now (`scene_first`). While scenes keep arriving and the number of probes *P* and the layout of the volumes stay the same, every probe is measured at least once in each `⌈P / 1024⌉` frames, however often scenes arrive.
- When *P* shrinks, the next probe in turn is taken modulo the new *P*, so that it always names a probe that exists.
- The schedule notes whether the present beginning started from the first probe. If it did not, the schedule begins anew once more, from the first probe, as soon as every probe has been measured once since the last arrival, provided no other scene has arrived. In the measured scene that is 4 frames after the arrival.
- The second beginning follows the rule of part 2: it starts a transition only if none is running.
  - **An isolated arrival.** The second beginning comes `⌈P / 1024⌉` frames after the arrival, at most 8 frames for 8,192 probes. It therefore falls within the arrival's transition, and starts none of its own.
  - **The last of a string of arrivals.** That arrival may come near the end of a running transition, for example at *k* = 117 of it. It keeps that transition's copy and weight, and the transition ends at *k* = 118. In the measured scene its second beginning comes at *k* = 121, when no transition runs any more. It then starts a transition of its own, from the probes as they are, which have been measured for 4 frames.
- The last beginning anew of a scene therefore always starts from the first probe, as a fresh start of that scene does.

**Light from older probes.**

- A probe whose state belongs to an older scene (`begins_anew`, `probe_common.wgsl`) gives no light to the rays of other probes until it is measured again.
- On the screen, such a probe keeps giving its light until then. Leaving it out there made the picture dark in frames 2 and 3 (D, and C with that change).

Part 1 amends ADR-0138. It applies to every change of the scene, so REQ-RND-071 gains from it too.

The measured variant C began anew from the first probe at the arrival itself. The second beginning of this decision comes about 4 frames later, and adds one more round of moving out of walls. The frames after a change therefore differ from those of C, and the computation of E has to be repeated with this order.

### 2. The picture passes from the old probes to the new ones

**When.** A transition starts whenever `begin_anew` is called while no transition is running. That happens when:

- a scene of the rays arrives, whether its colours or its geometry changed;
- the volumes change.

A change of the light alone (`restart`) and a move of the grid (`resume`) start none.

The pass does not tell colours from geometry. The order in which changes arrive does not matter either: each arrival begins anew in the same way. The last beginning of a scene starts from the first probe, so its probes should end as a fresh start of that scene would. Equality to the byte has been measured only for variant C, which began from the first probe at the arrival. The order of part 1, with its second beginning, has not been measured.

**The copy.** At the start of a transition, the pass copies these, as they are before the arrival changes them:

- the states, the light and the depths of the probes;
- the uniforms of the grid and of the volumes.

**Order of the copies.**

- The pass writes the uniforms of the grid and of the volumes with `Queue::write_buffer`. Such writes take effect before any command of the same submission, so the copy cannot take the old uniforms on the GPU. The pass keeps the last grid uniform and volume layout on the CPU, and writes them as the copy's fields.
- The states, the light and the depths change only in the passes that measure. The copy is therefore made by commands in the frame's encoder, before those passes.
- The textures and the states buffer get the usages `COPY_SRC` and `COPY_DST`.
- **The states.** wgpu does not copy between two parts of one buffer, not even disjoint ones: `copy_buffer_to_buffer` rejects the same buffer as source and destination. The states are therefore copied in two steps, through a separate buffer of one capacity of states: up to 8,192 × 32 bytes, 256 KiB. One copy goes from the live half into it, and one from it into the copy's half, both in the frame's encoder. Layers of a texture may be copied within one texture, so the light and the depths need no such buffer.

**No more bindings.** A stage may read 16 sampled textures by default, and the engine keeps that limit (`context.rs`, `request_device`). The shader of surfaces is close to it (ADR-0072 kept it at 15), and reaches 16 with the reflection probes. The copy therefore lives in the resources that exist, not beside them:

- **Light and depths.** The textures of the light and of the depths each get a second layer: layer 0 holds the probes being measured, layer 1 the copy. They are read as arrays of two layers through the same bindings. The passes that measure the probes write layer 0, through a view of that layer alone.
- **States.** The buffer of the states holds twice the capacity: the copy follows the probes being measured.
- **Volumes.** The buffer of the volumes holds a second set of volumes for the copy.
- **Grid.** The buffer of the grid's uniform holds the grid of the probes being measured, the grid of the copy, and the weight `w`. The public type `ProbeGridUniform` (`gi/grid.rs`, 64 bytes) stays as it is. The buffer is written from a crate-private struct that holds two of them and the weight, and only the shaders' struct changes.

The number of bindings and of bind groups stays as it is in every pipeline. The copy is made on the GPU: layer 0 is copied into layer 1, and the states pass through the separate buffer.

**When the capacity grows.** The volumes can grow the capacity of the probes, and the resources are then made anew (`set_volumes` of `gi::Probes`, `gi/probes.rs`). In that frame, the encoder copies into the new resources:

- the copy of a running transition, from layer 1 and the second half of the old ones;
- or, for the transition that this change starts, the old probes, from layer 0 and the first half.

The old resources live until the frame has been submitted. Tiles keep their places, because the number of columns does not change.

**No old set.**

- The first scene of a renderer has no old probes, and starts no transition.
- A scene without surfaces has no grid. The probes are switched off as now (`Schedule::stop`, `disable` of `gi::Probes`), and a running transition ends at once.

**The mix.** In frame *a* + *k* after the arrival in frame *a*, the light of the probes is

`(1 − w) · old + w · new`

where

- `w = 0.6 · (k + 1) / 29` for *k* from 0 to 28;
- `w = 0.6 + 0.4 · (k − 28) / 90` for *k* from 29 to 118;
- `w = 1` from *k* = 118 on.

With the arrival in frame 2, `w` is 0.6 in frame 30 and 1 in frame 120. The 0.6, the 29 and the 90 come from the computation above. The tests may change them, within the limits of the criteria.

- `old` and `new` are complete readings of the copy and of the probes being measured. Each reading uses its own places, visibility, weights and light.
- Once `w` is 1, only `new` is read.
- The surfaces, the volume light and nothing else read the mix. The rays of the probes read only `new`, following part 1.
- Direct light, a surface's own glow and the light of the lamps are not mixed: they change at once, as now.

**Repeated changes.** A scene may arrive while a transition runs, as while a slider is dragged. Then:

- the copy is kept, and `w` goes on from where it is;
- the newer probes begin anew, and the picture shows them with that weight.

A new copy is made only for an arrival after the transition has ended. A string of arrivals therefore ends 118 frames after the first one. Later arrivals show the probes beginning anew with a weight that is already high.

**A prepared scene that is already old.** A scene that arrives after newer changes were made still begins anew, and still takes part in the transition. Those newer changes keep `outdated` set, so the next scene is prepared at once. A failed preparation also sets `outdated` again.

**The camera and the grid.**

- The copy keeps its own grid and volume uniforms, so a moving camera reads it where it was taken.
- Where the copy does not cover a point, `old` is not used, and the new probes count alone.
- A scene whose corners did not change keeps its grid, so a grid that follows the view keeps its hysteresis. When the grid moves (`resume`), only the cells that came in begin anew, as now.

**Rest.** The picture still changes during a transition. `IndirectLightPass::rests` is therefore also false while a transition runs, as it is while a scene is being prepared or is outdated. In the measured scene the transition is far shorter than the 400 frames of measuring.

**When histories reset.** A probe forgets its place, light and depths:

- when it is measured after an arrival of a scene or a change of the volumes;
- when its cell changes as the grid moves.

The copy keeps the old history for the length of a transition, and is not read after it.

### The hold and the rest, for tests

**The hold.**

- `Probes` keeps a hold for its renderer, and the pass reads it in each frame.
- While the hold is on, a scene that has finished preparing is not taken.
- It applies only to scenes prepared on the other thread: the first scene of a renderer is prepared in the frame.
- It makes two changes overlap, but does not change how long the thread takes.

**The rest.** After a rendered frame, `HeadlessRenderer` reports whether the probes rest. It answers `None` when there is no pass of probes, so that a missing pass is not taken for rest.

**Reach.** The tests run in `vibe-engine`, while the probes live in `vibe-renderer`. The narrowest bridge between the two crates:

- **`FrameFeatures`** is already public and held by the engine's render state. It gets two public methods: one to hold the scenes of the probes' rays, and one that tells whether the probes rest. The second returns `None` without a pass of probes.
- **`HeadlessRenderer`** gets the same two methods. It reaches `FrameFeatures` through the engine's own render state.
- **Inside `vibe-renderer`.** `Probes` and `IndirectLightPass` get only crate-private methods. `measures_light` stays as it is.

**Alternatives.**

- A test inside `vibe-renderer` with items for tests only would compare the light of the probes rather than the picture, and would change the verification of REQ-RND-080.
- A Cargo feature would stay out of ordinary builds, but needs code switched on in two crates.

### How the implementation is checked

- **REQ-RND-080, criteria 1 to 6.** Run in the scene of the requirement, recording every frame from the change to the rest, and at least 120 frames. Changes of colour and of glow in both directions, with the endpoint and its direction checked. Criterion 4 against its own control run. Criterion 5 uses the hold and the rest.
- **The other places of the walls**, recorded and reported in the pull request, because the requirement covers every surface.
- **REQ-RND-071, criterion 1**, with the existing test (`probe_history.rs`).
- **The computation of E again**, from frames rendered with the order of part 1, before the transition is implemented.
- **Late content.** `scripts/same_pictures.sh` before and after the change. Every picture that differs is listed in the pull request with its size of difference. Stored references are updated only after the maintainer agrees.
- **Cost.** The pull request reports:
  - the times of the passes (`HeadlessRenderer::measure_passes`) in a frame that starts a transition, in a frame during it, and in a frame after it;
  - the memory of the second set.
- **Arrivals in every frame.** For more than 118 frames: every probe is measured once in each `⌈P / 1024⌉` frames meanwhile. Once the arrivals stop and the probes rest, the picture against a fresh start of the last scene, by the limit of criterion 4.
- **All features at once.** The pipelines are built and render with every feature that reads probes turned on: probes, volumes of probes, volume light, reflection probes and aerial perspective. This checks that no stage exceeds its limits.
- **The 16 sampled textures of the surface shader.** That path is also built and rendered with the probes and without volumes, where it already reads 16 textures with the reflection probes.
- **Without the second beginning.** The same changes measured with part 1's light from older probes, but without the second beginning from the first probe. If that already meets criterion 4, the second beginning can be left out, through an amendment of this record.
- **Unit tests in the crate.**
  - the weight of each frame;
  - fair order during arrivals, and the second beginning after them;
  - repeated arrivals;
  - a failed preparation;
  - a scene that arrives while the hold is on;
  - a grid that follows the view and moves during a transition.

## Consequences

**The criteria.** In the measured scene, the computation of E meets:

- the limit of criteria 1 (colour) and 2 (glow), in both directions;
- criterion 3, in all four changes;
- criterion 4, which is asked for red → grey only, and which the other three changes also meet.

E has not been rendered, and the tests above decide. The curve may change with them, within the limits of the criteria.

**Places that the criteria do not name.** By the computation, the side wall near the panel rises 2.81 % above both values after the transition. That is within the limit by 0.19 points, and it is C's own value, which no transition changes. Dips below both values do not breach the requirement, which limits only rises. If a rendering, or another scene, shows a surface above the limit, part 1 itself has to change, or the requirement needs a decision.

**Old light during a transition.** After a change of geometry, old light shows for 118 frames, fading, also where a new wall now stands. Today such light shows until the probes there are measured again.

**Repeated changes.** While edits follow each other within the 118 frames of a transition, the picture shows probes that begin anew, with a rising weight. The size of what it shows then has not been measured.

**Memory.** The second layer and the second half of the buffers are kept all the time, whether or not a transition runs. They take 2,592 bytes for each probe that the buffers are made for:

- 32 bytes of state;
- 512 bytes of light;
- 2,048 bytes of depths, in 16-bit floating point.

The uniforms add a second grid and a second set of at most 8 volumes. The separate buffer for copying the states adds 32 bytes for each probe, up to 256 KiB. In total that is 10.25 MiB for the 4,096 probes of a grid, and up to 20.5 MiB at the largest capacity: 4,096 probes of the grid and 4,096 of volumes.

**Cost.**

- One copy on the GPU at the start of each transition, of up to 20.25 MiB, and 256 KiB more for the second step of the states.
- For 118 frames after it, each surface and the volume light read the probes twice.

**Changed pictures.**

- Because of part 1, the stored pictures of scenes whose content arrives after the first frame may change. `scripts/same_pictures.sh` shows which of them do.
- Scenes that are complete from the first frame begin anew once, from nothing. Their pictures stay the same.

**Not measured:**

- other scenes;
- edits in every frame;
- a grid that follows a moving camera;
- the time of the second reading;
- the copy rendered for real, rather than computed.

**What becomes harder.**

- The pass keeps a second set of probes, and keeps it in step with the capacity.
- The textures of the probes become arrays of two layers, and every shader that reads them reads a layer, during a transition two.
- `rests` depends on one more state.

## Amendment of 2026-12-20: repeated changes follow the edits

| Field | Value |
|---|---|
| Status | Accepted with #1177. It replaces "Repeated changes" of part 2 above, which was accepted with #1140. The measurements below were made with a private prototype, before the implementation |
| Serves | REQ-RND-080 and REQ-RND-071, whose criteria do not change. Issue #950 |

### Why

The implementation of this record, as decided, was measured with an edit in every frame. That is the case that "Repeated changes" left unmeasured. The candidate was the branch `fix/950-probe-transition`, based on de4f6022 and not merged. The scene was the room of REQ-RND-080, on the GPU of the measurements above.

In the room of REQ-RND-080, the walls darkened below both their values before and after the edits. With 131 steps from red to grey, as a slider is dragged, they fell 21.6 % to 35.3 % below. With red and grey alternating, they fell 46 % to 62 % below. The light came back after the edits; the region of the criteria was within 1 % of its value at rest from frame 398.

### What was measured

**Setup.**
- The builds were `develop` de4f6022 and three rules for repeated arrivals. Each rule was switched in one private build of the candidate, not part of any branch.
- The run had 700 frames of warm-up. The edits came in frames 1 to 131, one in each frame, at 60 frames a second. After them a fixed number of frames ran.
- The settled references were fresh starts at 17 steps of each sweep. "Lag" is the shift in frames that best fits the light to the reference of an earlier step.
- One room, one view, one GPU.

**Gradual edits, the three walls** (high on the back wall, low on the back wall, the side wall):

| Rule | Below both ends | Above both ends | Mean distance from the settled reference of the step | Lag | End against a fresh start |
|---|---|---|---|---|---|
| `develop` | 0.0 % | 13.5 %, 25.9 %, 15.8 % | 11 %, 24 %, 13 % | 0 frames | 59.69 % of the pixels more than one step of 8 bits apart |
| as decided | 35.3 %, 21.6 %, 27.3 % | never | 51 %, 41 %, 46 % | 60 frames or more | 0.000 % of the pixels |
| the transition starts again at each arrival | 1.3 %, 0.9 %, 1.1 % | never | 32 %, 33 %, 32 % | 60 frames or more: it holds the light from before the edits | 0.000 % |
| **following the edits** (this amendment) | 4.0 %, 1.9 %, 2.6 % | never | 14 %, 12 %, 15 % | 29, 26, 31 frames | 0.000 % |

- **0.000 %** means no pixel differs by more than one step of 8 bits from a fresh start. It is not equality to the byte.
- The dips of 2 % to 4 % of the amended rule happen during the edits only.
- **655 edits back and forth.**
  - As decided: deficits that peak 42 % to 60 % below both ends.
  - Starting again: at most 1.3 % below both ends, but it holds the old light for the whole time.
  - Following: 1.9 % to 4.0 % below, never above, with a lag of 23 to 26 frames.
- **Alternating edits.**
  - Following: within both ends on the walls (to 0.1 %), with steps of at most 14 %.
  - As decided: steps of up to 85 %.

**A diagnostic, not a candidate.** In this room, with rays that also read probes of an older scene (part 1 off), the walls did not darken. With 131 gradual edits they rose up to 20.2 % above both ends, and the end differed from a fresh start in 57.47 % of the pixels; with 655 edits, 21.6 % and 57.17 %. This is shown here only for this room. It is not a general claim about the cause.

**Controls.**
- The comparison made earlier on #950 was reproduced: the same values in every frame.
- Every rule saw 131 arrivals in a row, or 655 with 655 edits. The beginnings anew of the amended rule came in the frames predicted before the run.
- REQ-RND-080, criteria 1 to 6. A first script passed its test filters in a form that Cargo rejects, so these tests did not run. A second script ran all 9 for each of the two rules, and all passed: 9 of 9 each. It still reported a failure. Its check of the output used a pattern that missed the lines, and both of its checks of the environment of the test process missed the process.
- The rule in use was seen separately only for the amended rule. At 21:42:23+02:00 the running test binary, found by its exact path and its parent processes, had `VIBE_REQUIRE_GPU=1` and the switch of the amended rule (retained receipt 491a22bcf698dbde399f9d5a766de951171a2c7eaae96c8a28ad6a641b5f5407). For the rule that starts again, it shows only in its own values, which differ from those of the amended rule.
- A scene emptied and filled again ended as a fresh start with both rules.

**Cost.** The GPU time of `indirect_light` during the edits, median of frames 3 to 61 over three repetitions, in µs:

| `develop` | As decided | Starting again | Following |
|---|---|---|---|
| 413 | 442 | 447 | 450 |

After about frame 120, the times rose to 1.9 to 2.8 ms with every rule, `develop` included. The cause is not known, so those frames are not compared.

### Options for repeated arrivals

1. **As decided.** The copy is kept and `w` goes on. The light darkens during edits (above).
2. **The transition starts again at each arrival**, and the copy is kept. In a gradual drag the light dips at most 1.3 % below both ends, but it does not follow the drag. Edits that do not stop keep the old light for as long as they last.
3. **Following the edits** (chosen). Defined below.
4. **The behaviour of `develop`, or rays that also read older probes.** The end differs from a fresh start, so criterion 4 is missed.
5. **Rule 3 with other frame counts, or counted in time instead of frames.** Not measured.

### The amended rule

This rule replaces "Repeated changes" of part 2. Parts 1 and 2 otherwise stay as decided.

**What the pass keeps.** The frames since the last arrival of a scene of the rays, the frames since the last beginning anew of an arrival, a change of the volumes or this rule, and whether the probes are following.

**An arrival.**
- **A first arrival.** The arrival before it came 30 frames or more earlier, or there was none since the scene had surfaces, or the volumes change in the same frame.
  - It begins anew as decided, and the probes are no longer following.
  - If a transition is still running, the probes begin anew but the transition keeps its copy and its age (part 2). For example, after an arrival in frame 2, a first arrival in frame 32 starts no new transition.
  - A single change with no other edits is therefore unchanged.
- **A following arrival.** The arrival before it came at most 29 frames earlier, and the volumes do not change. The probes do not begin anew. They follow it as they follow a change of the light (`restart`):
  - they keep their history, of which each new measurement replaces at least a third;
  - the rays read them;
  - no transition starts;
  - the second beginning from the first probe of part 1 is not taken.

  The probes are then following.
- **A change of the volumes alone** begins anew as decided, and the probes are no longer following.

**Beginning anew once.** While the probes are following, they begin anew once from the first probe, with an ordinary transition, in the first frame in which both of these hold:
- either 29 frames passed since the last arrival (from its frame + 29), or 118 frames passed since the last beginning anew;
- no transition is running. A beginning that is due waits for the running transition to end, so that with arrivals that do not stop the beginnings come every 119 frames.

An arrival in the frame of such a beginning is covered by it. After the beginning, the probes are no longer following.

**A scene without surfaces** ends a running transition, as decided. The pass also forgets the arrivals, and the probes are no longer following.

**Rest.** `IndirectLightPass::rests` is also false while the probes are following.

**Timeline** (arrivals in frames 2 to 132, as measured):
- frame 2: begins anew, with a transition;
- frames 3 to 120: follow;
- frame 121: begins anew. The bound of 118 had waited for the copy of frame 2, which ends with frame 120;
- frames 122 to 132: follow;
- frame 240: begins anew. The quiet time had passed at frame 161, but it waited for the copy of frame 121;
- frame 358: the transition ends.

With arrivals that do not stop, the beginnings anew come every 119 frames: 121, 240, 359, 478, 597.

After the last arrival:
- the last beginning anew comes at most 118 frames later;
- its transition ends at most 236 frames later;
- no beginning anew is needed when the last arrival came in the frame of one.

**Moving geometry and replaced geometry.**
- A still object that is moved becomes a moving one, and the rays leave it out until it has been still for 30 frames. A drag of an object therefore brings two arrivals, measured at frames 2 and 162, and the amended rule changes nothing there.
- Objects replaced in every frame, as when a script or loading content replaces them, arrive in every frame and follow the amended rule.

### What it costs

- **The light lags a drag.** By 26 to 31 frames on the walls, measured.
- **Dips during the edits.** 2 % to 4 % below both ends, measured.
- **A dip after the edits.** The beginning anew at frame 240 lowers the high wall from 0.09662 to 0.09054 at frame 247: 6.3 % of its value, still above its value before the edits.
- **Slower convergence.** The walls come within 1 % of their value at rest 104 frames later than as decided: from frames 381 to 571, against 277 to 467.
- **Geometry.**
  - The probes keep their places and depths while they follow, for up to 118 frames, plus the time a beginning waits for a transition.
  - In the measurement with replaced geometry, the side wall rose 3.7 % above the range of its settled references, with steps of up to 27.2 %.
  - That measurement is exploratory only. Its references could not be interpolated within 1 %: a wall region was partly hidden by the block (319 %).
- **The numbers.**
  - The 29 and the 118 are the length of the first stage and of the whole transition of part 2, chosen before the run. They are not fitted, and no other value was measured.
  - They count frames, not time.
  - The room has 3,179 probes, all measured in 4 frames. A grid of up to 8,192 probes, measured in 8 frames, has not been measured.
- **One room, one view, one GPU.**

### How the implementation is checked

- REQ-RND-080, criteria 1 to 6, as now, and REQ-RND-071, criterion 1.
- **Unit tests of the timeline:**
  - a first arrival, and a single change, which stays as decided;
  - following arrivals, with gaps of 29 and of 30 frames;
  - the quiet time: a beginning anew in the frame of the last arrival + 29;
  - the bound of 118, which waits for the copy, with beginnings every 119 frames;
  - an arrival in the frame of a beginning anew;
  - a first arrival after a gap while a transition runs, which keeps its copy and age;
  - a change of the volumes, alone and in the same frame as an arrival;
  - a scene without surfaces, which forgets the arrivals;
  - rest, which is false while the probes are following.
- **The measurements above, run again with the implementation:** gradual, alternating, 655 edits and replaced geometry. The results are reported against the settled references.
- **`scripts/same_pictures.sh`** before and after the change, and the cost of the passes.

## Amendment of 2026-12-22: the exposure and another scene

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1283 on 2026-12-22 |
| Serves | REQ-RND-080 and REQ-RND-071, whose criteria do not change. Issue #1259 |

### Why

This record did not mention the exposure of the camera (ADR-0040). The probes kept their light multiplied by it, so what they had measured was wrong as soon as it changed, and the copy stayed wrong for 118 frames. The levels of the demo have EV100 7.2 (the Archive) and 13 (the Courtyard and the Tower), a factor of 55.7. Measured on `develop` at 2523200d, on an RTX 2080 SUPER (Vulkan), at 640 × 360 and 60 frames a second, as the mean brightness of the picture against the settled one, and the mean difference from it:

| Change of level | First frame, before | After 30 frames, before | First frame, now | After 30 frames, now |
|---|---|---|---|---|
| Archive to Courtyard | 8.65 times, 775 % | 335 % | 0.71 times, 31 % | 1 % |
| Archive to Tower | 3.20 times, 239 % | 105 % | 1.28 times, 29 % | 1 % |
| Courtyard to Archive | 1.86 times, 120 % | 18 % | 0.82 times, 46 % | 5 % |

The right exposure alone is not enough: the light of the sunlit Courtyard then makes the Archive 25.6 times too bright in its first frame, and 4.7 times after 30 frames.

### Decision

1. **The probes keep their light without the exposure.** The rays divide by the factor of the exposure of their frame, and whoever reads the probes multiplies by that of its own. The copy, the probes that are not measured again yet and the history that a probe averages are then right at every exposure. A stored value of 1 stands for 16 cd/m², so that the 16-bit floats reach a million cd/m². The factor is a power of two, so it rounds nothing in the range that scenes use.
2. **Another scene takes no light from the one before.** When a scene takes the place of the others (`Scenes::change_to`, or the handover of `Scenes::change_to_in_background`, REQ-SCENE-045), the probes forget everything and no copy is made. The renderer learns of it from a number that the engine counts up each time.
3. **No frame waits.** The scene of the rays is prepared in the background, as after any change, and nothing is measured until it is there. Prepared in the frame, it took 36 to 247 ms (a build with optimisation level 1).
4. **A place without a probe is dark, not lit by the sky, until the probes can be of use.** This holds only after point 2. Every place is dark until the rays have the new scene and the grid is laid in it; then the places that the grid and the volumes cover, until each probe has been measured six times, since a probe can be moved out of a wall five times and forgets each time what it measured. The count begins again when the grid or the volumes get other places. Lit by the sky, as such places are otherwise, the closed Archive was 29 times too bright in its first frame.

A change of the exposure alone still counts as a change of the light: the probes go on from what they knew, counted as few measurements. In the room of REQ-RND-080 the light moved by at most 3.9 % after it.

### What it leaves

The bounced light of another scene is missing for the first frames and then settles, within 5 % of the settled picture after 76 to 92 frames. Content that arrives after the handover, and settling before a level is shown, are left to a second change for #1259: the amendment of ADR-0166 of 2026-12-22.

### How the implementation is checked

`probe_exposure.rs` in `crates/vibe-engine/tests/render_features`: a change of the exposure alone, and one together with a new scene of the rays, in both directions, against the same change of the scene at one exposure; and a dark room that takes the place of a bright one under a bright sky, which shows neither, also when the scene before lay somewhere else. A unit test in `open_worlds/staging.rs` checks that both ways of changing the scene are counted and an added scene is not.

## References

- ADR-0138: Probes begin anew when the scene of their rays changes, and turn their rays by their own measurements.
- ADR-0100, for the grid that follows the view.
- REQ-RND-080, and the measurements on #950 (issue comments 7880380006, 7880414736 and 7880452523).

## Amendment of 2026-12-23: surfaces read one set of probes

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1331 on 2026-12-23. It replaces "`old` and `new` are complete readings" of part 2, where the probes of both stand at the same places |
| Serves | REQ-RND-080, whose criteria do not change. Issue #1324 |

### Why

While the picture passes, each place read sixteen probes in place of eight. On an Apple M5 at 2560 × 1440, that added 0.98 ms to the light of the volumes at each pixel, of 3.43 ms. A game that keeps changing its scene pays it in most frames.

### Decision

- Once in each frame of a passage, a pass mixes the light of the two sets for each probe, by the weight of the frame (`gi/probes/mixed.rs`, `probe_mix.wgsl`). Surfaces and the volume light read the mixed set alone. The rays of the probes read only the probes being measured, as before.
- A probe that is of use in one set only counts by that set's weight. The state of the mixed set keeps this share.
- **What a probe sees is not mixed.** The depths and the place are those of the probe as it is measured now, and those of the copy as long as the probe is of no use in the new set. With the depths mixed too, a probe behind an object that had arrived seemed to see half through it: its dark side had bright patches for about 70 frames. In the 80th frame, 1.4 % of the pixels differed from the settled picture by 35 % on average, and by 2 % with two sets.
- The two sets are still read apart when their probes do not stand at the same places: another distance or number of probes, or other volumes.

### Measured

A room of 6 m with a volume of probes 0.5 m apart, a slab that is moved by 3 m and is met by the rays again 30 frames later, RTX 2080 SUPER.

| 2560 × 1440, median of 90 frames | Two sets | One set |
|---|---|---|
| Light at each pixel, during a passage | 1.08 ms | 0.71 ms |
| Rays and probes, with the mixing | 0.65 ms | 0.69 ms |

The picture at 960 × 540, in every frame to the 12th and from the 28th to the 48th, and in six later ones. Two runs of the same way are equal to the bit.

| Frames after the change | Mean difference between the two ways | Mean distance from the settled picture: two sets, one set |
|---|---|---|
| 4 | 0.3 % | 3.4 %, 3.4 % |
| 28 | 0.04 % | 3.7 %, 3.7 % |
| 36, after the second arrival | 1.7 % | 15.0 %, 13.8 % |
| 45 | 0.15 % | 6.8 %, 6.8 % |
| 60 to 117 | 0.02 to 0.04 % | |
| 119 and later | equal to the bit | |

### Consequences

- For about ten frames after an object arrives, places around it differ between the two ways, a hundredth of the pixels by 33 % or more and single ones by up to 79 %: the probes that the object covers stop letting old light through it. In these frames the picture is as close to the settled one as with two sets, or closer. In the second and third frame after an object leaves, it is further off by 0.1 points. The steps from one frame to the next (the 99th hundredth of the pixels) are larger by at most 0.1 points, and mostly smaller.
- The step of the second arrival, 24 to 39 % for a hundredth of the pixels, is there in both ways (38.6 % and 35.2 % at most). This amendment does not repair it.
- A third set of states and of light: 544 bytes for each probe, 2.1 MiB for the 4,096 probes of a grid.
- Not measured: the time on other GPUs, and other scenes.
